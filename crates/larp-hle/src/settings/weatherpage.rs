//! The Weather & Time app: the kinds of weather in the network's own grid,
//! and Wait (waitpage.rs) after them.

use super::{App, AppIcon, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, Network, PREV_PAGE, Page, RIGHT, UP, money, on_grid, shop, tr, tr_args};
use shop::weather::{self, DYNAMIC, HAARP, KINDS, View, locked};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    at: usize,
    /// HAARP pressed once: the next press buys it.
    sure: bool,
}

pub(super) fn open(a: &mut App) {
    a.weather = Browser { open: true, ..Browser::default() };
    weather::watch(true);
}

/// The tile after the kinds: the Wait page.
const WAIT: usize = KINDS.len();

/// The kinds shown, as places in KINDS, and Wait.
fn shown(view: Option<View>) -> Vec<usize> {
    view.map_or_else(Vec::new, |v| (0..KINDS.len()).filter(|&i| v.there[i]).collect()).into_iter().chain([WAIT]).collect()
}

impl Browser {
    fn input(&mut self, shown: &[usize], act: u32) -> Option<usize> {
        if act & BACK != 0 {
            self.open = false;
        } else if shown.is_empty() {
            return None;
        } else if act & (UP | DOWN | LEFT | RIGHT | PREV_PAGE | NEXT_PAGE) != 0 {
            self.at = on_grid(self.at.min(shown.len() - 1), shown.len(), act);
            self.sure = false;
        } else if act & CONFIRM != 0 {
            return shown.get(self.at).copied();
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.weather.open {
        return false;
    }
    let v = weather::view().unwrap_or_default();
    let say = |a: &mut App, line: String, refused: bool| {
        a.notice_refused = refused;
        a.notice = Some((line, std::time::Instant::now()));
    };
    if let Some(kind) = a.weather.input(&shown(weather::view()), act) {
        if kind == WAIT {
            super::waitpage::open(a);
            return true;
        }
        if locked(kind) && !v.haarp {
            say(a, tr("Locked. You need HAARP for that."), true);
            return true;
        }
        if kind == HAARP {
            if v.haarp {
                say(a, tr("It is yours. Pick any weather."), false);
            } else if v.short > 0 {
                say(a, tr_args("Deposit {0} more in the bank first.", &[&money(v.short as u64)]), true);
            } else if !std::mem::replace(&mut a.weather.sure, true) {
                say(a, tr("Are you sure? Press it once more."), false);
            } else {
                a.weather.sure = false;
                weather::ask(kind);
                say(a, tr("HAARP is yours. You control the weather."), false);
            }
            return true;
        }
        weather::ask(kind);
        a.notice_refused = false;
        let on = weather::view().is_some_and(|v| v.dynamic);
        let line = if kind == DYNAMIC { tr(if on { "Dynamic weather is off." } else { "Dynamic weather is on." }) } else if kind == 0 { tr("The game picks the weather again.") } else { tr_args("{0} is on its way.", &[&tr(KINDS[kind].name)]) };
        a.notice = Some((line, std::time::Instant::now()));
    }
    if !a.weather.open {
        weather::watch(false);
    }
    true
}

pub(super) fn page(a: &mut App, notice: Option<String>) -> Page {
    let view = weather::view();
    let shown = shown(view);
    let at = a.weather.at.min(shown.len().saturating_sub(1));
    let now = view.and_then(|v| v.now);
    let card = match shown.get(at) {
        Some(&WAIT) => [tr("Wait"), String::new(), tr("Let time pass, no rest and no save")],
        Some(&DYNAMIC) => {
            let v = view.unwrap_or_default();
            [tr(KINDS[DYNAMIC].name), tr(if v.dynamic { "On" } else { "Off" }), tr(if v.warned { "Hurricane warning. Evacuate now" } else { KINDS[DYNAMIC].about })]
        }
        Some(&HAARP) => {
            let v = view.unwrap_or_default();
            [tr(KINDS[HAARP].name), if v.haarp { tr("Yours") } else if v.price > 0 { money(v.price as u64) } else { tr("Free") }, tr(KINDS[HAARP].about)]
        }
        Some(&k) => [tr(KINDS[k].name), if now == Some(k) { tr("Right now") } else if locked(k) && !view.is_some_and(|v| v.haarp) { tr("Locked") } else { String::new() }, tr(KINDS[k].about)],
        None => [tr("Weather"), String::new(), tr("Looking at the sky...")],
    };
    Page {
        network: Some(Network {
            title: tr("Weather & Time"),
            label: tr("Right now"),
            cash: now.map_or_else(|| tr("Mixed"), |k| tr(KINDS[k].name)),
            apps: shown.iter().map(|&k| if k == WAIT { (AppIcon::Wait, tr("Wait")) } else { (KINDS[k].icon, tr(KINDS[k].name)) }).collect(),
            chosen: at,
            card,
            change: None,
            hints: [tr(match (shown.get(at), view) { (Some(&WAIT), _) => "A  Open", (Some(&HAARP), Some(v)) if !v.haarp => if a.weather.sure { "A  Yes, buy it" } else { "A  Buy it" }, (Some(&HAARP), _) => "A  Look", (Some(&DYNAMIC), Some(v)) if v.dynamic => "A  Turn off", (Some(&DYNAMIC), _) => "A  Turn on", _ => "A  Change to this" }), tr("B  Back")],
            notice,
            ..Network::default()
        }),
        ..Page::default()
    }
}

#[test]
fn a_press_asks_for_the_kind_under_the_cursor() {
    let mut there = [true; KINDS.len()];
    there[2] = false;
    let s = shown(Some(View { there, ..View::default() }));
    assert_eq!(s, [0, 1, 3, 4, 5, 6, 7, 8, 9, 10, WAIT]);
    // Wait is there even before the sky was read.
    assert_eq!(shown(None), [WAIT]);
    assert!(!locked(0) && !locked(DYNAMIC) && !locked(HAARP) && (1..=8).all(locked));
    let mut b = Browser { open: true, ..Browser::default() };
    assert_eq!(b.input(&s, CONFIRM), Some(0));
    b.input(&s, RIGHT);
    b.input(&s, DOWN);
    assert_eq!(b.input(&s, CONFIRM), Some(5));
    // Nothing known yet: nothing to press, and Back still leaves.
    assert_eq!(b.input(&[], CONFIRM), None);
    b.input(&[], BACK);
    assert!(!b.open);
}
