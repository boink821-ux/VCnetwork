//! The Empire on the computer's screen (desk.rs): one operation, its photo at
//! the left, how it stands and what he can do there at the right.
use super::super::empire::{Act, Empire, Stand};
use super::super::{AppIcon, Canvas, SANS};
use super::{Area, GREY, INK, ORANGE, RULE, WHITE, sheet, toast};

const DARK: u32 = 0x2c2f38;
const RED: u32 = 0xb3263a;
const DIM: u32 = 0xc3c8d2;
const TRACK: u32 = 0xdfe6ec;
const HEAD: f32 = 100.0;
/// An action's height, with the room under it.
const TALL: f32 = 74.0;
const TOLD: f32 = 46.0;

pub(super) fn paint(c: &mut Canvas, e: &Empire, area: Area) {
    let [x, y, w, h] = area;
    sheet(c, area, WHITE);
    head(c, e, [x, y, w, HEAD]);
    let top = y + HEAD + 24.0;
    let left = 800.0;
    c.shot(e.photo.as_ref(), [x + 26.0, top, left, y + h - 26.0 - top], 8.0, AppIcon::Underworld);
    let from = x + left + 64.0;
    let wide = x + w - 34.0 - from;
    let under = stand(c, e, from, top, wide);
    // (A notice lies over the foot: what he can do ends above it.)
    let foot = y + h - if e.notice.is_some() { 124.0 } else { 18.0 };
    acts(c, e, [from, under, wide, foot - under]);
    if let Some(line) = &e.notice {
        toast(c, line, false, x + w / 2.0, y + h - 110.0);
    }
}

fn head(c: &mut Canvas, e: &Empire, [x, y, w, h]: Area) {
    c.block(x, y, w, h, 0.0, DARK);
    let of = e.at.1.max(1);
    let side = if of > 1 { 420.0 } else { 0.0 };
    c.line(x + 28.0, y + 35.0, w - 70.0 - side, 34.0, 700, WHITE, &e.name, 0);
    c.line(x + 28.0, y + 73.0, w - 70.0 - side, 22.0, 600, DIM, &e.line, 0);
    if of > 1 {
        // Which of the places this is, and how to get to the next.
        let right = x + w - 34.0;
        let gap = if of > 20 { 2.0 } else { 6.0 };
        let one = (side - gap * (of as f32 - 1.0)) / of as f32;
        for i in 0..of {
            c.block(right - side + i as f32 * (one + gap), y + 26.0, one, 8.0, 3.0, if i == e.at.0 { WHITE } else { 0x5b606d });
        }
        let n = format!("{} / {}", e.at.0 + 1, of);
        c.line(right, y + 66.0, 110.0, 22.0, 700, WHITE, &n, 2);
        c.line(right - side, y + 66.0, side - 120.0, 20.0, 600, DIM, &e.hints[0], 0);
    }
}

/// How it stands, from `y` down; where that ends.
fn stand(c: &mut Canvas, e: &Empire, x: f32, y: f32, w: f32) -> f32 {
    let wide = |c: &Canvas, s: &str, size: f32| c.measure(&c.font(size, 700, SANS), s) as f32 / c.u;
    let mut at = match &e.stand {
        Stand::Runs { stock, cap, supplies, worth, .. } => {
            let n = stock.to_string();
            c.line(x, y + 48.0, w * 0.6, 108.0, 700, INK, &n, 0);
            c.line(x + w, y + 60.0, w * 0.4, 42.0, 700, RED, worth, 2);
            c.line(x, y + 116.0, w, 25.0, 700, GREY, &e.words[0], 0);
            c.block(x, y + 142.0, w, 14.0, 7.0, TRACK);
            if *stock > 0 {
                c.block(x, y + 142.0, (w * (*stock as f32 / (*cap).max(1) as f32).min(1.0)).max(14.0), 14.0, 7.0, RED);
            }
            // Side by side, or under each other where they are long.
            let (a, b) = (&e.words[1], &e.words[2]);
            let ink = if *supplies == 0 { RED } else { INK };
            if wide(c, a, 21.0) + wide(c, b, 21.0) + 30.0 <= w {
                c.line(x, y + 182.0, w, 21.0, 600, ink, a, 0);
                c.line(x + w, y + 182.0, w, 21.0, 600, GREY, b, 2);
                y + 206.0
            } else {
                c.line(x, y + 182.0, w, 21.0, 600, ink, a, 0);
                c.line(x, y + 212.0, w, 21.0, 600, GREY, b, 0);
                y + 236.0
            }
        }
        Stand::Lesson { left, of } => {
            let n = left.to_string();
            c.line(x, y + 48.0, 200.0, 108.0, 700, INK, &n, 0);
            let from = x + wide(c, &n, 108.0) + 24.0;
            c.line(from, y + 66.0, x + w - from, 28.0, 700, RED, &e.words[0], 0);
            heads(c, *left, *of, x, y + 118.0, w);
            c.para(x, y + 208.0, w, 22.0, GREY, &e.words[1], 3) + 8.0
        }
        Stand::ForSale(price) => {
            c.line(x, y + 34.0, w, 64.0, 700, INK, price, 0);
            c.line(x, y + 94.0, w, 25.0, 700, RED, &e.words[0], 0);
            c.para(x, y + 118.0, w, 22.0, GREY, &e.words[1], 3) + 8.0
        }
        Stand::Locked(why) => {
            let mut at = y;
            for l in c.wrap_px(why, c.px(w * 0.9), SANS, 36.0).iter().take(3) {
                c.line(x, at + 24.0, w, 36.0, 700, INK, l, 0);
                at += 46.0;
            }
            c.line(x, at + 20.0, w, 25.0, 700, RED, &e.words[0], 0);
            at + 46.0
        }
    };
    if !e.acts.is_empty() {
        c.block(x, at + 8.0, w, 1.5, 0.0, RULE);
        at += 20.0;
    }
    at
}

/// One figure for each of the gang: struck out when he has been taught.
fn heads(c: &mut Canvas, left: u32, of: u32, x: f32, y: f32, w: f32) {
    let step = (w / of.max(1) as f32).min(84.0);
    // (Smaller where they are many.)
    let k = (step / 60.0).min(1.0);
    for i in 0..of {
        let done = i < of - left.min(of);
        let (cx, ink) = (x + 24.0 * k + i as f32 * step, if done { 0xc3cad1 } else { DARK });
        c.circle(cx * c.u, (y + 14.0 * k) * c.u, 13.0 * k * c.u, ink);
        c.block(cx - 21.0 * k, y + 31.0 * k, 42.0 * k, 34.0 * k, 15.0 * k, ink);
        c.block(cx - 21.0 * k, y + 50.0 * k, 42.0 * k, 16.0 * k, 0.0, ink);
        if done {
            c.strokes(&[[cx - 23.0 * k, y + 3.0 * k, cx + 23.0 * k, y + 63.0 * k]], 5.0 * k, RED);
        }
    }
}

/// What he can do, then what is only told; the chosen one stays in view.
fn acts(c: &mut Canvas, e: &Empire, [x, y, w, h]: Area) {
    let high = |a: &Act| if a.off { TOLD } else { TALL };
    let all: f32 = e.acts.iter().map(high).sum();
    let mut off = 0.0;
    if all > h && let Some(a) = e.acts.get(e.chosen) {
        let from: f32 = e.acts[..e.chosen].iter().map(high).sum();
        let next = e.acts.get(e.chosen + 1).map_or(0.0, |_| 36.0);
        off = (from + high(a) + next - h).clamp(0.0, all - h).min(from);
    }
    let clip = (c.px(y), c.px(y + h));
    let clip = std::mem::replace(&mut c.clip, clip);
    let mut at = y - off;
    for (i, a) in e.acts.iter().enumerate() {
        let tall = high(a);
        if at + tall > y && at < y + h {
            let on = i == e.chosen && !a.off;
            let b = [x + 8.0, at + 9.0, w - 16.0, tall - 18.0];
            if on {
                c.block(b[0] - 7.0, b[1] - 7.0, b[2] + 14.0, b[3] + 14.0, 14.0, ORANGE);
                c.block(b[0] - 3.0, b[1] - 3.0, b[2] + 6.0, b[3] + 6.0, 11.0, WHITE);
            }
            if !a.off {
                c.framed(b, 8.0, 2.0, if on { RED } else { 0x9fb0bf }, if on { RED } else { WHITE });
            }
            let size = if a.off { 21.0 } else { 24.0 };
            let ink = |plain: u32| if on { WHITE } else if a.off { GREY } else { plain };
            let (mid, end) = (at + tall / 2.0, b[0] + b[2] - 22.0);
            let mut room = b[2] - 44.0;
            if !a.price.is_empty() {
                let pw = (c.measure(&c.font(size, 700, SANS), &a.price) as f32 / c.u + 4.0).min(room * 0.5);
                c.line(end, mid, pw, size, 700, ink(RED), &a.price, 2);
                room -= pw + 20.0;
            }
            c.line(b[0] + 22.0, mid, room, size, if a.off { 600 } else { 700 }, ink(INK), &a.name, 0);
        }
        at += tall;
    }
    if all > h {
        c.block(x + w + 12.0, y + h * off / all, 6.0, h * h / all, 3.0, 0xb3bfca);
    }
    c.clip = clip;
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::super::*;
    use super::*;
    use std::path::PathBuf;

    /// With DESK_OUT=<folder> each page is written there as a PNG;
    /// DESK_PICS=<folder>: home.png is the photo.
    #[test]
    fn the_empire_is_drawn_on_the_computer() {
        let photo = std::env::var_os("DESK_PICS").map(|d| PathBuf::from(d).join("home.png")).filter(|p| p.exists());
        let act = |n: &str, p: &str, off| Act { name: n.into(), price: p.into(), off };
        let page = |name: &str, line: &str, stand, words: [&str; 3], at, acts, chosen, notice: Option<&str>| Empire {
            name: name.into(), line: line.into(), photo: photo.clone(), stand, words: words.map(String::from), at: (at, 6), acts, chosen,
            hints: ["LB RB  Next place".into(), "B  Back".into()], notice: notice.map(Into::into),
        };
        let meth = |stock, cap, supplies, worth: &str| Stand::Runs { stock, cap, supplies, supply_cap: 40, worth: worth.into() };
        let many = || vec![act("Who sells", "Both", false), act("1 batch from Juan", "$600", false), act("5 batches from Juan", "$2,850", false), act("10 batches from Juan", "$5,400", false), act("Sell 270g wholesale", "$48,600", false), act("Collect $24,570", "", false), act("Show on map", "", false), act("Faster work", "Owned", true), act("Guards", "$90,000", true)];
        let pages = [
            ("empire-runs", page("Sunrise RV Park Trailer", "Carrying 5 pills", meth(11, 40, 24, "$2,750"), ["of 40 pills", "24 of 40 supplies", "Makes 8 an hour"], 0, vec![act("Fill supplies", "$2,400", false), act("Take pills to sell", "", false), act("Show on map", "", false), act("Better equipment", "Owned", true)], 0, None)),
            ("empire-many", page("La Casita", "Raymond sells, and buyers come to you too. Brian", meth(1273, 1500, 0, "$124,570"), ["of 1500 grams of crack", "Out of supplies, 12 batches and $9,936 cash to pick up", "Raymond is selling at the house"], 1, many(), 6, None)),
            ("empire-notice", page("La Casita", "Raymond sells", meth(1500, 1500, 0, "$124,570"), ["of 1500 grams of crack", "Out of supplies", "Full. Sell some."], 1, many(), 4, Some("5 batches from Juan: $2,850..."))),
            ("empire-lesson", page("Cottonmouth Meth Lab", "The Kingfishers still run it", Stand::Lesson { left: 5, of: 8 }, ["more to go", "Teach them a lesson and they work for you.", ""], 2, vec![act("Show on map", "", false)], 0, None)),
            ("empire-sale", page("Acid Lab", "For sale. Sells in Key Lento", Stand::ForSale("$100,000".into()), ["Makes sheets of acid", "Up to 20, worth $20,000 in Key Lento", ""], 3, vec![act("Buy", "$100,000", false), act("Rent from Brian", "$5,000 a day", false)], 1, Some("Or rent it from Brian, $5,000 a day"))),
            ("empire-locked", Empire { photo: None, ..page("Grow House", "Sells in Key Lento", Stand::Locked("Own a business first".into()), ["Makes weed", "", ""], 5, vec![], 0, None) }),
        ];
        for (name, empire) in pages {
            let desk = Desk { apps: vec![(AppIcon::Underworld, "Underworld".into())], open: Some(0), bank: "$1,204,500".into(), time: "10:40 AM".into(), day: "Tuesday".into(), wall: std::env::var_os("DESK_WALL").map(Into::into), ..Desk::default() };
            let px = draw(&Page { desk: Some(desk), empire: Some(empire), ..Page::default() }, 1920, 1080);
            assert_eq!(px.len(), 1920 * 1080, "{name}");
            if let Some(dir) = std::env::var_os("DESK_OUT") {
                std::fs::write(PathBuf::from(dir).join(format!("{name}.png")), super::super::super::super::png::encode(1920, 1080, &px, true)).unwrap();
            }
        }
    }
}
