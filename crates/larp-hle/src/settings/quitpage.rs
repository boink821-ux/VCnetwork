//! "Done for tonight?", from the bar under the network's apps.

use super::{App, BACK, CONFIRM, DOWN, Page, UP, moved, shop, tr};
use larp_gpu::phonescreen::Quit;
use shop::quit::{self, Ask, Stage};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    at: usize,
}

const ACTS: [(&str, Option<Ask>); 3] = [("Save and quit", Some(Ask::Save)), ("Quit without saving", Some(Ask::Leave)), ("Keep playing", None)];

pub(super) fn open(a: &mut App) {
    quit::watch(true);
    a.quit = Browser { open: true, at: 0 };
}

impl Browser {
    fn input(&mut self, stage: Stage, act: u32) -> Option<Ask> {
        // (Once it saves or closes there is nothing to choose.)
        if matches!(stage, Stage::Saving | Stage::Closing) {
            return None;
        }
        if act & BACK != 0 {
            self.open = false;
        } else if act & (UP | DOWN) != 0 {
            self.at = moved(self.at, ACTS.len(), act & (UP | DOWN));
        } else if act & CONFIRM != 0 {
            let what = ACTS[self.at].1;
            self.open = what.is_some();
            return what;
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.quit.open {
        return false;
    }
    if let Some(what) = a.quit.input(quit::view().0, act) {
        tracing::info!("phone shop: quit: {what:?}");
        quit::ask(what);
    }
    if !a.quit.open {
        quit::watch(false);
    }
    true
}

pub(super) fn page(a: &App) -> Page {
    let (stage, saved) = quit::view();
    Page { quit: Some(draw(&a.quit, stage, &saved)), ..Page::default() }
}

fn draw(b: &Browser, stage: Stage, saved: &str) -> Quit {
    let (title, about) = match stage {
        Stage::Asks => ("Done for tonight?", saved),
        Stage::Saving => ("Saving...", "The game closes when it's done"),
        Stage::Refused => ("It didn't save", "Finish what you're doing, then try again"),
        Stage::Closing => ("See you later", "Closing the game"),
    };
    let busy = matches!(stage, Stage::Saving | Stage::Closing);
    Quit {
        title: tr(title),
        about: tr(about),
        acts: if busy { Vec::new() } else { ACTS.iter().map(|x| tr(x.0)).collect() },
        chosen: b.at,
        hints: if busy { Default::default() } else { [tr("A  Choose"), tr("B  Back")] },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_asks_first_and_waits_while_it_saves() {
        let mut b = Browser { open: true, at: 0 };
        assert_eq!((b.input(Stage::Asks, CONFIRM), b.open), (Some(Ask::Save), true));
        assert_eq!((b.input(Stage::Saving, BACK), b.input(Stage::Saving, CONFIRM), b.open), (None, None, true));
        b.input(Stage::Refused, DOWN);
        assert_eq!(b.input(Stage::Refused, CONFIRM), Some(Ask::Leave));
        b.input(Stage::Asks, DOWN);
        assert_eq!((b.input(Stage::Asks, CONFIRM), b.open), (None, false));
        assert!(draw(&b, Stage::Saving, "").acts.is_empty() && draw(&b, Stage::Refused, "").acts.len() == 3);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn quit_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        for (name, stage) in [("asks", Stage::Asks), ("saving", Stage::Saving), ("refused", Stage::Refused)] {
            let p = Page { quit: Some(draw(&Browser { open: true, at: 0 }, stage, "Last saved 40 seconds ago")), ..Page::default() };
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(&p, 512, 1024).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("quit-{name}.raw")), raw).unwrap();
        }
    }
}
