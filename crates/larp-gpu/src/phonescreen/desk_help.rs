//! Help on the computer's screen (desk.rs): the topics on the left, the
//! chosen one or its open lesson on the right.
use super::super::help::Lesson;
use super::super::{AppIcon, Canvas, Help};
use super::{Area, BLUE, GREY, INK, ORANGE, PALE, RULE, WHITE, sheet};
use larp_i18n::tr;

const HEAD: f32 = 84.0;
const SIDE: f32 = 560.0;
/// One topic's height.
const ROW: f32 = 82.0;

pub(super) fn paint(c: &mut Canvas, v: &Help, area: Area) {
    let [x, y, w, h] = area;
    sheet(c, area, WHITE);
    c.app_icon(AppIcon::Help, x + 24.0, y + 15.0, 54.0);
    c.line(x + 94.0, y + 30.0, w - 130.0, 32.0, 700, BLUE, &tr("Help"), 0);
    c.line(x + 94.0, y + 61.0, w - 130.0, 19.0, 600, GREY, &tr("Pick one to see how it works"), 0);
    let top = y + HEAD;
    c.block(x, top, SIDE, h - HEAD, 9.0, PALE);
    c.block(x, top, SIDE, 30.0, 0.0, PALE);
    c.block(x + SIDE - 20.0, top, 20.0, h - HEAD, 0.0, PALE);
    c.block(x, top - 2.0, w, 2.0, 0.0, RULE);
    c.block(x + SIDE, top, 1.5, h - HEAD, 0.0, RULE);
    topics(c, v, [x + 18.0, top + 8.0, SIDE - 38.0, h - HEAD - 20.0]);
    let right = [x + SIDE + 40.0, top + 30.0, w - SIDE - 80.0, h - HEAD - 50.0];
    match &v.open {
        Some(l) => lesson(c, l, &v.hints[0], right),
        None => about(c, v, right),
    }
}

/// The list, moved so the chosen topic is in view. While a lesson is open
/// the keys turn its pages, so the ring is gone and only the tint is left.
fn topics(c: &mut Canvas, v: &Help, [x, y, w, h]: Area) {
    let all = v.topics.len() as f32 * ROW;
    let off = if all > h { ((v.chosen as f32 + 1.5) * ROW - h).clamp(0.0, all - h) } else { 0.0 };
    let room = (c.px(y), c.px(y + h));
    let clip = std::mem::replace(&mut c.clip, room);
    for (i, t) in v.topics.iter().enumerate() {
        let ty = y - off + i as f32 * ROW;
        if ty + ROW <= y || ty >= y + h {
            continue;
        }
        let on = i == v.chosen;
        let (edge, thick) = match (on, v.open.is_some()) {
            (true, false) => (ORANGE, 3.0),
            (true, true) => (BLUE, 2.0),
            _ => (RULE, 1.0),
        };
        c.framed([x, ty + 4.0, w, ROW - 8.0], 8.0, thick, edge, if on { 0xe2effc } else { WHITE });
        c.app_icon(t.icon, x + 15.0, ty + 15.0, 52.0);
        c.line(x + 84.0, ty + 28.0, w - 100.0, 23.0, 700, INK, &t.name, 0);
        c.line(x + 84.0, ty + 55.0, w - 100.0, 19.0, 400, GREY, &t.about, 0);
    }
    if all > h {
        c.block(x + w + 7.0, y + h * off / all, 6.0, h * h / all, 3.0, 0xb3bfca);
    }
    c.clip = clip;
}

/// The chosen topic before it is opened.
fn about(c: &mut Canvas, v: &Help, [x, y, w, h]: Area) {
    let Some(t) = v.topics.get(v.chosen) else { return };
    let mid = x + w / 2.0;
    let y = y + h / 2.0 - 190.0;
    c.app_icon(t.icon, mid - 80.0, y, 160.0);
    c.line(mid, y + 212.0, w, 44.0, 700, INK, &t.name, 1);
    c.line(mid, y + 262.0, w, 24.0, 400, GREY, &t.about, 1);
    c.line(mid, y + 324.0, w, 22.0, 700, BLUE, &v.hints[0], 1);
}

fn lesson(c: &mut Canvas, l: &Lesson, hint: &str, [x, y, w, h]: Area) {
    c.app_icon(l.icon, x, y, 84.0);
    c.line(x + 106.0, y + 26.0, w - 106.0, 38.0, 700, INK, &l.name, 0);
    c.line(x + 106.0, y + 65.0, w - 106.0, 22.0, 400, GREY, &l.about, 0);
    let (top, room) = (y + 112.0, h - 112.0 - 34.0);
    // (Smaller, if a longer language would reach the foot.)
    let step_high = |c: &Canvas, s: &str, size: f32| c.lines_of(s, w - 104.0, size).min(3) as f32 * size * 1.36 + size * 1.36;
    let tip_high = |c: &Canvas, size: f32| c.lines_of(&l.tip, w - 40.0, size - 2.0).min(4) as f32 * (size - 2.0) * 1.36 + 60.0;
    let all = |c: &Canvas, size: f32| l.steps.iter().map(|s| step_high(c, s, size) + 12.0).sum::<f32>() + if l.tip.is_empty() { 0.0 } else { tip_high(c, size) };
    let size = [25.0, 23.0].into_iter().find(|&s| all(c, s) <= room).unwrap_or(21.0);
    let mut y0 = top;
    for (i, step) in l.steps.iter().enumerate() {
        let tall = step_high(c, step, size);
        c.framed([x, y0, w, tall], 10.0, 1.0, RULE, PALE);
        c.circle((x + 40.0) * c.u, (y0 + tall / 2.0) * c.u, 20.0 * c.u, BLUE);
        c.line(x + 40.0, y0 + tall / 2.0, 36.0, 23.0, 700, WHITE, &(i + 1).to_string(), 1);
        c.para(x + 82.0, y0 + size * 0.68, w - 104.0, size, INK, step, 3);
        y0 += tall + 12.0;
    }
    if !l.tip.is_empty() {
        let tall = tip_high(c, size);
        c.block(x, y0, w, tall, 8.0, 0xe2effc);
        c.block(x, y0, 6.0, tall, 3.0, BLUE);
        c.line(x + 24.0, y0 + 25.0, w - 40.0, 21.0, 700, BLUE, &tr("Good to know"), 0);
        c.para(x + 24.0, y0 + 43.0, w - 40.0, size - 2.0, INK, &l.tip, 4);
    }
    // Its pages, and how to turn them.
    let (at, n) = l.page;
    if n > 1 {
        let foot = y + h - 10.0;
        for i in 0..n {
            c.circle((x + 8.0 + i as f32 * 24.0) * c.u, foot * c.u, 7.0 * c.u, if i == at { BLUE } else { 0xc3ced8 });
        }
        c.line(x + 14.0 + n as f32 * 24.0, foot, 120.0, 20.0, 600, GREY, &format!("{} / {n}", at + 1), 0);
        c.line(x + w, foot, 400.0, 20.0, 600, GREY, hint, 2);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::super::help::Topic;
    use super::super::super::{Page, draw};
    use super::super::Desk;
    use super::*;

    #[test]
    fn help_is_drawn_on_the_computer() {
        use AppIcon::*;
        let topics: Vec<Topic> = [
            (Help, "Start here", "The basics"), (Shillow, "Shillow", "Property to make money with"), (Market, "Market", "Cars, bikes, boats and planes"),
            (Garage, "Garage", "Everything you own, in one place"), (Homes, "Homes & Storage", "Places to live, and garages"), (Business, "Businesses", "Money every day"),
            (Underworld, "Underworld", "Drugs, contracts and the law firm"), (Messages, "Messages", "Friends, and jobs for Brian"), (Weather, "Weather & Time", "Change the sky, skip some hours"),
            (Bank, "Bank", "Your Bank of Hialeah account"), (Casino, "Casino", "Slots, roulette, blackjack, horses"),
        ].map(|t| Topic { icon: t.0, name: t.1.into(), about: t.2.into() }).to_vec();
        let open = Lesson {
            icon: Underworld, name: "Selling in Key Lento".into(), about: "Underworld".into(), page: (5, 11),
            steps: ["In Silk Alley, open My bag. Press Waypoint.", "Drive to the garage in Key Lento with your backpack on.", "Hold Y at the door. They take the whole bag.", "The money goes to your bank."].map(Into::into).to_vec(),
            tip: "It pays less than the street. You can get a star. RydeMe and taxis won't take you with drugs.".into(),
        };
        // (Twice as long: another language's.)
        let long = Lesson { steps: open.steps.iter().map(|s| format!("{s} {s}")).collect(), tip: open.tip.repeat(2), ..open.clone() };
        let of = |chosen, open: Option<Lesson>, a: &str| super::Help { topics: topics.clone(), chosen, open, hints: [a.into(), "B  Back".into()] };
        let all = [("help-first", of(0, None, "A  Open")), ("help-last", of(10, None, "A  Open")), ("help-open", of(6, Some(open), "LB RB  Next page")), ("help-long", of(6, Some(long), "LB RB  Next page"))];
        for (name, help) in all {
            let on = help.open.is_none();
            let desk = Desk { apps: vec![(Help, "Help".into())], open: Some(0), bank: "$1,204,500".into(), time: "10:40 AM".into(), day: "Tuesday".into(), wall: std::env::var_os("DESK_WALL").map(Into::into), ..Desk::default() };
            let px = draw(&Page { desk: Some(desk), help: Some(help), ..Page::default() }, 1920, 1080);
            // The ring is there while the topics are what the keys move in.
            let ring = (160..900).any(|y| px[y * 1920 + 600] == [0xff, 0x7a, 0, 255]);
            assert_eq!(ring, on, "{name}");
            if let Some(dir) = std::env::var_os("DESK_OUT") {
                std::fs::write(std::path::PathBuf::from(dir).join(format!("{name}.png")), super::super::super::super::png::encode(1920, 1080, &px, true)).unwrap();
            }
        }
    }
}
