//! The Settings app: what can be changed about the mod, by kind; every
//! setting with what it does, what more or less of it means, its own number
//! and its range. Logical phone units (320 wide), as network.rs.
use super::{AppIcon, Canvas, SANS};
use larp_i18n::tr;

#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    pub icon: AppIcon,
    pub name: String,
    pub about: String,
    /// How many of its settings are not the mod's own.
    pub changed: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tune {
    pub name: String,
    /// The value in words; a switch has none.
    pub value: String,
    pub on: Option<bool>,
    /// Where the value and the mod's own number are in the range, 0 to 1.
    pub part: f32,
    pub own: f32,
    pub changed: bool,
    pub about: String,
    /// What more or less of it does.
    pub tip: String,
    /// The mod's own number, and the range (empty for a switch).
    pub facts: [String; 2],
    /// When a change counts, and whether the game has to start again for it.
    pub when: String,
    pub later: bool,
    /// Not a setting: a press does it.
    pub press: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tunes {
    pub kinds: Vec<Kind>,
    pub kind: usize,
    /// The chosen kind's settings; `inside`: the cursor is in them.
    pub rows: Vec<Tune>,
    pub at: usize,
    pub inside: bool,
    pub hints: [String; 3],
    pub notice: Option<String>,
}

const NIGHT: u32 = 0x0c0f14;
const PANEL: u32 = 0x181e26;
const DARK: u32 = 0x12171d;
const LINE: u32 = 0x2a333d;
const WHITE: u32 = 0xf2f5f7;
const SOFT: u32 = 0xa7b1ba;
const PINK: u32 = 0xff6f8f;
const BLUE: u32 = 0x4db3ff;
const AMBER: u32 = 0xffb454;
const GREEN: u32 = 0x35c46f;
const KIND: f32 = 62.;
const KINDS: usize = 8;
const ROW: f32 = 41.;
const ROWS: usize = 6;
const FOOT: f32 = 338.;

fn picture(c: &mut Canvas, icon: AppIcon, x: f32, y: f32, side: f32) {
    if let Some(p) = super::network::picture(icon) {
        c.icon(p, x, y, side);
    }
}

/// The first of `n` rows shown, `shown` at a time, with `at` in view.
pub(super) fn first(at: usize, n: usize, shown: usize) -> usize {
    (at + 2).saturating_sub(shown).min(n.saturating_sub(shown))
}

pub(super) fn paint(c: &mut Canvas, t: &Tunes) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    if t.inside { inside(c, t) } else { kinds(c, t) }
    c.print(16., 610., 100., 12.5, 600, SOFT, &t.hints[0], 0);
    c.print(160., 610., 100., 12.5, 600, SOFT, &t.hints[1], 1);
    c.print(304., 610., 100., 12.5, 600, SOFT, &t.hints[2], 2);
    if let Some(n) = &t.notice {
        c.toast(n);
    }
}

fn bar(c: &mut Canvas, y: f32, all: f32, first: usize, shown: usize, n: usize) {
    if n > shown {
        c.block(311., y, 3., all, 1.5, PANEL);
        c.block(311., y + all * first as f32 / n as f32, 3., all * shown as f32 / n as f32, 1.5, SOFT);
    }
}

fn kinds(c: &mut Canvas, t: &Tunes) {
    picture(c, AppIcon::Settings, 16., 27., 40.);
    c.print(66., 27., 230., 21., 700, WHITE, &tr("Settings"), 0);
    c.print(66., 52., 236., 12.5, 600, SOFT, &tr("Make VC Network play your way"), 0);
    let from = first(t.kind, t.kinds.len(), KINDS);
    for (i, k) in t.kinds.iter().enumerate().skip(from).take(KINDS) {
        let y = 84. + (i - from) as f32 * KIND;
        if i == t.kind {
            c.block(12., y, 292., KIND - 6., 14., PINK);
            c.block(14.5, y + 2.5, 287., KIND - 11., 11.5, PANEL);
        } else {
            c.block(12., y, 292., KIND - 6., 14., DARK);
        }
        picture(c, k.icon, 22., y + 9., 38.);
        let room = if k.changed > 0 { 186. } else { 222. };
        c.print(71., y + 9., room, 15.5, 700, WHITE, &k.name, 0);
        c.print(71., y + 31., 222., 12.5, 600, SOFT, &k.about, 0);
        if k.changed > 0 {
            c.block(268., y + 9., 24., 18., 9., PINK);
            c.print(280., y + 11., 24., 12., 700, NIGHT, &k.changed.to_string(), 1);
        }
    }
    bar(c, 84., KINDS as f32 * KIND - 6., from, KINDS, t.kinds.len());
}

fn switch(c: &mut Canvas, right: f32, mid: f32, on: bool) {
    c.block(right - 36., mid - 10., 36., 20., 10., if on { GREEN } else { 0x3a4450 });
    c.block(if on { right - 18. } else { right - 34. }, mid - 8., 16., 16., 8., WHITE);
}

fn inside(c: &mut Canvas, t: &Tunes) {
    let Some(k) = t.kinds.get(t.kind) else { return };
    picture(c, k.icon, 16., 24., 36.);
    c.print(61., 25., 190., 19., 700, WHITE, &k.name, 0);
    c.print(61., 47., 236., 12., 600, SOFT, &k.about, 0);
    c.print(304., 28., 60., 12.5, 600, SOFT, &format!("{} / {}", t.at + 1, t.rows.len()), 2);
    let from = first(t.at, t.rows.len(), ROWS);
    for (i, r) in t.rows.iter().enumerate().skip(from).take(ROWS) {
        let (y, on) = (76. + (i - from) as f32 * ROW, i == t.at);
        if on {
            c.block(12., y, 292., ROW - 4., 11., PINK);
            c.block(14., y + 2., 288., ROW - 8., 9., PANEL);
        } else {
            c.block(12., y, 292., ROW - 4., 11., DARK);
        }
        let mid = y + (ROW - 4.) / 2.;
        if r.changed {
            c.block(20., mid - 3., 6., 6., 3., PINK);
        }
        if r.press {
            c.print(31., mid - 9., 262., 14.5, 700, PINK, &r.name, 0);
            continue;
        }
        c.print(31., mid - 9., 167., 14.5, 600, WHITE, &r.name, 0);
        match r.on {
            Some(v) => switch(c, 294., mid, v),
            None => {
                let edge = if on { 11. } else { 0. };
                c.print(294. - edge, mid - 9., 84., 14.5, 700, if r.changed { PINK } else { WHITE }, &r.value, 2);
                if on {
                    c.strokes(&[[290., mid - 4., 294., mid], [294., mid, 290., mid + 4.]], 1.8, SOFT);
                }
            }
        }
    }
    bar(c, 76., ROWS as f32 * ROW - 4., from, ROWS, t.rows.len());
    let Some(r) = t.rows.get(t.at) else { return };
    c.block(12., FOOT - 10., 296., 262., 14., PANEL);
    c.print(24., FOOT, 180., 16., 700, WHITE, &r.name, 0);
    let mut y = FOOT + 26.;
    if r.on.is_none() && !r.press {
        c.print(296., FOOT, 90., 16., 700, PINK, &r.value, 2);
        // The range, the mod's own number as a notch in it.
        c.block(24., y + 5., 272., 5., 2.5, LINE);
        c.block(24., y + 5., (272. * r.part).max(5.), 5., 2.5, PINK);
        c.block(24. + 270. * r.own, y + 1., 2., 13., 1., SOFT);
        c.block(24. + 260. * r.part, y + 1.5, 12., 12., 6., WHITE);
        y += 24.;
    } else if let Some(v) = r.on {
        c.print(296., FOOT, 60., 16., 700, if v { GREEN } else { SOFT }, &tr(if v { "On" } else { "Off" }), 2);
    }
    // (Smaller, if a longer language would not fit.)
    let foot = FOOT + 252. - 49.;
    let high = |c: &Canvas, size: f32| (c.wrap_px(&r.about, c.px(270.), SANS, size).len() + c.wrap_px(&r.tip, c.px(262.), SANS, size).len()) as f32 * size * 1.32 + 12.;
    let size = [14., 13., 12.].into_iter().find(|&s| y + high(c, s) <= foot).unwrap_or(11.);
    let step = size * 1.32;
    for line in c.wrap_px(&r.about, c.px(270.), SANS, size) {
        c.print(24., y, 274., size, 600, WHITE, &line, 0);
        y += step;
    }
    if !r.tip.is_empty() {
        y += 7.;
        let lines = c.wrap_px(&r.tip, c.px(262.), SANS, size);
        c.block(24., y + 1., 3., lines.len() as f32 * step, 1.5, BLUE);
        for line in lines {
            c.print(33., y, 266., size, 600, SOFT, &line, 0);
            y += step;
        }
    }
    if !r.when.is_empty() {
        c.block(24., foot + 3., 272., 1., 0., LINE);
        c.print(24., foot + 10., 134., 12., 600, SOFT, &r.facts[0], 0);
        c.print(296., foot + 10., 140., 12., 600, SOFT, &r.facts[1], 2);
        c.block(24., foot + 33., 6., 6., 3., if r.later { AMBER } else { GREEN });
        c.print(35., foot + 28., 262., 12., 600, if r.later { AMBER } else { SOFT }, &r.when, 0);
    }
}

#[cfg(test)]
pub(super) fn example(inside: bool, at: usize) -> Tunes {
    let kind = |icon, name: &str, about: &str, changed| Kind { icon, name: name.into(), about: about.into(), changed };
    let row = |name: &str, value: &str, part: f32, own: f32, about: &str, tip: &str, range: [&str; 2]| Tune {
        name: name.into(), value: value.into(), part, own, changed: (part - own).abs() > 0.001, about: about.into(), tip: tip.into(),
        facts: range.map(Into::into), when: "Counts right away".into(), ..Tune::default()
    };
    Tunes {
        kinds: vec![
            kind(AppIcon::Police, "Police", "Stars, chases and getting caught", 2), kind(AppIcon::Garage, "Driving", "How cars steer", 0),
            kind(AppIcon::Homes, "Homes", "Sleeping, eating and rent", 0), kind(AppIcon::Underworld, "Drug empire", "Sales, raids and trouble", 1),
            kind(AppIcon::Messages, "Brian's jobs", "Pay, cops and rivals at sea", 0), kind(AppIcon::Lawyer, "Law firm", "What a clean slate costs", 0),
            kind(AppIcon::Weather, "Hurricanes", "How high the water gets", 0), kind(AppIcon::Drinks, "Drinking", "Falling over and sobering up", 0),
            kind(AppIcon::Business, "Businesses & money", "Income and prices", 0),
        ],
        rows: vec![
            Tune { on: Some(true), about: "One star when a cop sees you speed, run a red light or drive on the wrong side of the road.".into(), tip: "Off: cops don't care how you drive.".into(), facts: ["Default: On".into(), String::new()], ..row("Traffic stars", "", 0., 0., "", "", ["", ""]) },
            row("Speeding starts at", "20 mph over", 0.33, 0.33, "How far over the speed limit you can go before a cop minds.", "Lower is stricter. At 0 any speed over the limit counts.", ["Default: 20 mph over", "0 to 60"]),
            row("Time to lose stars", "250%", 0.375, 0.25, "How long you have to stay hidden before your stars go away. 100% is the game's own time, 200% is twice as long. Each star after the first adds a bit more.", "Higher makes it harder to get away.", ["Default: 200%", "100% to 500%"]),
            row("Stars for long chases", "60 seconds", 0.1, 0.1, "Run in their sight this long at one star and you get the second.", "", ["Default: 60 seconds", "Off to 600"]),
            row("Police car power", "+40%", 0.4, 0.4, "x", "", ["", ""]), row("LHP patrols", "Every 1 min", 0.02, 0.02, "x", "", ["", ""]),
            row("Fine when caught", "100%", 0.2, 0.2, "x", "", ["", ""]),
            Tune { name: "Reset this page".into(), press: true, about: "Puts every setting on this page back to the mod's own number.".into(), ..Tune::default() },
        ],
        kind: 0, at, inside,
        hints: if inside { ["< >  Change".into(), "A  Default".into(), "B  Back".into()] } else { ["A  Open".into(), String::new(), "B  Back".into()] },
        notice: None,
    }
}

#[test]
fn the_chosen_row_is_in_view() {
    for n in 1..20 {
        for at in 0..n {
            let f = first(at, n, 6);
            assert!(f <= at && at < f + 6 && (n < 6 || f + 6 <= n), "{at} of {n}: {f}");
        }
    }
}

/// `TUNES_OUT=<folder>`: the pages.
#[cfg(target_os = "linux")]
#[test]
fn the_pages_are_drawn() {
    for (i, t) in [example(false, 0), example(true, 0), example(true, 2), example(true, 7)].into_iter().enumerate() {
        let (w, h) = (512u32, 1024u32);
        let px = super::draw(&super::Page { tunes: Some(t), ..Default::default() }, w, h);
        assert!(px.iter().filter(|p| p[..3] == [0xff, 0x6f, 0x8f]).count() > 500);
        if let Some(dir) = std::env::var_os("TUNES_OUT") {
            std::fs::write(std::path::PathBuf::from(dir).join(format!("tunes{i}.png")), super::super::png::encode(w, h, &px, true)).unwrap();
        }
    }
}
