//! Silk Alley: what he has to sell, who wants some, and the deal under way.
//! It looks like the old markets of the dark web (the owner, 2026-12-29):
//! white and green, a picture of each thing. Logical phone units (320 wide),
//! as network.rs.
use super::{Canvas, SANS};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// By the places the game's side gives them (shopalley.rs DRUGS); his own acid
/// (10) is the acid's.
const PICTURES: [&[u8]; 10] = [
    include_bytes!("drugs/weed.png"), include_bytes!("drugs/dank.png"), include_bytes!("drugs/shrooms.png"), include_bytes!("drugs/pills.png"), include_bytes!("drugs/acid.png"),
    include_bytes!("drugs/molly.png"), include_bytes!("drugs/crystal.png"), include_bytes!("drugs/cocaine.png"), include_bytes!("drugs/crack.png"), include_bytes!("drugs/meth.png"),
];

/// One of the kinds, or a photo of a place.
#[derive(Clone, Debug, PartialEq)]
pub enum Pic {
    Drug(usize),
    File(PathBuf),
}

/// A line of the page: a title over some, or a card.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub title: bool,
    /// The large card of a lab.
    pub lab: bool,
    pub name: String,
    pub under: String,
    pub third: String,
    /// How full something is (percent), in gold, and said under it.
    pub bar: Option<u8>,
    pub gold: bool,
    pub foot: String,
    /// It has run out.
    pub red: bool,
    pub right: String,
    pub right_under: String,
    pub pic: Option<Pic>,
    pub switch: Option<bool>,
    /// What A does here; pale where it can't or only takes back.
    pub button: Option<String>,
    pub dim: bool,
    /// What left and right change, and whether there is more than one.
    pub pick: Option<String>,
    pub arrows: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order {
    /// What was written, his own (true) at the right.
    pub said: Vec<(bool, String)>,
    pub want: String,
    pub pay: String,
    pub place: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alley {
    pub title: String,
    /// His deals; "In your bag" and what that is worth.
    pub sub: String,
    pub worth: [String; 2],
    /// Said where the list has nothing.
    pub empty: [String; 2],
    pub notice: Option<String>,
    pub tabs: [String; 3],
    pub tab: usize,
    /// The one thing looked at, instead of the head and the tabs.
    pub head: Option<Line>,
    pub lines: Vec<Line>,
    /// Among `lines`.
    pub chosen: usize,
    /// (Only where there is room for them: the computer.)
    pub reviews: Vec<String>,
    pub order: Option<Order>,
    pub acts: Vec<String>,
    pub hints: [String; 3],
}

const PAPER: u32 = 0xf3f4f2;
const CARD: u32 = 0xffffff;
const RIM: u32 = 0xd0d4ce;
const GREEN: u32 = 0x3a8a4b;
const DEEP: u32 = 0x2a7239;
const INK: u32 = 0x1e2320;
const SOFT: u32 = 0x646b66;
const PALE: u32 = 0xe1e5df;
const GOLD: u32 = 0x9a6700;
const AMBER: u32 = 0xc98a1b;
const RED: u32 = 0xa8401a;

/// The picture of a kind, cut to fit, kept for the next drawing.
fn photo(at: usize, w: u32, h: u32) -> Option<Arc<super::super::png::Image>> {
    type Kept = Vec<((usize, u32, u32), Arc<super::super::png::Image>)>;
    static MADE: Mutex<Kept> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = made.iter().find(|m| m.0 == (at, w, h)) {
        return Some(m.1.clone());
    }
    let img = super::super::png::decode(PICTURES.get(if at == 10 { 4 } else { at })?).ok()?;
    let new = Arc::new(super::cover(&img, w, h));
    // (Four sizes of them.)
    if made.len() >= 4 * PICTURES.len() {
        made.remove(0);
    }
    made.push(((at, w, h), new.clone()));
    Some(new)
}

pub(super) fn picture(c: &mut Canvas, pic: &Pic, x: f32, y: f32, w: f32, h: f32) {
    let (x0, y0, x1, y1) = (c.px(x), c.px(y), c.px(x + w), c.px(y + h));
    let done = match pic {
        Pic::File(p) => c.picture(p, x0, y0, x1, y1, 0.),
        Pic::Drug(at) => photo(*at, (x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32).map(|img| c.paint_photo(&img, x0, y0, x1, y1, 0.)).is_some(),
    };
    if !done {
        c.block(x, y, w, h, 0., PALE);
    }
}

/// A white box; the chosen one in green.
fn card(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, on: bool) {
    let e = if on { 2.5 } else { 1. };
    c.block(x - e, y - e, w + 2. * e, h + 2. * e, 3. + e, if on { GREEN } else { RIM });
    c.block(x, y, w, h, 3., CARD);
}

/// How high a line is, with the gap under it.
fn tall(l: &Line) -> f32 {
    7. + match l {
        _ if l.title => 21.,
        _ if l.lab => 122.,
        _ if l.pick.is_some() && !l.under.is_empty() => 88.,
        _ if l.pick.is_some() => 80.,
        _ if l.bar.is_some() => 46.,
        _ if l.pic.is_some() => 59.,
        _ => 51.,
    }
}

/// The first line shown, so that the chosen one and the next are to be seen.
fn first(lines: &[Line], chosen: usize, room: f32) -> usize {
    let last = (chosen.saturating_add(1)).min(lines.len().saturating_sub(1));
    let mut from = 0;
    while from < chosen && lines[from..=last].iter().map(tall).sum::<f32>() > room {
        from += 1;
    }
    from
}

/// The lines in a box, everything `k` times the phone's size (the computer's).
pub(super) fn lines(c: &mut Canvas, a: &Alley, [x, y, w, h]: [f32; 4], k: f32) {
    let from = if a.chosen < a.lines.len() { first(&a.lines, a.chosen, h / k) } else { 0 };
    let all: f32 = a.lines.iter().map(tall).sum();
    let gone: f32 = a.lines[..from].iter().map(tall).sum();
    if all - 7. > h / k {
        c.block(x + w + 5. * k, y + h * gone / all, 3. * k, h * (h / k / all), 1.5 * k, GREEN);
    }
    let mut at = y;
    for (i, l) in a.lines.iter().enumerate().skip(from) {
        let t = (tall(l) - 7.) * k;
        if at + t > y + h + 0.5 {
            break;
        }
        line(c, l, [x, at, w, t], k, i == a.chosen);
        at += t + 7. * k;
    }
}

fn line(c: &mut Canvas, l: &Line, [x, y, w, h]: [f32; 4], k: f32, on: bool) {
    if l.title {
        c.print(x + 3. * k, y + 3. * k, w * 0.6, 14.5 * k, 700, INK, &l.name, 0);
        c.print(x + w - 3. * k, y + 4. * k, w * 0.5, 12. * k, 600, SOFT, &l.right, 2);
        return;
    }
    card(c, x, y, w, h, on);
    let mut left = x + 12. * k;
    if let Some(p) = &l.pic {
        let pw = if l.lab { 92. } else { 66. } * k;
        picture(c, p, x, y, pw, h);
        left = x + pw + 12. * k;
    }
    let right = x + w - 12. * k;
    let bar = |c: &mut Canvas, y: f32, pct: u8| {
        c.block(left, y, right - left, 6. * k, 3. * k, PALE);
        if pct > 0 {
            c.block(left, y, ((right - left) * f32::from(pct) / 100.).max(6. * k), 6. * k, 3. * k, if l.gold { AMBER } else { GREEN });
        }
    };
    if l.lab {
        let tw = right - left;
        c.print(left, y + 11. * k, tw, 16. * k, 700, DEEP, &l.name, 0);
        c.print(left, y + 34. * k, tw, 13.5 * k, 700, INK, &l.under, 0);
        c.print(left, y + 55. * k, tw, 12.5 * k, 600, SOFT, &l.third, 0);
        if let Some(p) = l.bar {
            bar(c, y + 77. * k, p);
            c.print(left, y + 89. * k, tw, 12.5 * k, 600, if l.red { RED } else { SOFT }, &l.foot, 0);
        }
        return;
    }
    // The bottom row: how much, and what A does with it.
    let foot = y + h - 36. * k;
    let button = |c: &mut Canvas, t: &str, mid: f32| {
        let f = c.font(12.5 * k, 700, SANS);
        let bw = c.measure(&f, t) as f32 / c.u + 18. * k;
        c.block(right - bw, mid - 12.5 * k, bw, 25. * k, 3. * k, if l.dim { PALE } else { GREEN });
        c.print(right - bw / 2., mid - 7.5 * k, bw, 12.5 * k, 700, if l.dim { SOFT } else { CARD }, t, 1);
        bw
    };
    if let Some(p) = &l.pick {
        let f = c.font(13.5 * k, 700, SANS);
        let pw = c.measure(&f, p) as f32 / c.u;
        let (px, mid) = (if l.arrows { left + 16. * k } else { left }, foot + 14. * k);
        c.print(px, foot + 6. * k, pw + 8. * k, 13.5 * k, 700, INK, p, 0);
        if l.arrows {
            for (ax, way) in [(left + 1. * k, -1.), (px + pw + 6. * k, 1.)] {
                arrow(c, ax, mid, 9. * k, way);
            }
        }
        if let Some(b) = &l.button {
            button(c, b, mid);
        }
    }
    if let Some(p) = l.bar {
        bar(c, y + 32. * k, p);
        c.print(left, y + 10. * k, (right - left) * 0.68, 14. * k, 700, if l.red { RED } else { INK }, &l.name, 0);
        c.print(right, y + 11. * k, (right - left) * 0.34, 12. * k, 600, SOFT, &l.right, 2);
        return;
    }
    let (top, mid) = if l.pick.is_some() { (y + 10. * k, y + 26. * k) } else { (y + h / 2. - 16.5 * k, y + h / 2.) };
    let mut edge = right;
    if l.pick.is_none() {
        if let Some(b) = &l.button {
            edge -= button(c, b, mid) + 10. * k;
        }
        if let Some(s) = l.switch {
            c.block(right - 36. * k, mid - 10. * k, 36. * k, 20. * k, 10. * k, if s { GREEN } else { 0xc3c9c3 });
            c.block(if s { right - 18. * k } else { right - 34. * k }, mid - 8. * k, 16. * k, 16. * k, 8. * k, CARD);
            edge -= 46. * k;
        }
    }
    let f = c.font(14. * k, 700, SANS);
    let rw = c.measure(&f, &l.right) as f32 / c.u;
    if l.right_under.is_empty() {
        c.print(edge, mid - 8. * k, (right - left) * 0.5, 14. * k, 700, DEEP, &l.right, 2);
    } else {
        c.print(edge, top, (right - left) * 0.5, 14. * k, 700, DEEP, &l.right, 2);
        c.print(edge, top + 19. * k, (right - left) * 0.4, 12. * k, 600, SOFT, &l.right_under, 2);
    }
    let room = edge - left - if rw > 0. { rw + 8. * k } else { 0. };
    let mid = l.under.is_empty();
    c.print(left, if mid { top + 9. * k } else { top }, room, 14. * k, 700, INK, &l.name, 0);
    c.print(left, top + 19. * k, room, 12. * k, 600, SOFT, &l.under, 0);
}

/// A green arrow head, `s` high, its flat side at `x` or its point.
fn arrow(c: &mut Canvas, x: f32, mid: f32, s: f32, way: f32) {
    const STEPS: usize = 8;
    for i in 0..STEPS {
        let part = (i as f32 + 0.5) / STEPS as f32;
        let tall = s * 1.15 * if way < 0. { part } else { 1. - part };
        c.block(x + s * i as f32 / STEPS as f32, mid - tall / 2., s / STEPS as f32 + 0.3, tall, 0., GREEN);
    }
}

pub(super) fn paint(c: &mut Canvas, a: &Alley) {
    c.block(0., 0., 320., 640., 0., PAPER);
    let top = if let Some(h) = &a.head {
        c.block(0., 0., 320., 95., 0., CARD);
        c.block(0., 95., 320., 3., 0., GREEN);
        if let Some(p) = &h.pic {
            picture(c, p, 16., 20., 88., 66.);
        }
        let (x, y, w) = (c.px(116.), c.px(20.), c.px(190.));
        c.text(x, y, 23., 700, "Georgia", DEEP, &h.name, w, 0);
        c.print(116., 50., 190., 14., 700, INK, &h.under, 0);
        c.print(116., 69., 190., 12., 600, SOFT, &h.third, 0);
        110.
    } else {
        c.block(0., 0., 320., 68., 0., CARD);
        c.block(16., 21., 38., 38., 19., GREEN);
        c.print(35., 26., 34., 21., 700, CARD, "S", 1);
        let (x, y, w) = (c.px(63.), c.px(20.), c.px(140.));
        c.text(x, y, 23., 700, "Georgia", DEEP, &a.title, w, 0);
        c.print(64., 47., 130., 11.5, 600, SOFT, &a.sub, 0);
        c.print(304., 24., 120., 12.5, 600, SOFT, &a.worth[0], 2);
        c.print(304., 40., 120., 15.5, 700, GOLD, &a.worth[1], 2);
        c.block(0., 68., 320., 34., 0., GREEN);
        let w = 320. / a.tabs.len() as f32;
        for (i, t) in a.tabs.iter().enumerate() {
            let x = i as f32 * w;
            if i == a.tab {
                c.block(x, 71., w, 31., 0., PAPER);
            }
            c.print(x + w / 2., 78., w - 6., 13.5, 700, if i == a.tab { DEEP } else { CARD }, t, 1);
        }
        112.
    };
    if let Some(o) = &a.order {
        order(c, a, o);
    } else if a.lines.is_empty() {
        c.print(160., 250., 280., 17., 700, INK, &a.empty[0], 1);
        c.print(160., 278., 290., 14., 600, SOFT, &a.empty[1], 1);
    } else {
        lines(c, a, [13., top, 294., 600. - top], 1.);
    }
    c.print(18., 610., 130., 13., 600, SOFT, &a.hints[0], 0);
    c.print(160., 610., 110., 13., 600, SOFT, &a.hints[1], 1);
    c.print(302., 610., 90., 13., 600, SOFT, &a.hints[2], 2);
    if let Some(line) = &a.notice {
        c.toast(line);
    }
}

fn order(c: &mut Canvas, a: &Alley, o: &Order) {
    let mut y = 114.;
    for (mine, t) in &o.said {
        let lines = c.wrap_px(t, c.px(196.), SANS, 16.);
        let tall = lines.len() as f32 * 20. + 14.;
        let w = 224.;
        let x = if *mine { 306. - w } else { 14. };
        c.block(x - 1., y - 1., w + 2., tall + 2., 9., if *mine { GREEN } else { RIM });
        c.block(x, y, w, tall, 8., if *mine { GREEN } else { CARD });
        for (k, l) in lines.iter().enumerate() {
            c.print(x + 13., y + 6. + k as f32 * 20., 204., 16., 600, if *mine { CARD } else { INK }, l, 0);
        }
        y += tall + 8.;
    }
    let y = 376.;
    card(c, 14., y, 292., 98., false);
    for (i, (n, v)) in [(larp_i18n::tr("Wants"), &o.want), (larp_i18n::tr("Pays"), &o.pay), (larp_i18n::tr("Where"), &o.place)].iter().enumerate() {
        let y = y + 9. + i as f32 * 28.;
        c.print(26., y, 70., 15., 600, SOFT, n, 0);
        c.print(294., y, 196., 16., 700, if i == 1 { DEEP } else { INK }, v, 2);
    }
    for (i, t) in a.acts.iter().enumerate() {
        let y = 488. + i as f32 * 56.;
        let on = i == a.chosen;
        if on {
            c.block(14., y, 292., 46., 4., GREEN);
        } else {
            card(c, 14., y, 292., 46., false);
        }
        c.print(160., y + 12., 270., 17., 700, if on { CARD } else { INK }, t, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_picture_and_the_chosen_one_is_shown() {
        for i in 0..=PICTURES.len() {
            assert_eq!(photo(i, 131, 84).unwrap().pixels.len(), 131 * 84);
        }
        assert!(photo(PICTURES.len() + 1, 9, 9).is_none());
        let all: Vec<Line> = (0..14).map(|i| Line { title: i % 4 == 0, lab: i == 3, pick: (i % 5 == 1).then(String::new), ..Line::default() }).collect();
        for room in [300., 488.] {
            for at in 0..all.len() {
                let from = first(&all, at, room);
                assert!(from <= at && all[from..=at].iter().map(tall).sum::<f32>() <= room, "{room} {at}");
            }
        }
    }
}
