//! The speedometer in a small window of its own, at the bottom middle of the
//! game's: see through, never clicked, and drawn again only when what it shows
//! has changed. (Not in the shop page's window: both can show at once.)

use larp_gpu::phonescreen::Dash;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub mph: u32,
    /// How far up its range the engine is, and how full the tank: 0 to 1.
    pub revs: f32,
    pub fuel: f32,
    /// Fast enough for a star.
    pub over: bool,
    /// The road's speed limit in mph, for the sign; 0: none.
    pub limit: u32,
}

static NOW: Mutex<Option<(Dash, Instant)>> = Mutex::new(None);
/// Without a new reading for so long he doesn't drive any more (or the game
/// stands, or loads): it goes away.
const STALE: Duration = Duration::from_millis(600);

/// He drives, and this is what it reads.
pub fn set(r: Reading) {
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some((Dash::new(r.mph, r.revs, r.fuel, r.over, r.limit), Instant::now()));
    window();
}

/// Its window is there from now on.
pub(super) fn window() {
    #[cfg(windows)]
    {
        static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        shown::start(&STARTED, shown::Small { name: "speedometer", class: "phonemod-speedometer", look: showing, draw: |d, high| larp_gpu::phonescreen::speedo(d, high), bottom: 34, every_ms: 50 });
    }
}

/// What to show now, if anything.
pub fn showing() -> Option<Dash> {
    NOW.lock().unwrap_or_else(|e| e.into_inner()).filter(|n| n.1.elapsed() < STALE).map(|n| n.0)
}

/// How long he still sits in the cell, where the speedometer is else.
pub mod clock {
    use super::{Duration, Instant, Mutex};

    static NOW: Mutex<Option<(u32, Instant)>> = Mutex::new(None);

    /// Seconds left.
    pub fn set(secs: u32) {
        *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some((secs, Instant::now()));
        #[cfg(windows)]
        {
            static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            super::shown::start(&STARTED, super::shown::Small { name: "clock", class: "phonemod-clock", look: showing, draw: |s, high| larp_gpu::phonescreen::clock(s, high), bottom: 34, every_ms: 100 });
        }
    }

    pub fn showing() -> Option<u32> {
        NOW.lock().unwrap_or_else(|e| e.into_inner()).filter(|n| n.1.elapsed() < Duration::from_millis(1_000)).map(|n| n.0)
    }
}

#[cfg(windows)]
pub(super) mod shown {
    use super::super::window::{game_window, present, proc, wide};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetForegroundWindow, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, WNDCLASSW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    /// A small window at the middle of the game's: what it shows, how that is
    /// drawn for a screen so many pixels high, and how far up it is (at 1080p).
    pub(in super::super) struct Small<T: 'static> {
        pub(in super::super) name: &'static str,
        pub(in super::super) class: &'static str,
        pub(in super::super) look: fn() -> Option<T>,
        pub(in super::super) draw: fn(&T, i32) -> (i32, i32, Vec<u32>),
        pub(in super::super) bottom: i32,
        pub(in super::super) every_ms: u64,
    }

    pub(in super::super) fn start<T: Copy + PartialEq + 'static>(started: &AtomicBool, small: Small<T>) {
        if !started.load(Ordering::Relaxed) && !started.swap(true, Ordering::AcqRel) {
            let _ = std::thread::Builder::new().name(format!("phonemod {}", small.name)).spawn(move || run(&small));
        }
    }

    fn run<T: Copy + PartialEq>(small: &Small<T>) {
        let name = small.name;
        let class = wide(small.class);
        // SAFETY: a window class and window of our own, used on this thread only.
        let hwnd = unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW,
                class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 1, 1,
                std::ptr::null_mut(), std::ptr::null_mut(), module, std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            tracing::warn!("{name}: no window could be made");
            return;
        }
        // The game's window is looked for twice a second.
        let mut game: Option<(usize, RECT, Instant)> = None;
        let mut drawn = None;
        let mut shown = false;
        let (mut times, mut spent) = (0u32, Duration::ZERO);
        loop {
            // SAFETY: our thread's message queue.
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            let want = (small.look)().filter(|_| !crate::settings::shop::desk::is_open());
            if want.is_some() && game.is_none_or(|g| g.2.elapsed() > Duration::from_millis(500)) {
                game = game_window(hwnd).map(|(w, r)| (w as usize, r, Instant::now()));
            }
            // (Never over another program.)
            // SAFETY: a plain window query.
            let front = unsafe { GetForegroundWindow() } as usize;
            match (want, game.filter(|g| g.0 == front)) {
                (Some(what), Some((_, r, _))) => {
                    let high = r.bottom - r.top;
                    let look = (what, r.left, r.top, r.right, r.bottom);
                    if drawn != Some(look) {
                        let begun = Instant::now();
                        let (w, h, px) = (small.draw)(&what, high);
                        let up = high * small.bottom / 1080;
                        present(hwnd, r.left + (r.right - r.left - w) / 2, r.bottom - h - up, w, h, &px);
                        drawn = Some(look);
                        (times, spent) = (times + 1, spent + begun.elapsed());
                        if times == 1_000 {
                            tracing::info!("{name}: drawn 1000 times, {:.2} ms each", spent.as_secs_f64());
                        }
                    }
                    if !shown {
                        // SAFETY: our window.
                        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
                        shown = true;
                    }
                }
                _ if shown => {
                    // SAFETY: our window.
                    unsafe { ShowWindow(hwnd, SW_HIDE) };
                    shown = false;
                }
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(if shown { small.every_ms } else { 250 }));
        }
    }
}

#[test]
fn it_goes_away_when_nothing_is_read() {
    set(Reading { mph: 42, revs: 0.4, fuel: 0.7, over: false, limit: 45 });
    assert_eq!(showing(), Some(Dash::new(42, 0.4, 0.7, false, 45)));
    std::thread::sleep(STALE + Duration::from_millis(50));
    assert_eq!(showing(), None);
}
