//! The VC Network Master Terminal on Jason's computers: everything he runs in
//! one place ("a master control terminal that will be a program on jasons
//! computers", "like a vc network master control terminal", the owner,
//! 2026-12-31 17:31 UTC). What needs him now, then a page for each part of the
//! network. Its buttons ask the shop for the same things as the apps' own, or
//! open the app at that thing; the app closed, he is back here.

use super::empirepage::is_op;
use super::{Action, App, BACK, CONFIRM, DOWN, LEFT, Level, NEXT_PAGE, PREV_PAGE, Page, RIGHT, Target, UP, actions, buttons, money, net_of, price_word, shop, tr, tr_args, tr_n};
use super::{BANK, CREW, GARAGE, SETTINGS, SHILLOW, UNDERWORLD, WEATHER};
use larp_gpu::phonescreen::{AppIcon, Light, Term, TermAct, TermBody, TermBox, TermCard, TermRow, TermSide};
use shop::empire::{self, Op, Stand};
use shop::{Detail, bank, chat, hitlist, shillow, weather};
use std::path::PathBuf;

const TABS: [&str; 8] = ["Overview", "Places", "Money", "Police", "Garage", "Crew", "Contracts", "Weather"];
const OVERVIEW: usize = 0;
const EMPIRE: usize = 1;
const MONEY: usize = 2;
const CARS: usize = 4;
const SKY: usize = 7;
/// The lawyer's two favours (apps/larp shopbribes.rs).
const CLEAR: u32 = 0x4252_0001;
const LOOK: u32 = 0x4252_0002;
/// Out of Leonida Law's cell: only listed while he sits in it.
const BOND: u32 = 0x4252_0003;
/// The words of the shop's own waypoint button.
const WAYPOINT: &str = "Set waypoint";

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    tab: usize,
    at: usize,
    /// What the cursor is on, by its own name: a list that changes under it
    /// must not put another thing's button there.
    on: String,
    act: Option<usize>,
    /// A shop's page was opened from here: B on it comes back.
    pub(super) item: bool,
}

/// What a button does.
#[derive(Clone, Debug, PartialEq)]
enum Does {
    Ask(u32),
    /// The shop's page of this row.
    Item(u32),
    App(usize),
    Alley,
    Hit(u32),
    Text(usize),
    Vehicle(usize),
    Sky(usize),
}

#[derive(Clone, Default)]
struct Thing {
    id: String,
    row: TermRow,
    card: Option<TermCard>,
    side: TermSide,
    /// For each of the side's buttons that can be pressed.
    does: Vec<Does>,
}

impl Thing {
    /// With one button more.
    fn with(mut self, name: String, value: String, does: Does) -> Thing {
        self.side.acts.insert(self.does.len(), TermAct { name, value, off: false });
        self.does.push(does);
        self
    }
}

fn dollars(v: i64) -> String {
    if v < 0 { format!("-{}", money(v.unsigned_abs())) } else { money(v as u64) }
}

fn photo(details: &[Detail], key: u32) -> Option<PathBuf> {
    details.iter().find(|d| d.key == key).and_then(|d| d.picture.clone()).filter(|p| p.exists())
}

/// A row and its page with the same words.
fn plain(id: &str, icon: AppIcon, pic: Option<PathBuf>, name: String, line: String, value: String) -> Thing {
    Thing {
        id: id.into(),
        row: TermRow { photo: pic.clone(), icon: Some(icon), name: name.clone(), line: line.clone(), value, light: Light::Plain },
        side: TermSide { photo: pic, icon: Some(icon), name, line, ..TermSide::default() },
        ..Thing::default()
    }
}

/// The shop's buttons of a row, as this page's.
fn shop_acts(t: &mut Thing, key: u32, all: &[Action], sale: Option<String>) {
    // (The company asks for a second press, on its own page.)
    let opens = |k: u32| k == shop::PANDAMART || k != key && buttons(k).len() > 1;
    let mut can: Vec<(TermAct, Does)> = all.iter().filter(|x| x.enabled).map(|x| {
        let does = if x.target == Target::Link || opens(x.key) { Does::Item(x.key) } else { Does::Ask(x.key) };
        let price = x.value.as_deref().filter(|p| *p != "-").map(price_word).unwrap_or_default();
        (TermAct { name: tr(&x.label), value: price, off: false }, does)
    }).collect();
    if let Some(i) = all.iter().filter(|x| x.enabled).position(|x| x.label == WAYPOINT) {
        let mut way = can.remove(i);
        way.0 = match &sale {
            Some(worth) => TermAct { name: tr("Start a sale"), value: worth.clone(), off: false },
            None => TermAct { name: tr("Mark it on the map"), value: String::new(), off: false },
        };
        let to = if sale.is_some() { 0 } else { can.len() };
        can.insert(to, way);
    }
    for (a, d) in can {
        t.side.acts.push(a);
        t.does.push(d);
    }
    t.side.acts.extend(all.iter().filter(|x| !x.enabled && x.key != key).map(|x| TermAct { name: tr(&x.label), value: x.value.as_deref().map(super::voice_word).unwrap_or_default(), off: true }));
}

/// How an operation stands: its word and colour.
fn state(o: &Op) -> (String, Light) {
    match o.stand {
        Stand::Theirs(_) => (tr("For sale"), Light::Plain),
        Stand::Lesson(_) => (tr("Trouble"), Light::Bad),
        Stand::Runs if o.cap > 0 && o.stock >= o.cap => (tr("Full"), Light::Good),
        Stand::Runs if o.supplies == 0 && o.supply_cap > 0 => (tr("Out of supplies"), Light::Bad),
        Stand::Runs if o.supplies * 4 < o.supply_cap => (tr("Low supplies"), Light::Low),
        Stand::Runs if o.cap > 0 && o.stock * 5 >= o.cap * 4 => (tr("Ready to sell"), Light::Good),
        Stand::Runs => (tr("Running"), Light::Blue),
    }
}

fn fill_cost(ops: &[Op]) -> (usize, i64) {
    ops.iter().filter(|o| o.fill > 0).fold((0, 0), |s, o| (s.0 + 1, s.1 + o.fill))
}

fn place(o: &Op, all: &[Op], fill_all: u32, details: &[Detail]) -> Thing {
    let pic = photo(details, o.key);
    let (word, light) = state(o);
    let his = !matches!(o.stand, Stand::Theirs(_));
    let runs = o.stand == Stand::Runs;
    let worth = if his { dollars(o.worth) } else if shop::free() { tr("Free") } else { dollars(o.price) };
    let mut t = plain(o.name, AppIcon::Underworld, pic.clone(), tr(o.name), tr_args("Makes {0}", &[&tr(o.product)]), worth.clone());
    (t.row.light, t.row.line) = (light, word.clone());
    t.card = Some(TermCard {
        photo: pic,
        state: word,
        light,
        name: tr(o.name),
        worth: worth.clone(),
        grey: !his,
        line: match o.stand {
            Stand::Lesson(n) => tr_args("{0} still run it, {1} to go", &[o.gang, &n.to_string()]),
            _ => tr(o.product),
        },
        bars: if runs { vec![(tr("Supplies"), o.supplies, o.supply_cap, if o.supplies * 4 < o.supply_cap { Light::Low } else { Light::Blue }), (tr("Stock"), o.stock, o.cap, Light::Good)] } else { Vec::new() },
    });
    if t.card.as_ref().is_some_and(|c| !c.bars.is_empty()) {
        t.card.as_mut().unwrap().line.clear();
    }
    let s = &mut t.side;
    s.big = worth.clone();
    match o.stand {
        Stand::Runs => {
            s.under = if o.stock == 0 { tr("Nothing to sell yet.") } else { tr_args("{0} of {1} in stock. {2}.", &[&o.stock.to_string(), &o.cap.to_string(), &tr(o.sells)]) };
            if o.cap > 0 && o.stock >= o.cap {
                s.warn = tr("The stock is full. Nothing more is made till you sell some.");
            } else if o.supplies == 0 && o.supply_cap > 0 {
                s.warn = tr("Out of supplies. Nothing is made till you buy more.");
            }
            s.facts.push((tr("Supplies"), tr_args("{0} of {1}", &[&o.supplies.to_string(), &o.supply_cap.to_string()])));
            if o.rate > 0.0 {
                s.facts.push((tr("Makes an hour"), format!("{}", (o.rate * 10.0).round() / 10.0)));
                if o.supplies > 0 {
                    s.facts.push((tr("Supplies last"), tr_n("1 in-game hour", "{0} in-game hours", ((o.supplies as f32 / o.rate).ceil() as u64).max(1), &[])));
                }
            }
            for line in [&o.now, &o.left].into_iter().flatten() {
                s.line = tr(line);
            }
            if let Some(n) = &o.note {
                s.line = tr(n);
            }
        }
        Stand::Lesson(_) => s.warn = tr("Teach them a lesson and they work for you."),
        Stand::Theirs(can) => {
            s.under = tr(o.sells);
            if !can {
                s.warn = tr("Own a business first");
            } else if let Some(n) = &o.note {
                s.warn = tr(n);
            }
        }
    }
    let shown: Vec<Action> = actions(o.key);
    shop_acts(&mut t, o.key, &shown, (runs && o.stock > 0).then_some(worth));
    let (n, sum) = fill_cost(all);
    if his && n > 1 {
        t = t.with(tr("Fill every place"), dollars(sum), Does::Ask(fill_all));
    }
    t
}

fn owned(key: u32) -> bool {
    let l = shop::live(key);
    [&l.tag, &l.price].into_iter().flatten().any(|t| t.starts_with("Owned"))
}

/// Its name as the shop's lists have it.
fn named(d: &Detail) -> String {
    d.name.as_deref().map(tr).or_else(|| shop::listed().into_iter().find(|e| e.key == d.key).map(shop::shown)).unwrap_or_default()
}

/// A row of the shop: a business, a home.
fn row(d: &Detail, icon: AppIcon) -> Thing {
    let l = shop::live(d.key);
    let his = owned(d.key);
    let name = named(d);
    let price = if his { String::new() } else { price_word(&super::price_text(d.key)) };
    let line = l.lines.first().cloned().filter(|_| his).unwrap_or_else(|| tr(&d.group));
    let mut t = plain(&format!("{:x}", d.key), icon, d.picture.clone().filter(|p| p.exists()), name.clone(), line.clone(), price.clone());
    t.side.line = tr(&d.about);
    t.side.big = price.clone();
    t.side.under = if his { l.lines.join(" ") } else { String::new() };
    t.card = Some(TermCard { photo: t.side.photo.clone(), state: tr(if his { "Yours" } else { "For sale" }), light: if his { Light::Good } else { Light::Plain }, name, worth: price, line, grey: !his, ..TermCard::default() });
    shop_acts(&mut t, d.key, &actions(d.key), None);
    t
}

fn group<'a>(details: &'a [Detail], name: &str) -> Vec<&'a Detail> {
    let shown = shop::listed();
    details.iter().filter(|d| d.group == name && d.parent.is_none() && shown.iter().any(|e| e.key == d.key)).collect()
}

fn wall(details: &[Detail]) -> Vec<Thing> {
    let v = empire::view();
    let mut all: Vec<Thing> = v.ops.iter().map(|o| place(o, &v.ops, v.fill_all, details)).collect();
    let shops = group(details, "Businesses");
    all.extend(shops.iter().filter(|d| owned(d.key)).map(|d| row(d, AppIcon::Business)));
    all.extend(group(details, "Homes").into_iter().filter(|d| owned(d.key)).map(|d| row(d, AppIcon::Homes)));
    // (What he can still buy last.)
    all.extend(shops.iter().filter(|d| !owned(d.key)).map(|d| row(d, AppIcon::Business)));
    all
}

fn bank_thing() -> Thing {
    let v = bank::view();
    let mut t = plain("bank", AppIcon::Bank, None, tr("Bank of Hialeah"), tr_args("{0} came in over the last 7 days", &[&dollars(v.week.iter().sum())]), dollars(v.balance));
    t.side.big = dollars(v.balance);
    t.side.line = String::new();
    t.side.under = tr("Your last payments");
    t.side.facts = v.log.iter().take(8).map(|l| (tr(&l.what), dollars(l.amount))).collect();
    t.with(tr("Open the bank"), String::new(), Does::App(BANK))
}

fn owed() -> Option<Thing> {
    let (key, sum) = empire::view().owed?;
    let mut t = plain("owed", AppIcon::Underworld, None, tr("You are owed money"), tr("From your drug sales"), dollars(sum));
    (t.row.light, t.side.big) = (Light::Good, dollars(sum));
    Some(t.with(tr("Collect it"), dollars(sum), Does::Ask(key)))
}

fn cash(details: &[Detail]) -> Vec<Thing> {
    let mut all = vec![bank_thing()];
    all.extend(owed());
    all.extend(group(details, "Businesses").into_iter().filter(|d| owned(d.key)).map(|d| row(d, AppIcon::Business)));
    for p in shillow::view().iter() {
        let Some(o) = &p.owned else { continue };
        let line = if o.rented { tr_args("Rented for {0} a day", &[&dollars(p.rent)]) } else if p.land { tr("Land") } else { tr("Empty") };
        let mut t = plain(&format!("p{}", p.id), AppIcon::Shillow, p.photo.clone().filter(|f| f.exists()), p.name.into(), line, dollars(p.price));
        t.side.big = dollars(p.price);
        t.side.facts = vec![(tr("You paid"), dollars(o.paid)), (tr("Rent so far"), dollars(o.collected))];
        all.push(t.with(tr("Open Shillow"), String::new(), Does::App(SHILLOW)));
    }
    all
}

/// The crooked lawyer's favours.
fn law(details: &[Detail]) -> Vec<Thing> {
    let all: Vec<Thing> = [CLEAR, LOOK, BOND].iter().filter(|k| **k != BOND || shop::live(BOND).price.is_some()).filter_map(|k| details.iter().find(|d| d.key == *k)).map(|d| {
        let l = shop::live(d.key);
        let word = l.tag.clone().filter(|_| l.disabled).unwrap_or_default();
        let price = price_word(&super::price_text(d.key));
        let mut t = plain(&format!("{:x}", d.key), AppIcon::Lawyer, d.picture.clone().filter(|p| p.exists()), named(d), l.lines.first().map(|x| tr(x)).unwrap_or_else(|| tr("Ready when you are")), if word.is_empty() { price.clone() } else { tr(&word) });
        t.side.line = tr(&d.about);
        if l.disabled {
            t.side.under = String::new();
            t.side.facts = vec![(tr("Price"), price)];
            t.side.acts = vec![TermAct { name: l.button.map(|b| tr(&b)).unwrap_or_default(), value: tr(&word), off: true }];
            t
        } else {
            t.with(tr("Pay for it"), price, Does::Ask(d.key))
        }
    }).collect();
    all
}

fn cars(details: &[Detail]) -> Vec<Thing> {
    super::garagepage::briefs().into_iter().enumerate().map(|(i, b)| {
        let mut t = plain(&format!("v{i}{}", b.name), AppIcon::Garage, photo(details, b.spec), b.name.clone(), tr(&b.place), if b.held { tr("Impounded") } else { String::new() });
        if b.held {
            t.row.light = Light::Bad;
        }
        (t.side.line, t.side.facts) = (tr(b.about), vec![(tr("Now"), tr(&b.place))]);
        t.with(tr(if b.held { "Look at it" } else { "Call it or sell it" }), String::new(), Does::Vehicle(i))
    }).collect()
}

fn crew() -> Vec<Thing> {
    chat::view().iter().enumerate().map(|(i, c)| {
        let last = c.lines.iter().rev().find(|l| l.who != chat::Who::Note).map(|l| tr(l.text)).unwrap_or_default();
        let value = if c.unread > 0 { tr_n("1 new", "{0} new", c.unread.into(), &[]) } else if c.near { tr("With you") } else { String::new() };
        let mut t = plain(c.name, AppIcon::Messages, c.photo.clone().filter(|p| p.exists()), c.name.into(), if last.is_empty() { tr(c.status) } else { last.clone() }, value);
        t.row.light = if c.unread > 0 { Light::Low } else if c.near { Light::Good } else { Light::Plain };
        (t.side.line, t.side.under) = (tr(c.status), String::new());
        if !last.is_empty() {
            t.side.line = format!("{}\n\u{201c}{last}\u{201d}", tr(c.status));
        }
        t.with(tr("Text them"), String::new(), Does::Text(i))
    }).collect()
}

fn alley() -> Option<Thing> {
    let n = super::alley_waits();
    let mut t = plain("alley", AppIcon::Alley, None, "Silk Alley".into(), tr("Buyers wait for your answer"), n.to_string());
    t.row.light = Light::Low;
    (n > 0).then(|| t.with(tr("Read them"), String::new(), Does::Alley))
}

fn contracts() -> Vec<Thing> {
    let v = hitlist::view();
    let mut all: Vec<Thing> = v.targets.iter().map(|h| {
        let mut t = plain(&format!("h{}", h.id), AppIcon::Hits, h.photo.clone().filter(|p| p.exists()), h.name.into(), format!("{}, {}", h.area, h.away), dollars(h.pay.into()));
        if h.taken {
            (t.row.light, t.row.line) = (Light::Bad, tr("You took this one"));
        }
        (t.side.line, t.side.big) = (tr(h.about), dollars(h.pay.into()));
        t.side.facts = vec![(tr("Client"), tr(h.client)), (tr("Where"), h.area.into()), (tr("Away"), h.away.clone()), (tr("Bodyguards"), h.guards.to_string())];
        t.with(tr("Open the file"), String::new(), Does::Hit(h.id))
    }).collect();
    all.sort_by_key(|t| t.row.light != Light::Bad);
    all.extend(alley());
    all
}

fn sky() -> Vec<Thing> {
    let Some(v) = weather::view() else { return Vec::new() };
    let mut all: Vec<Thing> = (0..weather::KINDS.len()).filter(|&i| v.there[i] && i != weather::HAARP).map(|i| {
        let k = &weather::KINDS[i];
        let locked = weather::locked(i) && !v.haarp;
        let now = v.now == Some(i) || i == weather::DYNAMIC && v.dynamic;
        let mut t = plain(k.name, k.icon, None, tr(k.name), tr(k.about), if now { tr(if i == weather::DYNAMIC { "On" } else { "Right now" }) } else if locked { tr("Locked") } else { String::new() });
        t.row.light = if now { Light::Good } else { Light::Plain };
        if locked {
            t.side.warn = tr("Locked. You need HAARP for that.");
            t.with(tr("Get HAARP"), String::new(), Does::App(WEATHER))
        } else {
            t.with(tr(if i == weather::DYNAMIC { if v.dynamic { "Turn it off" } else { "Turn it on" } } else { "Change to this" }), String::new(), Does::Sky(i))
        }
    }).collect();
    let t = plain("time", AppIcon::Wait, None, tr("Wait or use real time"), tr("Let time pass, no rest and no save"), String::new());
    all.push(t.with(tr("Open Weather & Time"), String::new(), Does::App(WEATHER)));
    all
}

/// What needs him now, the most pressing first.
fn needs(details: &[Detail]) -> Vec<Thing> {
    let mut all: Vec<(u8, Thing)> = Vec::new();
    let mut add = |how: u8, t: Thing| all.push((how, t));
    let told = |mut t: Thing, name: String, line: String, value: String, light: Light| {
        (t.row.name, t.row.line, t.row.value, t.row.light) = (name, line, value, light);
        t
    };
    if let Some(t) = law(details).into_iter().next().filter(|t| t.does.first().is_some_and(|d| matches!(d, Does::Ask(_)))) {
        let (line, price) = (t.row.line.clone(), t.row.value.clone());
        add(0, told(t, tr("The police want you"), line, price, Light::Bad));
    }
    if let Some(v) = weather::view().filter(|v| v.warned || v.storm.is_some()) {
        let mut t = plain("storm", AppIcon::WxHurricane, None, tr("Hurricane warning"), v.storm.map_or_else(|| tr("One is on its way"), tr), String::new());
        t.row.light = Light::Bad;
        add(1, t.with(tr("Open Weather & Time"), String::new(), Does::App(WEATHER)));
    }
    let v = empire::view();
    for o in &v.ops {
        let t = place(o, &v.ops, v.fill_all, details);
        let name = tr(o.name);
        let fill = if o.fill > 0 { dollars(o.fill) } else { String::new() };
        match o.stand {
            Stand::Lesson(n) => add(2, told(t, tr_args("Trouble at {0}", &[&name]), tr_args("{0} still run it, {1} to go", &[o.gang, &n.to_string()]), String::new(), Light::Bad)),
            Stand::Runs if o.cap > 0 && o.stock * 5 >= o.cap * 4 => {
                let full = o.stock >= o.cap;
                add(if full { 3 } else { 5 }, told(t, tr_args(if full { "{0} is full" } else { "{0} is nearly full" }, &[&name]), tr_args("{0} of {1} {2}", &[&o.stock.to_string(), &o.cap.to_string(), &tr(o.product)]), dollars(o.worth), Light::Good));
            }
            Stand::Runs if o.supply_cap > 0 && o.supplies == 0 => add(4, told(t, tr_args("{0} is out of supplies", &[&name]), tr("Nothing is made till you buy more"), fill, Light::Bad)),
            Stand::Runs if o.supplies * 4 < o.supply_cap => add(6, told(t, tr_args("{0} runs low", &[&name]), tr_args("{0} of {1} supplies left", &[&o.supplies.to_string(), &o.supply_cap.to_string()]), fill, Light::Low)),
            _ => {}
        }
    }
    if let Some(t) = owed() {
        add(4, t);
    }
    for t in crew().into_iter().filter(|t| t.row.light == Light::Low) {
        let name = tr_args("{0} texted you", &[&t.row.name]);
        let (line, n) = (t.row.line.clone(), t.row.value.clone());
        add(7, told(t, name, line, n, Light::Low));
    }
    if let Some(t) = alley() {
        add(7, t);
    }
    let hits = contracts();
    if let Some(t) = hits.iter().find(|t| t.row.light == Light::Bad).cloned() {
        let (name, pay) = (tr_args("Your contract: {0}", &[&t.row.name]), t.row.value.clone());
        let line = t.side.facts.get(1).map(|f| f.1.clone()).unwrap_or_default();
        add(2, told(t, name, line, pay, Light::Bad));
    } else if let Some(t) = hits.iter().find(|t| t.id.starts_with('h')).cloned() {
        let n = hitlist::view().targets.len() as u64;
        let (line, pay) = (tr_args("{0} in {1}", &[&t.row.name, &t.side.facts[1].1]), t.row.value.clone());
        add(8, told(t, tr_n("1 contract is open", "{0} contracts are open", n, &[]), line, pay, Light::Plain));
    }
    // The dearest thing his bank buys.
    let bank = bank::balance();
    let shops = group(details, "Businesses");
    let price = |key: u32| shop::price(key).map(|p| p as i64).filter(|&p| p > 0 && p <= bank);
    let op = v.ops.iter().filter(|o| o.stand == Stand::Theirs(true) && o.price > 0 && o.price <= bank).map(|o| (o.price, o.key));
    if let Some((cost, key)) = op.chain(shops.iter().filter(|d| !owned(d.key)).filter_map(|d| price(d.key).map(|p| (p, d.key)))).max() {
        let t = match v.ops.iter().find(|o| o.key == key) {
            Some(o) => Some(place(o, &v.ops, v.fill_all, details)),
            None => shops.iter().find(|d| d.key == key).map(|d| row(d, AppIcon::Business)),
        };
        if let Some(t) = t {
            let name = tr_args("You can afford {0}", &[&t.side.name]);
            add(9, told(t, name, tr("It would be yours today"), dollars(cost), Light::Plain));
        }
    }
    all.sort_by_key(|t| t.0);
    if all.is_empty() {
        let mut t = bank_thing();
        (t.row.name, t.row.line) = (tr("All quiet"), tr("Nothing needs you right now"));
        all.push((0, t));
    }
    all.into_iter().map(|t| t.1).collect()
}

fn boxes(details: &[Detail]) -> Vec<TermBox> {
    let b = bank::view();
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    let day = shop::desk::look().day;
    // (In his language, as the clock says it.)
    let today = DAYS.iter().position(|d| tr(d) == day).unwrap_or(6);
    let graph = b.week.iter().enumerate().map(|(i, &sum)| (tr(DAYS[(today + 1 + i) % 7]).chars().take(1).collect(), sum)).collect();
    let v = empire::view();
    let his: Vec<&Op> = v.ops.iter().filter(|o| !matches!(o.stand, Stand::Theirs(_))).collect();
    let (_, fill) = fill_cost(&v.ops);
    let shops = group(details, "Businesses");
    let mine = shops.iter().filter(|d| owned(d.key)).count();
    let stars = law(details).into_iter().next().filter(|t| matches!(t.does.first(), Some(Does::Ask(_)))).map(|t| t.row.line);
    let near: Vec<&str> = chat::view().iter().filter(|c| c.near).map(|c| c.name).collect();
    let none = || tr("Nobody");
    vec![
        TermBox { title: tr("Into your bank, last 7 days"), value: dollars(b.week.iter().sum()), graph, ..TermBox::default() },
        TermBox {
            title: tr("Your places"),
            value: tr_args("{0} of {1} places", &[&(his.len() + mine).to_string(), &(v.ops.len() + shops.len()).to_string()]),
            facts: vec![(tr("Stock"), dollars(his.iter().map(|o| o.worth).sum())), (tr("Fill all supplies"), if fill > 0 { dollars(fill) } else { tr("Full") }), (tr("Businesses"), mine.to_string())],
            ..TermBox::default()
        },
        TermBox {
            title: tr("You"),
            light: if stars.is_some() { Light::Bad } else { Light::Good },
            value: if stars.is_some() { tr("Wanted") } else { tr("No stars") },
            facts: vec![
                (tr("BuckMe"), shop::money_now().map_or_else(String::new, dollars)),
                (tr("With you"), if near.is_empty() { none() } else { near.join(", ") }),
                (tr("Weather"), weather::view().and_then(|v| v.now).map_or_else(|| tr("Mixed"), |k| tr(weather::KINDS[k].name))),
            ],
            ..TermBox::default()
        },
    ]
}

fn things(tab: usize) -> Vec<Thing> {
    let details = shop::details();
    match tab {
        OVERVIEW => needs(&details),
        EMPIRE => wall(&details),
        MONEY => cash(&details),
        3 => law(&details),
        CARS => cars(&details),
        5 => crew(),
        6 => contracts(),
        _ => sky(),
    }
}

/// What the parts it shows need to be told by the script side.
fn watch(tab: usize) {
    weather::watch(matches!(tab, OVERVIEW | SKY));
    bank::watch(matches!(tab, OVERVIEW | MONEY));
    shillow::watch(tab == MONEY);
    if tab == CARS {
        super::garagepage::watch();
    }
}

pub(super) fn open(a: &mut App) {
    a.term = Browser { open: true, ..Browser::default() };
    watch(OVERVIEW);
}

/// Another place on the wall, three in a row.
fn on_wall(at: usize, n: usize, act: u32) -> usize {
    if act & LEFT != 0 {
        at.saturating_sub(1)
    } else if act & RIGHT != 0 {
        (at + 1).min(n - 1)
    } else if act & UP != 0 {
        at.checked_sub(3).unwrap_or(at)
    } else if at + 3 < n {
        at + 3
    } else if at / 3 < (n - 1) / 3 {
        n - 1
    } else {
        at
    }
}

impl Browser {
    /// The cursor stays on its thing where the list has changed.
    fn settle(&mut self, all: &[Thing]) {
        match all.iter().position(|t| t.id == self.on) {
            Some(i) if !self.on.is_empty() => self.at = i,
            _ => {
                self.at = self.at.min(all.len().saturating_sub(1));
                self.act = None;
            }
        }
        self.on = all.get(self.at).map(|t| t.id.clone()).unwrap_or_default();
        let can = all.get(self.at).map_or(0, |t| t.does.len());
        self.act = self.act.filter(|_| can > 0).map(|i| i.min(can - 1));
    }

    fn input(&mut self, all: &[Thing], act: u32) -> Option<Does> {
        self.settle(all);
        if act & (PREV_PAGE | NEXT_PAGE) != 0 {
            self.tab = (self.tab + if act & PREV_PAGE != 0 { TABS.len() - 1 } else { 1 }) % TABS.len();
            (self.at, self.act) = (0, None);
            self.on.clear();
            return None;
        }
        let n = all.len();
        let can = all.get(self.at).map_or(0, |t| t.does.len());
        if let Some(i) = self.act {
            if act & (BACK | LEFT) != 0 {
                self.act = None;
            } else if act & UP != 0 {
                self.act = Some((i + can - 1) % can);
            } else if act & DOWN != 0 {
                self.act = Some((i + 1) % can);
            } else if act & CONFIRM != 0 {
                return all[self.at].does.get(i).cloned();
            }
        } else if act & BACK != 0 {
            self.open = false;
        } else if act & CONFIRM != 0 || act & RIGHT != 0 && self.tab != EMPIRE {
            self.act = (can > 0).then_some(0);
        } else if n > 0 && act & (UP | DOWN | LEFT | RIGHT) != 0 {
            self.at = if self.tab == EMPIRE {
                on_wall(self.at, n, act)
            } else if act & UP != 0 {
                (self.at + n - 1) % n
            } else if act & DOWN != 0 {
                (self.at + 1) % n
            } else {
                self.at
            };
            self.on = all[self.at].id.clone();
        }
        None
    }
}

/// Whether it has the pad: open, with no app or page of the shop over it.
pub(super) fn shows(a: &App) -> bool {
    a.term.open && a.desk && a.level == Level::Hub
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !shows(a) {
        return false;
    }
    let all = things(a.term.tab);
    let tab = a.term.tab;
    let does = a.term.input(&all, act);
    if a.term.tab != tab || !a.term.open {
        if tab == CARS {
            super::garagepage::unwatch();
        }
        watch(if a.term.open { a.term.tab } else { usize::MAX });
        a.notice = None;
    }
    if let Some(does) = does {
        tracing::info!("phone shop: Master Terminal: {}: {does:x?}", a.term.on);
        let t = all.get(a.term.at);
        let said = t.map(|t| (t.side.name.clone(), a.term.act.and_then(|i| t.side.acts.get(i)).map(|x| x.name.clone()).unwrap_or_default())).unwrap_or_default();
        run(a, does, said);
    }
    true
}

/// `said`: what it was pressed on and the button's words.
fn run(a: &mut App, does: Does, said: (String, String)) {
    match does {
        Does::Ask(key) => {
            shop::ask(key);
            let (name, what) = said;
            // (Pressed again it would be the button of what comes next.)
            a.term.act = None;
            a.notice_refused = false;
            a.notice = Some((format!("{name}: {what}..."), std::time::Instant::now()));
        }
        Does::Item(key) if is_op(key) => {
            a.net = UNDERWORLD;
            super::alleypage::open_at(a, key);
        }
        Does::Item(key) => {
            let details = shop::details();
            let own = details.iter().find(|d| d.key == key);
            // (A page that a button opens is in the group of what it belongs to.)
            let group = own.and_then(|d| d.parent).and_then(|p| details.iter().find(|d| d.key == p)).or(own).map_or("", |d| d.group.as_str());
            a.net = net_of(group);
            (a.item, a.item_at, a.level) = (key, 0, Level::Item);
            a.came_from.clear();
            a.term.item = true;
        }
        Does::App(net) => {
            a.net = net;
            match net {
                BANK => super::bankpage::open(a),
                SHILLOW => super::shillowpage::open(a),
                SETTINGS => super::tunepage::open(a),
                WEATHER => super::weatherpage::open(a),
                _ => {}
            }
        }
        Does::Alley => {
            a.net = UNDERWORLD;
            super::alleypage::open(a);
        }
        Does::Hit(id) => {
            a.net = UNDERWORLD;
            super::hitpage::open_at(a, id);
        }
        Does::Text(i) => {
            a.net = CREW;
            super::crewpage::open_at(a, i);
        }
        Does::Vehicle(i) => {
            a.net = GARAGE;
            super::garagepage::open_at(a, i);
        }
        Does::Sky(kind) => {
            super::weatherpage::change(a, kind);
            a.term.act = None;
        }
    }
}

pub(super) fn page(a: &mut App, notice: Option<String>, refused: bool) -> Page {
    let tab = a.term.tab;
    // (An app that was opened from here has let go of it.)
    watch(tab);
    let all = things(tab);
    a.term.settle(&all);
    let (at, act) = (a.term.at, a.term.act);
    let side = all.get(at).map(|t| t.side.clone());
    let body = match tab {
        OVERVIEW => TermBody::Overview { rows: all.into_iter().map(|t| t.row).collect(), boxes: boxes(&shop::details()) },
        EMPIRE => TermBody::Wall(all.into_iter().filter_map(|t| t.card).collect()),
        _ => TermBody::List {
            title: tr(["", "", "Your money", "The law", "Your vehicles", "Your people", "Work", "Weather"][tab]),
            none: tr(match tab {
                CARS => "Looking in your garages...",
                5 => "You don't know anybody yet.",
                6 => "No work right now.",
                _ => "Nothing here yet.",
            }),
            rows: all.into_iter().map(|t| t.row).collect(),
        },
    };
    let hints = if act.is_some() { vec![tr("A  Do it"), tr("LB RB  Page"), tr("B  Back")] } else { vec![tr("A  Choose"), tr("LB RB  Page"), tr("B  Close")] };
    Page { term: Some(Term { tabs: TABS.iter().map(|t| tr(t)).collect(), tab, body, at, side, act, hints, notice: notice.map(|n| (n, refused)) }), ..Page::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(id: &str, acts: usize) -> Thing {
        (0..acts).fold(plain(id, AppIcon::Bank, None, id.into(), String::new(), String::new()), |t, i| t.with(format!("{id}{i}"), String::new(), Does::Ask(i as u32 + 10 * id.len() as u32)))
    }

    #[test]
    fn a_changed_list_never_puts_another_button_under_the_cursor() {
        let all = [thing("a", 2), thing("bb", 1), thing("ccc", 0)];
        let mut b = Browser { open: true, tab: 2, ..Browser::default() };
        assert_eq!(b.input(&all, DOWN), None);
        assert_eq!((b.input(&all, CONFIRM), b.act), (None, Some(0)));
        // Another thing above it: still the same one.
        let more = [thing("new", 3), all[0].clone(), all[1].clone()];
        assert_eq!(b.input(&more, CONFIRM), Some(Does::Ask(20)));
        // Gone: nothing is pressed.
        assert_eq!((b.input(&all[..1], CONFIRM), b.at, b.act), (None, 0, Some(0)));
        let mut b = Browser { open: true, tab: 2, at: 1, on: "bb".into(), act: Some(0), ..Browser::default() };
        assert_eq!((b.input(&all[..1], DOWN), b.at, b.act), (None, 0, None));
        // B leaves the buttons, then the program.
        b.act = Some(1);
        b.input(&all, BACK);
        assert!(b.open && b.act.is_none());
        b.input(&all, BACK);
        assert!(!b.open);
        // One with no buttons.
        let mut b = Browser { open: true, tab: 2, at: 2, on: "ccc".into(), ..Browser::default() };
        assert_eq!((b.input(&all, CONFIRM), b.act), (None, None));
        b.input(&all, PREV_PAGE);
        assert_eq!((b.tab, b.at), (1, 0));
    }

    /// Every page with a player's things on it, as pictures: TERM_OUT, and the
    /// catalogue's photos in TERM_PHOTOS. (On its own: it fills the shop.)
    #[test]
    #[ignore]
    fn the_pages_with_his_things() {
        let Some(out) = std::env::var_os("TERM_OUT").map(PathBuf::from) else { return };
        let dir = std::env::var_os("TERM_PHOTOS").map(PathBuf::from).unwrap_or_default();
        let pic = |k: u32| Some(dir.join(format!("{k:08x}.png")));
        let rows = [(0xe3e0_0070u32, "Cottonmouth Meth Lab", "Empire"), (0xe3e0_0080, "Acid Lab", "Empire"), (0x504d_4801, "Waning Sands House", "Homes"), (0x504d_4807, "Y Hotel", "Homes"), (0x504d_4901, "Thorpe Adventures", "Businesses"), (0x504d_4903, "Car Wash", "Businesses"), (CLEAR, "Clear wanted level", "Bribes"), (LOOK, "Police look away", "Bribes")];
        let mut details: Vec<Detail> = rows.iter().map(|&(key, _, group)| Detail { key, group: group.into(), icon: ' ', about: "A place by the water. It pays into your bank every day.".into(), picture: pic(key), parent: None, name: None, picture2: None }).collect();
        let subs = [(0x10u32, 0xe3e0_0070u32, "Fill supplies"), (0x11, 0xe3e0_0070, WAYPOINT), (0x12, 0xe3e0_0070, "Equipment"), (0x13, 0xe3e0_0080, "Fill supplies"), (0x14, 0xe3e0_0080, WAYPOINT)];
        details.extend(subs.iter().map(|&(key, p, n)| Detail { key, group: "Empire".into(), icon: ' ', about: String::new(), picture: None, parent: Some(p), name: Some(n.into()), picture2: None }));
        shop::offer(rows.iter().map(|r| (r.0, r.1)).chain(subs.iter().map(|x| (x.0, x.2))).map(|(key, name)| shop::Entry { key, name: name.into() }).collect());
        shop::describe(details);
        let live = |tag: Option<&str>, button: Option<&str>, off: bool, price: Option<&str>, line: &str| shop::Live { tag: tag.map(Into::into), button: button.map(Into::into), disabled: off, price: price.map(Into::into), lines: vec![line.into()], ..Default::default() };
        shop::set_live(vec![
            (0xe3e0_0070, live(Some("Owned"), Some("Owned"), true, Some("Owned"), "")), (0xe3e0_0080, live(Some("Owned"), Some("Owned"), true, Some("Owned"), "")),
            (0x10, live(None, Some("Fill supplies"), false, Some("$23,000"), "")), (0x11, live(None, Some(WAYPOINT), false, Some("-"), "")), (0x12, live(None, Some("Equipment"), true, Some("Yours"), "")), (0x13, live(None, Some("Fill supplies"), false, Some("$8,000"), "")), (0x14, live(None, Some(WAYPOINT), false, Some("-"), "")),
            (0x504d_4801, live(Some("Owned"), Some("Owned"), true, Some("Owned"), "You slept here last.")), (0x504d_4901, live(Some("Owned"), Some("Owned"), true, Some("Owned"), "Next bank deposit: $4,200 so far.")),
            (CLEAR, live(None, Some("Clear wanted level"), false, Some("$20,000"), "Wanted level: 2 stars.")), (LOOK, live(Some("Wanted"), Some("Police look away"), true, Some("$15,000"), "Clear your wanted level first.")),
        ], Some(8_450));
        shop::set_prices(vec![(0x504d_4807, 3_000), (0x504d_4903, 350_000)]);
        let op = |key, name, product, stock, supplies, worth, fill, stand| Op { key, name, product, gang: "King Fishers", stand, price: 400_000, stock, cap: 100, supplies, supply_cap: 100, worth, most: 310_000, rate: 12.5, now: None, note: None, left: None, sells: "Sold in Key Lento", fill };
        empire::publish(empire::View { ops: vec![op(0xe3e0_0070, "Cottonmouth Meth Lab", "Crystal", 100, 80, 310_000, 23_000, Stand::Runs), op(0xe3e0_0080, "Acid Lab", "Tabs of acid", 12, 9, 9_400, 8_000, Stand::Runs), op(0xe3e0_0000, "La Casita", "Crack", 0, 0, 0, 0, Stand::Theirs(true))], load: None, owed: Some((0x77, 12_500)), fill_all: 0x99 });
        bank::publish(bank::View { balance: 1_204_500, busy: false, log: ["Rent", "Drug sale", "Moved to BuckMe"].iter().zip([4_200, 99_400, -5_000]).map(|(w, amount)| bank::Line { what: (*w).into(), ago: 1, amount }).collect(), week: [21_000, 24_000, 0, 31_000, 28_000, 22_000, 38_000] });
        bank::set_balance(1_204_500);
        let line = |text| chat::Line { who: chat::Who::Friend, text, sticker: chat::Sticker::None };
        chat::publish(vec![chat::Contact { name: "Mandy", photo: None, status: "Available", near: false, lines: vec![line("where are you")], replies: Vec::new(), unread: 1, typing: false }, chat::Contact { name: "Cal", photo: None, status: "Available", near: true, lines: Vec::new(), replies: Vec::new(), unread: 0, typing: false }]);
        hitlist::publish(hitlist::View { ready: true, targets: vec![hitlist::Target { id: 3, face: 0, photo: None, name: "Ray Delgado", about: "He talked to the wrong people.", client: "A lawyer", pay: 45_000, area: "Vice Beach", away: "1.2 mi".into(), level: 1, guards: 2, taken: false }], ..Default::default() });
        weather::publish(weather::View { there: [true; weather::KINDS.len()], now: Some(1), price: 2_000_000, ..Default::default() });
        let mut a = App { desk: true, ..App::default() };
        open(&mut a);
        for tab in 0..TABS.len() {
            for act in [None, Some(0)] {
                a.term = Browser { open: true, tab, act, ..Browser::default() };
                let begun = std::time::Instant::now();
                let mut p = page(&mut a, (tab == 3).then(|| "Clear wanted level: pay for it...".into()), false);
                println!("{} {act:?}: {:?}", TABS[tab], begun.elapsed());
                p.desk = Some(super::super::on_computer(&a, &p));
                let raw: Vec<u8> = larp_gpu::phonescreen::draw(&p, 1920, 1080).iter().flatten().copied().collect();
                std::fs::write(out.join(format!("page-{tab}{}.raw", if act.is_some() { "-act" } else { "" })), raw).unwrap();
            }
        }
    }

    #[test]
    fn the_wall_is_walked_in_threes() {
        assert_eq!([on_wall(0, 8, DOWN), on_wall(5, 8, DOWN), on_wall(7, 8, DOWN), on_wall(1, 8, UP), on_wall(7, 8, UP), on_wall(7, 8, RIGHT), on_wall(3, 8, LEFT)], [3, 7, 7, 1, 4, 7, 2]);
    }
}
