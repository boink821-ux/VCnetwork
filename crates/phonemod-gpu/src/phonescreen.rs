//! Pages, photos and icon geometry shared with the built-in shop. The DLL
//! can display the same frame either on the phone or in its owned window.
#[path = "../../larp-gpu/src/phonescreen/page.rs"]
mod page;
#[path = "../../larp-gpu/src/phonescreen/png.rs"]
mod png;
#[cfg(windows)]
#[path = "../../larp-gpu/src/phonescreen/text.rs"]
mod text;
#[cfg(target_os = "linux")]
pub mod text;
#[cfg(target_os = "linux")]
pub use page::{draw, region};
#[cfg(target_os = "linux")]
pub use png::icon_rgba;
#[path = "phonescreen/pill.rs"]
mod pill;
pub use pill::{alert, pill};
#[path = "phonescreen/speedo.rs"]
mod speedo;
pub use speedo::{Dash, clock, speedo};
#[path = "phonescreen/lockpick.rs"]
mod lockpick;
pub use lockpick::{FULL as LOCK_FULL, Lock, MISSES as LOCK_MISSES, PINS as LOCK_PINS, lockpick, turn};
#[path = "phonescreen/respectbar.rs"]
mod respectbar;
pub use respectbar::{MIDDLE as RESPECT_MIDDLE, NEXT as RESPECT_NEXT, RANKS as RESPECT_RANKS, respect_bar};
#[path = "phonescreen/bankline.rs"]
mod bankline;
pub use bankline::{CASH_ALONE, FROM_WALLET as BANK_LINE_FROM_WALLET, money_lines};
pub use page::empire;
pub use page::{Light, Term, TermAct, TermBody, TermBox, TermCard, TermRow, TermSide, DESK_DOWN, Desk, WIDE, Rank, Ranks, HitFile, HitLine, HitStep, Hits, Quit, Alley, AlleyLine, AlleyOrder, AlleyPic, Help, Lesson, Topic, Kind, Tune, Tunes, Bubble, Chat, ChatRow, Side, ACROSS, Alarm, AppIcon, Bank, Holding, Listing, Network, Shillow, ShillowView, Sketch, Tone, GuestIcon, Page, Row, RowKind, panda_icon_png};


use std::sync::{Arc, Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub struct Frame {
    pub number: u64,
    pub rgba: Vec<[u8; 4]>,
    pub regions: Vec<[u32; 4]>,
    pub icon: bool,
    /// A computer's screen, 1920 x 1080: never on the phone.
    pub wide: bool,
}
static PAGE: Mutex<Option<Page>> = Mutex::new(None);
const TEXTURE_TIMEOUT: Duration = Duration::from_millis(600);

// Painting a new tab is asynchronous. A pending page does not mean the
// phone has stopped accepting copies. Keep the last successful copy across
// page changes, and allow one timeout for the first upload on opening.
#[derive(Default)]
struct Display {
    frame: Option<Arc<Frame>>,
    last_texture: Option<Instant>,
}

impl Display {
    fn publish(&mut self, frame: Frame, now: Instant) {
        if frame.icon {
            self.last_texture = None;
        } else {
            self.last_texture.get_or_insert(now);
        }
        self.frame = Some(Arc::new(frame));
    }

    fn copied(&mut self, n: u64, now: Instant) {
        // Ignore late callbacks after closing the app or replacing a frame.
        if self.frame.as_ref().is_some_and(|f| !f.icon && f.number == n) {
            self.last_texture = Some(now);
        }
    }

    fn window(&self, forced: bool, now: Instant) -> Option<Arc<Frame>> {
        let frame = self.frame.as_ref()?;
        if frame.wide {
            return Some(Arc::clone(frame));
        }
        if frame.icon || (!forced && self.last_texture.is_some_and(|t| now.saturating_duration_since(t) < TEXTURE_TIMEOUT)) {
            return None;
        }
        Some(Arc::clone(frame))
    }
}

static DISPLAY: Mutex<Display> = Mutex::new(Display { frame: None, last_texture: None });
static NUMBER: AtomicU64 = AtomicU64::new(0);
static WATCH: AtomicBool = AtomicBool::new(false);
/// Whether there is a picture to put on the phone: asked at each of the
/// title's barriers, tens of thousands a second, so without the lock.
static SHOWS: AtomicBool = AtomicBool::new(false);
/// The computer shows another app's moving pictures (the casino's): the next
/// comes while one is drawn, so one that is a little late is shown too.
static MOVING: AtomicBool = AtomicBool::new(false);
static PAINTER: OnceLock<std::thread::Thread> = OnceLock::new();

pub fn watch(on: bool) { WATCH.store(on, Ordering::Release); }
pub fn found() -> bool { WATCH.load(Ordering::Acquire) }
pub fn number() -> u64 { NUMBER.load(Ordering::Acquire) }
pub fn copied(n: u64) {
    DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).copied(n, Instant::now());
}

/// Check the frame and the timeout together so a repaint cannot race the decision.
pub fn window_frame(forced: bool) -> Option<Arc<Frame>> {
    DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).window(forced, Instant::now())
}

pub fn current() -> Option<Arc<Frame>> {
    DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).frame.clone()
}

pub fn has_frame() -> bool { SHOWS.load(Ordering::Acquire) }

pub fn hide() {
    MOVING.store(false, Ordering::Release);
    let mut slot = PAGE.lock().unwrap_or_else(|e| e.into_inner());
    if slot.take().is_some() {
        NUMBER.fetch_add(1, Ordering::Release);
        let mut out = DISPLAY.lock().unwrap_or_else(|e| e.into_inner());
        *out = Display::default();
        SHOWS.store(false, Ordering::Release);
    }
}

pub fn show(page: Page) {
    let mut slot = PAGE.lock().unwrap_or_else(|e| e.into_inner());
    if slot.as_ref() == Some(&page) { return; }
    // Invalidate the previous paint before clearing its frame. The painter
    // checks this number under DISPLAY and reads the new page under PAGE.
    MOVING.store(page.desk.is_some() && page.raw.is_some(), Ordering::Release);
    NUMBER.fetch_add(1, Ordering::Release);
    if slot.as_ref().is_some_and(|old| old.home_icon != page.home_icon || old.desk.is_some() != page.desk.is_some()) {
        let mut out = DISPLAY.lock().unwrap_or_else(|e| e.into_inner());
        *out = Display::default();
        SHOWS.store(false, Ordering::Release);
    }
    *slot = Some(page);
    drop(slot);
    PAINTER.get_or_init(|| std::thread::spawn(paint).thread().clone()).unpark();
}

fn paint() {
    let mut moving = page::Moving::default();
    loop {
        std::thread::park();
        let (n, page) = {
            let request = PAGE.lock().unwrap_or_else(|e| e.into_inner());
            (number(), request.clone())
        };
        let Some(page) = page else { continue };
        let wide = page.desk.is_some();
        let (w, h) = if wide { WIDE } else { (512, 1024) };
        let begun = Instant::now();
        let late = wide && page.raw.is_some();
        let rgba = if wide { moving.draw(&page, w, h) } else { page::draw(&page, w, h) };
        if wide {
            note_ms(begun);
        }
        let mut regions = page::region(&page, 512, 1024);
        if page.home_icon {
            regions = bare(&regions, &rgba);
        }
        let frame = Frame { number: n, icon: page.home_icon, wide, regions, rgba };
        let mut out = DISPLAY.lock().unwrap_or_else(|e| e.into_inner());
        if number() == n || late && MOVING.load(Ordering::Acquire) {
            out.publish(frame, Instant::now());
            SHOWS.store(!wide, Ordering::Release);
        }
    }
}

/// The longest a computer's page took to draw, in ms (for the log).
static SLOWEST: AtomicU64 = AtomicU64::new(0);

fn note_ms(begun: Instant) {
    SLOWEST.fetch_max(begun.elapsed().as_millis() as u64, Ordering::Relaxed);
}

pub fn slowest() -> u64 { SLOWEST.swap(0, Ordering::Relaxed) }

/// The parts of the home screen the icon and its name really cover, a row
/// each: around them (page.rs `STRIP`) the phone's wallpaper stays. There is
/// no picture of the wallpaper here to paint that with.
fn bare(regions: &[[u32; 4]], rgba: &[[u8; 4]]) -> Vec<[u32; 4]> {
    const AROUND: [u8; 4] = [0x0b, 0x0c, 0x0f, 255];
    let mut parts = Vec::new();
    for &[left, top, right, bottom] in regions {
        for y in top..bottom {
            let row = &rgba[(y * 512 + left) as usize..(y * 512 + right) as usize];
            let Some(first) = row.iter().position(|&p| p != AROUND) else { continue };
            let last = row.iter().rposition(|&p| p != AROUND).unwrap_or(first);
            parts.push([left + first as u32, y, left + last as u32 + 1, y + 1]);
        }
    }
    parts
}

// Grid focus comes from the title's UI messages in a DLL.
pub fn home_cursor() -> Option<usize> { None }
pub fn cursor_reading() -> bool { false }
pub fn poll_readback() {}
pub fn request_dump(_name: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(number: u64, icon: bool) -> Frame {
        Frame { number, icon, wide: false, rgba: vec![], regions: vec![] }
    }

    #[test]
    fn the_name_on_the_home_screen_has_no_bar_around_it() {
        let page = Page { home_icon: true, home_slot: Some(14), home_selected: true, game_ring: true, no_badge: true, ..Default::default() };
        let rgba = page::draw(&page, 512, 1024);
        let parts = bare(&page::region(&page, 512, 1024), &rgba);
        let (icon, name): (Vec<[u32; 4]>, Vec<_>) = parts.iter().partition(|p| p[1] < 800);
        assert!((84..=90).contains(&icon.len()), "{}", icon.len());
        assert!((40..=46).contains(&name.len()), "{}", name.len());
        assert!(name.iter().all(|p| p[0] > 130 && p[2] < 380), "{name:?}");
        // Wide enough for the name of the app it is made from, "Settings".
        assert!(name.iter().any(|p| p[2] - p[0] >= 150));
        if let Some(dir) = std::env::var_os("LARP_PHONE_PAGE_OUT") {
            let mut px = vec![[0u8; 4]; rgba.len()];
            for p in &parts { for x in p[0]..p[2] { px[(p[1] * 512 + x) as usize] = rgba[(p[1] * 512 + x) as usize]; } }
            std::fs::write(std::path::PathBuf::from(dir).join("home-parts.png"), png::encode(512, 1024, &px, true)).unwrap();
        }
    }

    #[test]
    fn tab_changes_stay_on_the_phone_between_paint_and_upload() {
        let mut d = Display::default();
        let t = Instant::now();
        for n in 1..=18 {
            let paint = t + Duration::from_millis(n * 120);
            d.publish(frame(n, false), paint);
            assert!(d.window(false, paint + Duration::from_millis(50)).is_none());
            d.copied(n, paint + Duration::from_millis(80));
        }
    }

    #[test]
    fn continuous_repainting_cannot_mask_texture_loss_or_prevent_recovery() {
        let t = Instant::now();
        let mut d = Display::default();
        d.publish(frame(1, false), t);
        d.copied(1, t);
        d.publish(frame(2, false), t + Duration::from_millis(300));
        d.copied(1, t + Duration::from_millis(550));
        assert!(d.window(false, t + Duration::from_millis(599)).is_none());
        assert_eq!(d.window(false, t + TEXTURE_TIMEOUT).unwrap().number, 2);
        d.copied(2, t + TEXTURE_TIMEOUT);
        assert!(d.window(false, t + TEXTURE_TIMEOUT).is_none());
    }

    #[test]
    fn first_upload_gets_one_grace_period_and_force_never_shows_an_icon() {
        let t = Instant::now();
        let mut d = Display::default();
        d.publish(frame(1, true), t);
        d.copied(1, t);
        assert!(d.window(true, t).is_none());
        d.publish(frame(2, false), t);
        assert!(d.window(false, t).is_none());
        assert_eq!(d.window(true, t).unwrap().number, 2);
        d.publish(frame(3, false), t + Duration::from_millis(500));
        assert_eq!(d.window(false, t + TEXTURE_TIMEOUT).unwrap().number, 3);
        d = Display::default();
        assert!(d.window(true, t + TEXTURE_TIMEOUT).is_none());
        d.publish(frame(5, false), t + TEXTURE_TIMEOUT);
        assert!(d.window(false, t + TEXTURE_TIMEOUT).is_none());
    }
}
