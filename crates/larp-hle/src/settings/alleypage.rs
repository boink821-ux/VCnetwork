//! Silk Alley: his labs, the backpack he sells from, and who wants some of it
//! (the owner picked this look, 2027-01-01: "mai like the classic").

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, UP, money, moved, shop, tr, tr_args};
use larp_gpu::phonescreen::{Alley, AlleyLine, AlleyOrder, AlleyPic};
use shop::alleylist::{self, Act, Ask, Bag, Doing, Drug, Lab, Order, Place, Press, View, Way};

const LABS: usize = 0;
const BAG: usize = 1;
const ORDERS: usize = 2;
const TABS: usize = 3;

/// What is looked at over a tab.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Over {
    #[default]
    None,
    Lab(usize),
    /// Something Juan sold him, and its ways.
    Drug(usize),
    Order(u32),
}

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    tab: usize,
    /// Among what can be chosen there.
    at: usize,
    over: Over,
    /// Where he was under it.
    under: usize,
    /// Which size of supplies, and how much goes in the bag (none: all).
    load: usize,
    step: Option<usize>,
    /// The lab looked at was his.
    his: bool,
}

pub(super) fn open(a: &mut App) {
    let v = alleylist::view();
    a.alley = Browser { open: true, tab: if v.orders.is_empty() { LABS } else { ORDERS }, load: 1, ..Browser::default() };
}

/// The same on the page of the lab `key`.
pub(super) fn open_at(a: &mut App, key: u32) {
    let (at, his) = now().labs.iter().find(|l| l.key == key).map_or((None, false), |l| (Some(l.at), l.owned));
    a.alley = Browser { open: true, his, load: 1, over: at.map_or(Over::None, Over::Lab), under: at.unwrap_or(0), ..Browser::default() };
}

/// What the script side told, with each place's own buttons: to buy it, rent
/// it, better it (the owner, 2027-01-01: "maybe delete empire and tranfer it
/// it silk alley").
fn now() -> View {
    let mut v = View::clone(&alleylist::view());
    let shops = shop::empire::view();
    v.owed = shops.owed;
    for l in &mut v.labs {
        let owed = shops.owed.map(|o| o.0);
        l.acts = acts(l.key).into_iter().filter(|a| !l.skip.contains(&a.key) && Some(a.key) != owed && (l.owned || a.on || a.key == l.key)).collect();
        if let Some(o) = shops.ops.iter().find(|o| o.key == l.key) {
            l.note = if l.owned { o.now.clone() } else { o.note.clone() }.unwrap_or_default();
        }
    }
    v
}

/// The buttons of the shop's page `key`; those a button opens, in its place.
fn acts(key: u32) -> Vec<Act> {
    super::actions(key).into_iter().flat_map(|x| {
        if x.key != key && super::opens(x.key) {
            acts(x.key)
        } else {
            vec![Act { key: x.key, name: x.label, value: x.value.filter(|p| p != "-").map(|p| super::voice_word(&p)).unwrap_or_default(), on: x.enabled }]
        }
    }).collect()
}

/// He goes to them; those who want crack come to him.
fn yes(o: &Order) -> &'static str {
    if o.here { "Come by La Casita" } else { "On my way" }
}

fn choices(o: &Order) -> Vec<(&'static str, Ask)> {
    if o.going { vec![("Call it off", Ask::Drop)] } else { vec![(yes(o), Ask::Go), ("Not today", Ask::Drop)] }
}

/// What A does on a line, and what left and right change there.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Open(Over),
    Press(Press),
    /// Nothing now, but it can be stood on.
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pick {
    Load,
    Step,
}

struct Row {
    line: AlleyLine,
    does: Option<Does>,
    pick: Option<Pick>,
}

fn title(name: &str, right: String) -> Row {
    Row { line: AlleyLine { title: true, name: tr(name), right, ..AlleyLine::default() }, does: None, pick: None }
}

fn row(line: AlleyLine, does: Does) -> Row {
    Row { line, does: Some(does), pick: None }
}

/// "about $290" and "a gram"; for a sheet or a pill "each".
fn per(piece: bool) -> String {
    tr(if piece { "each" } else { "a gram" })
}

fn about(each: u32, d: usize) -> String {
    let m = money(each.into());
    // (Crack goes by the rock: no one price.)
    if d == 8 { tr_args("about {0}", &[&m]) } else { m }
}

fn priced(each: u32, d: usize, piece: bool) -> String {
    let m = money(each.into());
    match (d == 8, piece) {
        (true, _) => tr_args("about {0} a gram", &[&m]),
        (false, true) => tr_args("{0} each", &[&m]),
        (false, false) => tr_args("{0} a gram", &[&m]),
    }
}

fn supplies(l: &Lab) -> String {
    match l.batches {
        // (The owner, 2027-01-01: "buy supplies for meth lab is called buy Pseudoephedrine".)
        1 if l.at == 1 => tr("Pseudoephedrine for 1 batch"),
        n if l.at == 1 => tr_args("Pseudoephedrine for {0} batches", &[&n.to_string()]),
        1 => tr("Supplies for 1 batch"),
        n => tr_args("Supplies for {0} batches", &[&n.to_string()]),
    }
}

fn batches(n: u32) -> String {
    if n == 1 { tr("1 batch") } else { tr_args("{0} batches", &[&n.to_string()]) }
}

fn cook(l: &Lab) -> String {
    match l.doing {
        _ if !l.hired => tr(if l.at == 2 { "No cook, made while you're there" } else { "No cook, you cook it" }),
        Doing::Dry => tr(if l.at == 1 { "Cook is out of pseudoephedrine" } else { "Cook is waiting for supplies" }),
        Doing::Full => tr("No room left, cook stopped"),
        Doing::Shut => tr("Shut down, cook is waiting"),
        _ => tr("Your cook is working"),
    }
}

fn pct(a: u32, b: u32) -> u8 {
    (a * 100 / b.max(1)).min(100) as u8
}

/// "Fly 220g": the grams stay out of the words to translate.
fn tag(t: &str) -> String {
    for w in ["Fly ", "Add "] {
        if let Some(n) = t.strip_prefix(w) {
            return tr_args(&format!("{w}{{0}}"), &[n]);
        }
    }
    tr(t)
}

fn way(w: &Way, piece: bool, does: Press) -> Row {
    let line = AlleyLine { name: tr(w.name), under: tr(w.what), right: money(w.each.into()), right_under: per(piece), ..AlleyLine::default() };
    match &w.tag {
        Some(t) => row(AlleyLine { button: Some(tag(t)), dim: !w.on, ..line }, if w.on { Does::Press(does) } else { Does::Nothing }),
        None => row(AlleyLine { switch: Some(w.on), ..line }, Does::Press(does)),
    }
}

/// A place's own button. (Its price is on it; without one, what A does.)
fn place(a: &Act) -> Row {
    let says = if a.value.is_empty() { tr("Choose") } else { a.value.clone() };
    row(AlleyLine { name: tr(&a.name), button: Some(says), dim: !a.on, ..AlleyLine::default() }, if a.on { Does::Press(Press::Place(a.key)) } else { Does::Nothing })
}

fn kind(d: &Drug) -> AlleyLine {
    AlleyLine { name: format!("{}, {}", tr(d.name), d.have), under: priced(d.each, d.at, d.piece), pic: Some(AlleyPic::Drug(d.at)), ..AlleyLine::default() }
}

impl Browser {
    /// What is on the page now, down it.
    fn rows(&self, v: &View) -> Vec<Row> {
        match self.over {
            Over::Order(_) => vec![],
            Over::Lab(w) => v.labs.iter().find(|l| l.at == w).map(|l| self.lab(l)).unwrap_or_default(),
            Over::Drug(i) => v.rest.iter().find(|d| d.at == i).map(|d| d.ways.iter().map(|w| way(w, d.piece, Press::Way(i, w.id))).collect()).unwrap_or_default(),
            Over::None if self.tab == BAG => v.bag.as_ref().map(|b| bag(b, v.labs.iter().any(|l| l.at == 0 && l.owned))).unwrap_or_default(),
            Over::None if self.tab == ORDERS => v.orders.iter().map(|o| row(AlleyLine {
                name: tr(o.what.split(" (").next().unwrap_or(&o.what)),
                under: if o.here { tr("Comes to La Casita") } else if o.going { tr_args("{0}, on your map", &[&o.away]) } else { tr_args("{0}, {1}", &[&tr(o.area), &o.away]) },
                right: money(o.pay.into()), pic: Some(AlleyPic::Drug(o.kind)), ..AlleyLine::default()
            }, Does::Open(Over::Order(o.id)))).collect(),
            Over::None => {
                let mut all: Vec<Row> = v.owed.iter().map(|&(key, sum)| row(AlleyLine { name: tr("You are owed money"), under: tr("From your drug sales"), button: Some(tr_args("Collect {0}", &[&money(sum.unsigned_abs())])), ..AlleyLine::default() }, Does::Press(Press::Place(key)))).collect();
                all.extend(v.labs.iter().map(|l| {
                    let pic = l.photo.clone().map(AlleyPic::File).or(Some(AlleyPic::Drug(l.drug)));
                    let line = AlleyLine { lab: true, name: tr(l.name), pic, ..AlleyLine::default() };
                    if !l.owned {
                        let price = l.acts.iter().find(|a| a.key == l.key && a.on).map(|a| a.value.clone()).unwrap_or_default();
                        return row(AlleyLine { under: tr("For sale"), third: price, ..line }, Does::Open(Over::Lab(l.at)));
                    }
                    row(AlleyLine { under: l.have.clone(), third: cook(l), bar: Some(pct(l.supplies, l.cap)), foot: supplies(l), red: l.batches == 0, ..line }, Does::Open(Over::Lab(l.at)))
                }));
                if !v.rest.is_empty() {
                    all.push(title("Left from Juan", String::new()));
                    all.extend(v.rest.iter().map(|d| row(AlleyLine { name: tr(d.name), ..kind(&Drug { ways: vec![], ..d.clone() }) }, Does::Open(Over::Drug(d.at)))).zip(&v.rest).map(|(mut r, d)| {
                        r.line.name = format!("{}, {}", tr(d.name), d.have);
                        r.line.right = tr(if d.on { "Selling" } else { "Not selling" });
                        r
                    }));
                }
                all
            }
        }
    }

    fn lab(&self, l: &Lab) -> Vec<Row> {
        if !l.owned {
            let mut all = vec![title("Make it yours", String::new())];
            all.extend(l.acts.iter().map(place));
            // (Locked: what opens it.)
            if !l.note.is_empty() && !l.acts.iter().any(|a| a.on) {
                all.push(Row { line: AlleyLine { name: tr("Own a normal business first"), under: tr(&l.note), ..AlleyLine::default() }, does: None, pick: None });
            }
            return all;
        }
        let mut all = vec![title("Make it", String::new())];
        let load = l.loads.get(self.load.min(l.loads.len().saturating_sub(1))).copied();
        let per_batch = [1, 4, 5][l.at.min(2)];
        let (have, most) = (l.supplies / per_batch, l.cap / per_batch);
        // (Juan brings no more than there is room for.)
        let fits = load.is_some_and(|(n, _)| l.at > 0 || l.supplies + l.coming + n <= l.cap);
        all.push(Row {
            line: AlleyLine {
                name: supplies(l),
                right: if l.coming > 0 { tr_args("{0} more coming", &[&l.coming.to_string()]) } else { tr_args("{0} of {1}", &[&have.to_string(), &most.to_string()]) },
                bar: Some(pct(l.supplies, l.cap)), red: l.batches == 0,
                pick: load.map(|(n, _)| match l.at { 0 => batches(n), 1 => tr("Buy Pseudoephedrine"), _ => tr("Fill it up") }),
                arrows: l.loads.len() > 1,
                button: Some(match load {
                    Some((_, price)) if fits => if l.at == 0 { tr_args("Juan, {0}", &[&money(price.into())]) } else { tr_args("Buy, {0}", &[&money(price.into())]) },
                    Some(_) => tr("No room"),
                    None => tr("Full"),
                }),
                dim: !fits,
                ..AlleyLine::default()
            },
            does: Some(if fits { Does::Press(Press::Supplies(l.at, self.load.min(l.loads.len().saturating_sub(1)))) } else { Does::Nothing }),
            pick: Some(Pick::Load),
        });
        let under = match l.doing {
            _ if !l.hired => tr_args("Free to hire, takes {0}% of sales", &[&l.cut.to_string()]),
            Doing::Works(m) => tr_args("Next batch in {0} min, takes {1}%", &[&m.to_string(), &l.cut.to_string()]),
            _ => cook(l),
        };
        all.push(row(AlleyLine { name: tr("Cook"), under, button: Some(tr(if l.hired { "Fire" } else { "Hire" })), dim: l.hired, ..AlleyLine::default() }, Does::Press(Press::Cook(l.at))));
        all.push(title("Sell it", String::new()));
        if !l.packed.is_empty() {
            let under = tr(["Hold LT and A on Raymond", "Hold LT and A on Jim Bob", "Hold LT and A on Jeff"][l.at.min(2)]);
            all.push(row(AlleyLine { name: tr_args("Packed: {0}", &[&l.packed]), under, button: Some(tr("Put it back")), dim: true, ..AlleyLine::default() }, Does::Press(Press::Unpack(l.at))));
        }
        let step = self.step.unwrap_or(usize::MAX).min(l.steps.len().saturating_sub(1));
        let pack = l.steps.get(step);
        all.push(Row {
            line: AlleyLine {
                name: tr("Distribute"), under: tr(["Raymond hands you the bag", "Jim Bob hands you the bag", "Jeff hands you the bag"][l.at.min(2)]), right: about(l.each, l.drug), right_under: per(l.piece),
                pick: Some(pack.map_or_else(|| tr("Nothing to pack"), |p| p.1.clone())), arrows: l.steps.len() > 1, button: Some(tr("Pack my bag")), dim: pack.is_none(), ..AlleyLine::default()
            },
            does: Some(pack.map_or(Does::Nothing, |p| Does::Press(Press::Pack(l.at, p.0)))),
            pick: Some(Pick::Step),
        });
        all.extend(l.ways.iter().map(|w| way(w, l.piece, Press::Lab(l.at, w.id))));
        if !l.acts.is_empty() {
            all.push(title("The place", String::new()));
            all.extend(l.acts.iter().map(place));
        }
        all
    }

    fn input(&mut self, v: &View, act: u32) -> Option<Press> {
        if let Over::Order(id) = self.over {
            let Some(o) = v.orders.iter().find(|o| o.id == id) else {
                (self.over, self.at) = (Over::None, 0);
                return None;
            };
            let all = choices(o);
            self.at = self.at.min(all.len() - 1);
            if act & BACK != 0 {
                (self.over, self.at) = (Over::None, self.under);
            } else if act & (UP | DOWN) != 0 {
                self.at = moved(self.at, all.len(), act & (UP | DOWN));
            } else if act & CONFIRM != 0 {
                let ask = all[self.at].1;
                self.at = 0;
                if ask == Ask::Drop {
                    self.over = Over::None;
                }
                return Some(Press::Order(id, ask));
            }
            return None;
        }
        // (Bought or sold while he looks: other buttons, and not the one he was
        // on. A sold one is left, its first is to buy it again.)
        if let Over::Lab(w) = self.over && let Some(l) = v.labs.iter().find(|l| l.at == w) && l.owned != self.his {
            (self.his, self.at) = (l.owned, 0);
            if !l.owned {
                (self.over, self.at) = (Over::None, self.under);
                return None;
            }
        }
        let rows = self.rows(v);
        // (What he looked at is gone.)
        if rows.is_empty() && self.over != Over::None {
            (self.over, self.at) = (Over::None, 0);
            return None;
        }
        let all: Vec<&Row> = rows.iter().filter(|r| r.does.is_some()).collect();
        self.at = self.at.min(all.len().saturating_sub(1));
        let on = all.get(self.at);
        if act & BACK != 0 {
            if self.over == Over::None {
                self.open = false;
            } else {
                (self.over, self.at) = (Over::None, self.under);
            }
        } else if act & (UP | DOWN) != 0 {
            self.at = moved(self.at, all.len().max(1), act & (UP | DOWN));
        } else if act & (LEFT | RIGHT) != 0 && self.over != Over::None {
            let n = |at: usize, n: usize| if n == 0 { 0 } else if act & LEFT != 0 { (at + n - 1) % n } else { (at + 1) % n };
            if let (Over::Lab(w), Some(p)) = (self.over, on.and_then(|r| r.pick))
                && let Some(l) = v.labs.iter().find(|l| l.at == w)
            {
                match p {
                    Pick::Load => self.load = n(self.load.min(l.loads.len().saturating_sub(1)), l.loads.len()),
                    Pick::Step => self.step = Some(n(self.step.unwrap_or(usize::MAX).min(l.steps.len().saturating_sub(1)), l.steps.len())),
                }
            }
        } else if act & (PREV_PAGE | NEXT_PAGE | LEFT | RIGHT) != 0 {
            if self.over == Over::None {
                self.tab = if act & (PREV_PAGE | LEFT) != 0 { (self.tab + TABS - 1) % TABS } else { (self.tab + 1) % TABS };
                self.at = 0;
            }
        } else if act & CONFIRM != 0 {
            match on.and_then(|r| r.does) {
                Some(Does::Open(over)) => {
                    (self.over, self.under, self.at, self.step) = (over, self.at, 0, None);
                    self.his = v.labs.iter().any(|l| over == Over::Lab(l.at) && l.owned);
                }
                Some(Does::Press(p)) => return Some(p),
                _ => {}
            }
        }
        None
    }
}

fn bag(b: &Bag, house: bool) -> Vec<Row> {
    let name = match b.place {
        Place::Back => "Backpack, on your back",
        Place::Car => "Backpack, in your car",
        Place::Away => "Backpack, marked on your map",
    };
    let line = |line| Row { line, does: None, pick: None };
    let mut all = vec![line(AlleyLine { name: tr(name), right: tr_args("{0}% full", &[&b.full.to_string()]), bar: Some(b.full), gold: true, ..AlleyLine::default() })];
    all.push(title("Sell on the street", tr(if b.place != Place::Back { "Off: wear the bag first" } else if b.lines.iter().any(|d| d.on) { "On: buyers text you" } else { "Off" })));
    all.extend(b.lines.iter().map(|d| row(AlleyLine { switch: Some(d.on), ..kind(d) }, Does::Press(Press::Switch(d.at)))));
    all.push(line(AlleyLine { name: tr("All of it on the street"), under: tr(if b.cook { "Before your cook's cut" } else { "One buyer at a time" }), right: tr_args("about {0}", &[&money(b.street)]), ..AlleyLine::default() }));
    all.push(title("Had enough?", String::new()));
    all.push(row(AlleyLine { name: tr("Sell the whole bag"), under: tr_args("The nearest buyer pays {0}", &[&money(b.whole)]), button: Some(tr("Waypoint")), ..AlleyLine::default() }, Does::Press(Press::Whole)));
    if b.place == Place::Back && house {
        all.push(line(AlleyLine { name: tr("Give it back"), under: tr("Hold LT on Raymond, Jim Bob or Jeff"), ..AlleyLine::default() }));
    }
    if b.place == Place::Back {
        all.push(line(AlleyLine { name: tr("Keep it for later"), under: tr("Put the bag in a car trunk"), ..AlleyLine::default() }));
    }
    all
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.alley.open {
        return false;
    }
    let v = now();
    if let Some(press) = a.alley.input(&v, act) {
        if let Press::Place(key) = press {
            shop::ask(key);
            let own = v.labs.iter().find_map(|l| l.acts.iter().find(|x| x.key == key).map(|x| (l.name, x)));
            if let Some((name, x)) = own {
                let price = if x.value.is_empty() { String::new() } else { format!(" {}", tr_args("for {0}", &[&x.value])) };
                a.notice_refused = false;
                a.notice = Some((format!("{}: {}{price}...", tr(name), tr(&x.name).to_lowercase()), std::time::Instant::now()));
            }
        } else {
            alleylist::ask(press);
        }
        tracing::info!("phone shop: Silk Alley: {press:?}");
    }
    true
}

pub(super) fn page(a: &App, notice: Option<String>) -> Page {
    Page { alley: Some(draw(&a.alley, &now(), notice)), ..Page::default() }
}

/// What those who bought say of him; the last two by how many there were.
const REVIEWS: &[&str] = &[
    "5/5  \"real one. dont short nobody\"", "4/5  \"good stuff. seller was sweating a lot\"", "5/5  \"in and out. no small talk\"", "5/5  \"my cousin saw god\"", "3/5  \"told me to stop calling him bro\"",
    "5/5  \"weight was right for once\"", "4/5  \"fire but why he bring a boat\"", "5/5  \"best alley in leonida\"", "2/5  \"cops everywhere. good price tho\"", "5/5  \"tell him big mike sent you\"",
];

fn reviews(deals: u32) -> Vec<String> {
    let deals = deals as usize;
    (0..deals.min(2)).map(|k| tr(REVIEWS[(deals - 1 - k) % REVIEWS.len()])).collect()
}

fn draw(b: &Browser, v: &View, notice: Option<String>) -> Alley {
    let deals = if v.respect.0.is_empty() { super::tr_n("1 deal", "{0} deals", v.deals.into(), &[]) } else { tr_args("{0}, respect {1}%", &[&tr(v.respect.0), &v.respect.1.to_string()]) };
    let tabs = [tr("Labs"), tr("My bag"), if v.orders.is_empty() { tr("Orders") } else { tr_args("Orders ({0})", &[&v.orders.len().to_string()]) }];
    let worth = v.bag.as_ref().map(|b| [tr("In your bag"), money(b.whole)]).unwrap_or_default();
    let base = Alley { sub: deals, worth, tabs, tab: b.tab, title: tr("Silk Alley"), chosen: b.at, notice, reviews: reviews(v.deals), ..Alley::default() };
    if let Some(o) = v.orders.iter().find(|o| b.over == Over::Order(o.id)) {
        let mut said: Vec<(bool, String)> = o.said.iter().map(|t| (false, tr(t))).collect();
        if o.going {
            said.extend([(true, tr(yes(o))), (false, tr(&o.coming))]);
        }
        return Alley {
            order: Some(AlleyOrder { said, want: tr(&o.what), pay: money(o.pay.into()), place: tr_args("{0}, {1}", &[&tr(o.area), &o.away]) }),
            acts: choices(o).iter().map(|c| tr(c.0)).collect(),
            hints: [tr("A  Choose"), String::new(), tr("B  Back")],
            ..base
        };
    }
    let rows = b.rows(v);
    let can: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].does.is_some()).collect();
    let chosen = can.get(b.at.min(can.len().saturating_sub(1))).copied();
    let on = chosen.map(|i| &rows[i]);
    let head = match b.over {
        Over::Lab(w) => v.labs.iter().find(|l| l.at == w).map(|l| AlleyLine {
            name: tr(l.name), under: if l.owned { l.have.clone() } else { tr("For sale") }, third: if !l.owned { tr(["Makes crack", "Makes meth", "Makes acid"][l.at.min(2)]) } else if !l.note.is_empty() { tr(&l.note) } else if l.by_cook.is_empty() { String::new() } else { tr_args("{0} of it made by your cook", &[&l.by_cook]) },
            pic: l.photo.clone().map(AlleyPic::File).or(Some(AlleyPic::Drug(l.drug))), ..AlleyLine::default()
        }),
        Over::Drug(i) => v.rest.iter().find(|d| d.at == i).map(|d| AlleyLine { name: tr(d.name), under: d.have.clone(), third: tr("Left from Juan"), pic: Some(AlleyPic::Drug(i)), ..AlleyLine::default() }),
        _ => None,
    };
    let a = match on {
        Some(Row { does: Some(Does::Open(_)), .. }) => tr("A  Open"),
        Some(Row { line, .. }) if line.switch.is_some() => tr("A  Sell or stop"),
        Some(Row { does: Some(Does::Press(_)), .. }) => tr("A  Choose"),
        _ => String::new(),
    };
    let middle = if b.over == Over::None { tr("LB RB  Tabs") } else if on.is_some_and(|r| r.line.arrows) { tr("< >  Amount") } else { String::new() };
    let empty = match b.tab {
        BAG => [tr("Your bag is empty."), tr("Pack it on a lab's page.")],
        ORDERS => [tr("No messages yet."), tr(if v.bag.is_some() { "Buyers will text you soon." } else { "Pack your bag in Labs to start selling." })],
        _ => [tr("Nothing here yet."), tr("Look again in a moment.")],
    };
    Alley { head, lines: rows.into_iter().map(|r| r.line).collect(), chosen: chosen.unwrap_or(usize::MAX), empty, hints: [a, middle, tr("B  Back")], ..base }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_hle_photo::photo;

    mod larp_hle_photo {
        /// (`LARP_UI`: a folder with the buildings' pictures.)
        pub fn photo(name: &str) -> Option<std::path::PathBuf> {
            std::env::var_os("LARP_UI").map(|d| std::path::PathBuf::from(d).join(name))
        }
    }

    fn view() -> View {
        let w = |id, name, what, each, on, tag: Option<&str>| Way { id, name, what, each, on, tag: tag.map(Into::into) };
        let steps = |n: u32, by: u32, unit: &str| (1..=n / by).map(|k| (k * by * if unit == "g" && by == 28 { 10 } else { 1 }, format!("{}{unit}", k * by))).collect::<Vec<_>>();
        let lab = |at: usize, name, file: &str, have: &str| Lab { at, drug: 8 + at, name, photo: photo(file), owned: true, have: have.into(), cut: 25, ..Lab::default() };
        let act = |key, name: &str, value: &str, on| Act { key, name: name.into(), value: value.into(), on };
        let o = |id, what: &str, kind, pay, area, going| Order { id, what: what.into(), kind, pay, area, away: if going { "350 ft".into() } else { "1.4 mi".into() }, here: false, going, said: ["yo you the one selling on the alley?".into(), format!("need {what}. i got cash")], coming: "bet. hurry up its hot out here".into() };
        let d = |at, name, have: &str, each, piece, on| Drug { at, name, have: have.into(), each, piece, on, ways: vec![] };
        View {
            ready: true,
            labs: vec![
                Lab { by_cook: "84g".into(), hired: true, doing: Doing::Works(6), supplies: 12, cap: 20, batches: 12, loads: vec![(1, 600), (5, 2_850), (10, 5_400)], steps: steps(223, 28, "g"), each: 290,
                    ways: vec![w(alleylist::DOOR, "Front door", "They walk up to La Casita", 240, true, None), w(alleylist::TYRONE, "Raymond", "He sells for you", 120, false, None), w(alleylist::NORTH, "Fly it north", "Your plane, from Southpoint", 140, true, Some("Fly 220g"))], acts: vec![act(0xe3e0_0ff5, "Armed guards", "$60,000", true)], note: "Raymond is selling".into(), ..lab(0, "La Casita", "e3e00ff0.png", "223g of crack") },
                Lab { supplies: 60, cap: 80, batches: 15, loads: vec![(5, 4_000)], steps: steps(120, 40, "g"), each: 150, ways: vec![w(alleylist::TYRONE, "Jim Bob", "He sells for you", 72, true, None), w(alleylist::ADD, "Add to stock", "What you carry or cooked", 150, true, Some("Add 40g")), w(alleylist::NORTH, "Fly it north", "Your plane, from Southpoint", 105, false, Some("Need airfield"))], ..lab(1, "Meth lab", "e3e00070.png", "120g of meth") },
                Lab { hired: true, doing: Doing::Dry, cap: 100, loads: vec![(20, 30_000)], packed: "4 sheets".into(), steps: steps(12, 1, " sheets"), each: 1_100, piece: true, ways: vec![w(alleylist::TYRONE, "Jeff", "He sells for you", 528, true, None)], by_cook: "5 sheets".into(), acts: vec![act(0x21, "Better equipment", "Installed", false), act(0x22, "Buy security", "$20,000", true), act(0x23, "Sell it", "$60,000", true)], ..lab(2, "Acid Lab", "e3e00080.png", "12 sheets of acid") },
            ],
            bag: Some(Bag { full: 32, place: Place::Back, lines: vec![d(8, "Crack", "200g", 290, false, true), d(9, "Meth", "60g", 150, false, true), d(10, "Acid", "6 sheets", 1_100, true, false)], street: 73_600, whole: 29_100, cook: true }),
            rest: vec![],
            orders: vec![o(1, "57g of meth", 9, 9_690, "Little Cuba", false), o(2, "3.5g of crack (8-ball)", 8, 1_120, "Vice Beach", true)],
            deals: 37,
            respect: ("Supplier", 67),
            owed: None,
        }
    }

    fn with_rest() -> View {
        let way = |id, name, tag: Option<&str>| Way { id, name, what: "You bring it to buyers", each: 170, on: true, tag: tag.map(Into::into) };
        View { rest: vec![Drug { at: 6, name: "Crystal", have: "368g".into(), each: 170, piece: false, on: true, ways: vec![way(0, "Distribute", None), way(1, "Fly it north", Some("Fly 368g"))] }], ..view() }
    }

    #[test]
    fn he_buys_hires_packs_and_sells() {
        let v = with_rest();
        let mut b = Browser { open: true, load: 1, ..Browser::default() };
        let mut go = |acts: &[u32]| acts.iter().map(|&a| b.input(&v, a)).last().flatten();
        // La Casita: five batches, then ten; a cook; 196 g in the bag; the door.
        assert_eq!(go(&[CONFIRM, CONFIRM]), Some(Press::Supplies(0, 1)));
        assert_eq!(go(&[RIGHT, CONFIRM]), None, "no room for ten");
        assert_eq!(go(&[DOWN, CONFIRM]), Some(Press::Cook(0)));
        assert_eq!(go(&[DOWN, LEFT, CONFIRM]), Some(Press::Pack(0, 1_680)));
        assert_eq!(go(&[DOWN, CONFIRM]), Some(Press::Lab(0, alleylist::DOOR)));
        assert_eq!(go(&[DOWN, CONFIRM]), Some(Press::Lab(0, alleylist::TYRONE)));
        // Its guards, under the rest.
        assert_eq!(go(&[DOWN, DOWN, CONFIRM]), Some(Press::Place(0xe3e0_0ff5)));
        // Back at the lab he came from; the acid lab's bag goes back.
        assert_eq!(go(&[BACK, DOWN, DOWN, CONFIRM, DOWN, DOWN, CONFIRM]), Some(Press::Unpack(2)));
        // What Juan left.
        assert_eq!(go(&[BACK, DOWN, CONFIRM, DOWN, CONFIRM]), Some(Press::Way(6, 1)));
        // The bag: each kind on or off, the whole of it.
        assert_eq!(go(&[BACK, NEXT_PAGE, CONFIRM]), Some(Press::Switch(8)));
        assert_eq!(go(&[DOWN, DOWN, DOWN, CONFIRM]), Some(Press::Whole));
        assert_eq!(go(&[NEXT_PAGE, CONFIRM, CONFIRM]), Some(Press::Order(1, Ask::Go)));
        assert_eq!(go(&[DOWN, CONFIRM]), Some(Press::Order(1, Ask::Drop)));
        assert!(go(&[BACK]).is_none());
        assert!(!b.open);
        // One that went away while he looked; a lab that was sold.
        for over in [Over::Order(77), Over::Lab(7), Over::Drug(3)] {
            let mut b = Browser { open: true, over, ..Browser::default() };
            assert_eq!((b.input(&v, CONFIRM), b.over, b.open), (None, Over::None, true));
        }
        // Nothing owned, nothing known: nothing to fall over.
        for tab in 0..TABS {
            let mut b = Browser { open: true, tab, ..Browser::default() };
            for a in [DOWN, CONFIRM, LEFT, UP, CONFIRM] {
                assert_eq!(b.input(&View::default(), a), None);
            }
            draw(&b, &View::default(), None);
        }
    }

    #[test]
    fn a_lab_is_bought_here_and_left_when_sold() {
        let mut v = view();
        v.labs[2].owned = false;
        v.labs[2].acts = vec![Act { key: 7, name: "Buy".into(), value: "$1".into(), on: true }];
        let mut b = Browser { open: true, ..Browser::default() };
        for a in [DOWN, DOWN, CONFIRM] {
            assert_eq!(b.input(&v, a), None);
        }
        assert_eq!(b.input(&v, CONFIRM), Some(Press::Place(7)));
        // His now: the same page, its first row; sold again: back at the list.
        let his = view();
        b.input(&his, DOWN);
        assert_eq!((b.over, b.at), (Over::Lab(2), 1));
        assert_eq!((b.input(&v, CONFIRM), b.over, b.at), (None, Over::None, 2));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn alley_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let show = |name: &str, b: Browser, v: &View| {
            let p = Page { alley: Some(draw(&b, v, None)), ..Page::default() };
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(&p, 512, 1024).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("alley-{name}.raw")), raw).unwrap();
            let desk = larp_gpu::phonescreen::Desk { apps: vec![(larp_gpu::phonescreen::AppIcon::Underworld, "Underworld".into())], open: Some(0), ..Default::default() };
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(&Page { desk: Some(desk), ..p }, 1920, 1080).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("desk-{name}.raw")), raw).unwrap();
        };
        let v = view();
        let open = || Browser { open: true, load: 1, ..Browser::default() };
        show("labs", open(), &v);
        show("casita", Browser { over: Over::Lab(0), at: 2, step: Some(6), ..open() }, &v);
        show("acid", Browser { over: Over::Lab(2), at: 2, ..open() }, &v);
        show("meth", Browser { over: Over::Lab(1), at: 4, ..open() }, &v);
        show("bag", Browser { tab: BAG, ..open() }, &v);
        show("orders", Browser { tab: ORDERS, ..open() }, &v);
        show("order", Browser { tab: ORDERS, over: Over::Order(1), ..open() }, &v);
        show("rest", Browser { at: 3, ..open() }, &with_rest());
        show("drug", Browser { over: Over::Drug(6), ..open() }, &with_rest());
        let mut none = view();
        (none.labs[1].owned, none.labs[2].owned, none.bag) = (false, false, None);
        show("none", open(), &none);
        none.labs[2].acts = vec![Act { key: 0, name: "Buy".into(), value: "$100,000".into(), on: true }, Act { key: 0x25, name: "Rent from Brian".into(), value: "$5,000 a day".into(), on: true }];
        none.labs[1].acts = vec![Act { key: 0, name: "For sale to business owners".into(), value: "Locked".into(), on: false }];
        none.labs[1].note = "The cheapest is Bump & Grind Coffee, $45,000".into();
        none.owed = Some((1, 12_500));
        show("list", open(), &none);
        show("buy", Browser { over: Over::Lab(2), ..open() }, &none);
        show("locked", Browser { over: Over::Lab(1), ..open() }, &none);
        show("place", Browser { over: Over::Lab(2), at: 5, his: true, ..open() }, &v);
        show("empty", Browser { tab: BAG, ..open() }, &none);
    }
}
