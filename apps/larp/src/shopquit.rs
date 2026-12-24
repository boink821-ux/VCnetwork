//! Save and quit (the phone's quitpage.rs): the game's own save is asked for
//! as after a sleep (shophome.rs `ask_save`: $1), seen to be written, and the
//! game's window is told to close. A game that does not close by itself is
//! ended.

use larp_hle::settings::shop as menu;
use larp_hle::settings::shop::quit::{self, Ask, Stage};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// So long for the save to come, and after it for the last of it to reach
/// the disk.
const PATIENCE: u64 = 32_000;
const SETTLE: u64 = 2_500;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Idle,
    /// Since when, and how many saves there had been.
    Waits(u64, u64),
    Saved(u64),
    Refused,
    Closes,
}

static STEP: Mutex<Step> = Mutex::new(Step::Idle);
/// The saves seen, and when the last came.
static SEEN: AtomicU64 = AtomicU64::new(0);
static SEEN_AT: AtomicU64 = AtomicU64::new(0);

fn next(step: Step, asked: Option<Ask>, writes: u64, now: u64) -> Step {
    match (step, asked) {
        (Step::Closes, _) => Step::Closes,
        (Step::Idle | Step::Refused, Some(Ask::Save)) => Step::Waits(now, writes),
        (Step::Idle | Step::Refused, Some(Ask::Leave)) => Step::Closes,
        (Step::Waits(_, before), _) if writes > before => Step::Saved(now),
        (Step::Waits(since, _), _) if now > since + PATIENCE => Step::Refused,
        (Step::Saved(at), _) if now >= at + SETTLE => Step::Closes,
        _ => step,
    }
}

/// "Last saved 40 seconds ago", in steps a page need not follow all the time.
fn ago(saved: Option<u64>) -> String {
    match saved {
        None => "Not saved yet since you started".to_owned(),
        Some(s) if s < 10 => "Saved just now".to_owned(),
        Some(s) if s < 60 => format!("Last saved {} seconds ago", s / 10 * 10),
        Some(s) if s < 120 => "Last saved a minute ago".to_owned(),
        Some(s) => format!("Last saved {} minutes ago", s / 60),
    }
}

/// On the script thread, many times a second.
pub(crate) fn tick(now: u64) {
    let writes = crate::modsave::writes();
    if SEEN.swap(writes, Ordering::Relaxed) < writes {
        SEEN_AT.store(now, Ordering::Relaxed);
    }
    let Ok(mut step) = STEP.try_lock() else { return };
    let asked = quit::take_ask();
    let was = *step;
    // (Closed and opened again after a refusal: it asks anew.)
    if was == Step::Refused && asked.is_none() && quit::watched() && quit::view().0 == Stage::Asks {
        *step = Step::Idle;
    }
    *step = next(*step, asked, writes, now);
    if *step != was {
        tracing::info!("quit: {was:?} -> {:?}", *step);
        match *step {
            Step::Waits(..) => crate::shophome::ask_save(),
            Step::Refused => menu::status("The game didn't save. Finish what you're doing, then try again."),
            Step::Closes => close(),
            _ => {}
        }
    }
    if *step != was || quit::watched() {
        let stage = match *step {
            Step::Idle => Stage::Asks,
            Step::Waits(..) | Step::Saved(_) => Stage::Saving,
            Step::Refused => Stage::Refused,
            Step::Closes => Stage::Closing,
        };
        quit::publish(stage, ago((writes > 0).then(|| now.saturating_sub(SEEN_AT.load(Ordering::Relaxed)) / 1_000)));
    }
}

/// The window is told to close, as by its X; 6 s later what is left is ended.
#[cfg(all(windows, not(test)))]
fn close() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(each: unsafe extern "system" fn(isize, isize) -> i32, with: isize) -> i32;
        fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
        fn IsWindowVisible(window: isize) -> i32;
        fn PostMessageW(window: isize, message: u32, w: usize, l: isize) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn TerminateProcess(process: isize, code: u32) -> i32;
    }
    unsafe extern "system" fn each(window: isize, _: isize) -> i32 {
        const WM_CLOSE: u32 = 0x10;
        let mut process = 0;
        // SAFETY: a window the system just named; one u32 is written.
        unsafe {
            GetWindowThreadProcessId(window, &mut process);
            if process == std::process::id() && IsWindowVisible(window) != 0 {
                PostMessageW(window, WM_CLOSE, 0, 0);
            }
        }
        1
    }
    std::thread::spawn(|| {
        // (The page says so first.)
        std::thread::sleep(std::time::Duration::from_millis(700));
        tracing::info!("quit: the window is told to close");
        // SAFETY: the callback above keeps to its contract.
        unsafe { EnumWindows(each, 0) };
        std::thread::sleep(std::time::Duration::from_secs(6));
        tracing::info!("quit: still there after 6 s: ended");
        std::thread::sleep(std::time::Duration::from_millis(200));
        // SAFETY: our own process.
        unsafe { TerminateProcess(GetCurrentProcess(), 0) };
    });
}

#[cfg(not(all(windows, not(test))))]
fn close() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_closes_only_once_the_save_is_there() {
        let s = next(Step::Idle, Some(Ask::Save), 7, 1_000);
        assert_eq!(s, Step::Waits(1_000, 7));
        assert_eq!(next(s, None, 7, 20_000), s);
        // Pressed again meanwhile, or told to leave: the save first.
        assert_eq!(next(s, Some(Ask::Leave), 7, 20_000), s);
        let saved = next(s, None, 8, 21_000);
        assert_eq!((saved, next(saved, None, 8, 22_000), next(saved, None, 8, 23_500)), (Step::Saved(21_000), saved, Step::Closes));
        // No save (a mission): the game stays open.
        assert_eq!(next(s, None, 7, 40_000), Step::Refused);
        assert_eq!(next(Step::Refused, Some(Ask::Leave), 7, 41_000), Step::Closes);
        assert_eq!(next(Step::Idle, None, 9, 1), Step::Idle);
    }

    #[test]
    fn the_last_save_in_words() {
        assert_eq!([ago(None), ago(Some(3)), ago(Some(47)), ago(Some(75)), ago(Some(305))], ["Not saved yet since you started", "Saved just now", "Last saved 40 seconds ago", "Last saved a minute ago", "Last saved 5 minutes ago"].map(String::from));
    }
}
