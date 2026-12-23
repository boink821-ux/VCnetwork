//! The Wait app: the bed's page for the wake time (alarm.rs), for time to
//! pass anywhere. No sleep: no health, no rest, no save.

use super::{App, BACK, CONFIRM, Page, shop, tr};
use shop::{alarm, wait};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    hour: u32,
}

/// Opened on the next of the page's own hours, the likely one.
pub(super) fn open(a: &mut App) {
    let now = wait::now().unwrap_or(0);
    a.wait = Browser { open: true, hour: alarm::next(now) };
}

impl Browser {
    fn input(&mut self, act: u32) -> Option<u32> {
        if act & BACK != 0 {
            self.open = false;
        } else if act & CONFIRM != 0 {
            self.open = false;
            return Some(self.hour);
        } else {
            self.hour = alarm::moved(self.hour, act);
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.wait.open {
        return false;
    }
    if let Some(hour) = a.wait.input(act) {
        wait::ask(hour);
        tracing::info!("phone shop: wait until {hour}:00");
        a.notice_refused = false;
        a.notice = Some((tr("Waiting..."), std::time::Instant::now()));
    }
    true
}

pub(super) fn page(a: &App) -> Page {
    Page { alarm: Some(alarm::waits(wait::now().unwrap_or(0), a.wait.hour)), ..Page::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::RIGHT;

    #[test]
    fn an_hour_is_chosen_and_asked_for_once() {
        let mut b = Browser { open: true, hour: 18 };
        assert_eq!(b.input(RIGHT), None);
        assert_eq!(b.input(CONFIRM), Some(19));
        assert!(!b.open);
        let mut b = Browser { open: true, hour: 18 };
        assert_eq!((b.input(BACK), b.open), (None, false));
        wait::ask(20);
        assert_eq!((wait::take_ask(), wait::take_ask()), (Some(20), None));
    }
}
