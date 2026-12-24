//! The wake time chosen on the phone (shophome.rs, at a bed): the phone is
//! brought out as the player would (its button given to the title), this
//! page is drawn on its home screen, and the phone goes away again before he
//! sleeps. Any step that does not come in time ends in `Failed`, and the bed
//! asks with its line of text instead.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::super::menu::{BACK, CONFIRM, DOWN, LEFT, RIGHT, UP, press_for_title};
use super::super::phoneapp;
use super::{Screen, screen};
pub use larp_gpu::phonescreen::Alarm;

/// Morning, noon, evening, night.
const PRESETS: [(&str, u32); 4] = [("Morning", 7), ("Noon", 12), ("Evening", 18), ("Night", 0)];
/// The home screen is up this long before the page is drawn on it.
const SETTLE: Duration = Duration::from_millis(450);
/// An app the phone came out on is left for the home screen after this.
const APP_LEFT: Duration = Duration::from_millis(900);
const COMES: Duration = Duration::from_secs(5);
const GOES: Duration = Duration::from_millis(2500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Waiting,
    Picked(u32),
    Back,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Coming { since: Instant, seen: Option<(Screen, Instant)>, backs: u8 },
    Shown,
    /// Done, the phone being put away.
    Going { since: Instant, end: Outcome, asked: Option<Instant> },
}

#[derive(Debug)]
struct State {
    stage: Stage,
    now: u32,
    hour: u32,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
/// The page is the one open on the phone (phoneapp.rs keeps it).
static ON: AtomicBool = AtomicBool::new(false);

pub(in crate::settings) fn set_on(on: bool) {
    ON.store(on, Ordering::Release);
}

/// "4:00", "PM".
fn clock(h: u32, m: u32) -> (String, String) {
    let twelve = if h % 12 == 0 { 12 } else { h % 12 };
    (format!("{twelve}:{m:02}"), (if h % 24 < 12 { "AM" } else { "PM" }).to_owned())
}

/// Minutes from `now` (of the day) to `hour`; a whole day when it is now.
fn sleeps(now: u32, hour: u32) -> u32 {
    let d = (hour * 60 + 1440 - now % 1440) % 1440;
    if d == 0 { 1440 } else { d }
}

/// The hour after a press: Left and Right by one, Up and Down to the
/// preset before or after it.
pub(in crate::settings) fn moved(hour: u32, act: u32) -> u32 {
    if act & LEFT != 0 {
        (hour + 23) % 24
    } else if act & RIGHT != 0 {
        (hour + 1) % 24
    } else if act & (UP | DOWN) != 0 {
        let ahead = |p: u32| if act & DOWN != 0 { (p + 24 - hour) % 24 } else { (hour + 24 - p) % 24 };
        PRESETS.iter().map(|p| p.1).filter(|&p| p != hour).min_by_key(|&p| ahead(p)).unwrap_or(hour)
    } else {
        hour
    }
}

fn page_of(now: u32, hour: u32) -> Alarm {
    let time = |h, m| {
        let (t, half) = clock(h, m);
        format!("{t} {half}")
    };
    let d = sleeps(now, hour);
    let length = match (d / 60, d % 60) {
        (0, m) => format!("{m} min of sleep"),
        (h, 0) => format!("{h} hours of sleep"),
        (h, m) => format!("{h} h {m} min of sleep"),
    };
    Alarm {
        title: "Alarm".into(),
        now: format!("Now {}", time(now / 60 % 24, now % 60)),
        time: clock(hour, 0),
        length,
        presets: PRESETS.iter().map(|&(n, h)| (n.to_owned(), time(h, 0), h == hour)).collect(),
        button: "Sleep and save".into(),
        hints: ["Left / Right: one hour".into(), "Up / Down: morning, noon, evening, night".into(), "Select: sleep     Back: get up".into()],
    }
}

/// The first of the page's own hours to come.
pub(in crate::settings) fn next(now: u32) -> u32 {
    PRESETS.iter().map(|p| p.1).min_by_key(|&h| sleeps(now, h)).unwrap_or(0)
}

/// The same page for the Wait app (waitpage.rs).
pub(in crate::settings) fn waits(now: u32, hour: u32) -> Alarm {
    let a = page_of(now, hour);
    let [hour_by, presets, _] = a.hints;
    Alarm { title: "Wait".into(), length: a.length.replace(" of sleep", " to wait"), button: "Wait".into(), hints: [hour_by, presets, "Select: wait     Back: go back".into()], ..a }
}

pub(in crate::settings) fn page() -> Alarm {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or_else(Alarm::default, |s| page_of(s.now, s.hour))
}

/// The bed asks: the phone out, the page on `hour`. False when the phone
/// app is off or taken. (Not `usable`: that is true only while the phone is
/// out, and its screen seen; asked here it refused every time, 2026-12-22.)
pub fn ask(now: u32, hour: u32) -> bool {
    if !phoneapp::enabled() || super::vise_managed() || super::phone_page_open() {
        return false;
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    *s = Some(State { stage: Stage::Coming { since: Instant::now(), seen: None, backs: 0 }, now, hour: hour % 24 });
    if screen() == Screen::Away {
        press_for_title(UP);
    }
    tracing::info!("alarm: the phone asked for ({hour}:00)");
    true
}

/// He went, or the save changed: the page and its question end.
pub fn drop_it() {
    if STATE.lock().unwrap_or_else(|e| e.into_inner()).take().is_some() && ON.load(Ordering::Acquire) {
        phoneapp::close();
        press_for_title(BACK);
    }
}

/// The app closed and the phone put away, for the Wait app (its page stood
/// over the whole screen for a second as the game came back from black:
/// 2026-12-23). [`poll`] tells when it is done: anything but `Waiting`.
pub fn put_away() {
    phoneapp::close();
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(State { stage: Stage::Going { since: Instant::now(), end: Outcome::Back, asked: None }, now: 0, hour: 0 });
}

/// A load: nothing is asked any more (the phone goes with the old save).
pub fn forget() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// A press while the page shows. True: it closes.
pub(in crate::settings) fn act(act: u32) -> bool {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = g.as_mut() else { return true };
    let end = if act & BACK != 0 {
        Outcome::Back
    } else if act & CONFIRM != 0 {
        Outcome::Picked(s.hour)
    } else {
        s.hour = moved(s.hour, act);
        return false;
    };
    tracing::info!("alarm: {end:?}");
    s.stage = Stage::Going { since: Instant::now(), end, asked: None };
    true
}

/// The bed's tick, with the time of the day in minutes.
pub fn poll(now: u32) -> Outcome {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = g.as_mut() else { return Outcome::Failed };
    let at = Instant::now();
    let shown = screen();
    let mut open = false;
    let mut end = None;
    let mut redraw = false;
    match &mut s.stage {
        Stage::Coming { since, seen, backs } => {
            if seen.is_none_or(|x| x.0 != shown) {
                *seen = Some((shown, at));
            }
            let stood = seen.map_or(Duration::ZERO, |x| at - x.1);
            if at - *since > COMES {
                tracing::info!("alarm: the page could not be shown (the phone: {shown:?})");
                if shown == Screen::Away {
                    end = Some(Outcome::Failed);
                } else {
                    // Put away before the bed asks by its line.
                    s.stage = Stage::Going { since: at, end: Outcome::Failed, asked: None };
                }
            } else if shown == Screen::Home && stood >= SETTLE && phoneapp::usable() {
                open = true;
                s.stage = Stage::Shown;
            } else if matches!(shown, Screen::App(_)) && stood >= APP_LEFT && *backs < 2 {
                // It came out on the app last used.
                *backs += 1;
                *seen = None;
                press_for_title(BACK);
            }
        }
        Stage::Shown => {
            if !ON.load(Ordering::Acquire) {
                // A call, or the phone put away some other way.
                end = Some(Outcome::Back);
            } else if s.now != now {
                s.now = now;
                redraw = true;
            }
        }
        Stage::Going { since, end: how, asked } => {
            if shown == Screen::Away || at - *since > GOES {
                end = Some(*how);
            } else if asked.is_none_or(|t| at - t > Duration::from_millis(900)) {
                *asked = Some(at);
                press_for_title(BACK);
            }
        }
    }
    if end.is_some() {
        *g = None;
    }
    drop(g);
    if open {
        phoneapp::open_alarm();
        if !ON.load(Ordering::Acquire) {
            *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return Outcome::Failed;
        }
    }
    if redraw {
        phoneapp::refresh_pandakea();
    }
    end.unwrap_or(Outcome::Waiting)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_and_presets_go_round() {
        assert_eq!([next(8 * 60), next(13 * 60), next(18 * 60), next(1)], [12, 18, 0, 7]);
        let w = waits(13 * 60 + 30, 20);
        assert_eq!((w.title.as_str(), w.length.as_str()), ("Wait", "6 h 30 min to wait"));
        assert_eq!([moved(0, LEFT), moved(23, RIGHT), moved(16, LEFT)], [23, 0, 15]);
        assert_eq!([moved(16, DOWN), moved(18, DOWN), moved(0, DOWN), moved(7, DOWN)], [18, 0, 7, 12]);
        assert_eq!([moved(16, UP), moved(12, UP), moved(7, UP), moved(0, UP)], [12, 7, 0, 18]);
    }

    #[test]
    fn the_page_tells_the_time_and_how_long_he_sleeps() {
        let p = page_of(8 * 60 + 44, 16);
        assert_eq!((p.now.as_str(), p.time.0.as_str(), p.time.1.as_str()), ("Now 8:44 AM", "4:00", "PM"));
        assert_eq!(p.length, "7 h 16 min of sleep");
        assert!(p.presets.iter().all(|x| !x.2));
        let p = page_of(23 * 60, 7);
        assert_eq!(p.length, "8 hours of sleep");
        assert_eq!(p.presets.iter().filter(|x| x.2).map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Morning"]);
        assert_eq!(clock(0, 5), ("12:05".to_owned(), "AM".to_owned()));
        assert_eq!(sleeps(7 * 60, 7), 1440);
    }
}
