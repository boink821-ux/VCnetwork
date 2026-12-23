//! The kinds of weather the Weather app offers, for its page. The script side
//! (shopweather.rs) says which the title has and which it is, and does the change.

pub use larp_gpu::phonescreen::AppIcon;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Kind {
    pub name: &'static str,
    pub about: &'static str,
    pub icon: AppIcon,
    /// The title's names for it (their joaat is the type), the best first.
    pub types: &'static [&'static str],
}

const fn kind(name: &'static str, about: &'static str, icon: AppIcon, types: &'static [&'static str]) -> Kind {
    Kind { name, about, icon, types }
}

/// The first gives the sky back to the title.
pub static KINDS: [Kind; 11] = [
    kind("Normal", "Let the game choose again", AppIcon::WxNormal, &[]),
    kind("Sunny", "Blue sky and plenty of sun", AppIcon::WxSunny, &["sunny", "am_sunny", "am_highpressure", "extrasunny"]),
    kind("Clear", "A calm, clear sky", AppIcon::WxClear, &["clear", "am_clear"]),
    kind("Cloudy", "Sun with clouds going by", AppIcon::WxCloudy, &["clouds", "am_clouds", "am_mixed", "cloudy"]),
    kind("Overcast", "Grey from end to end", AppIcon::WxOvercast, &["overcast", "am_overcast", "overcastdark"]),
    kind("Fog", "You won't see far", AppIcon::WxFoggy, &["fog", "am_fog", "am_veryfoggy", "am_patchymist", "misty"]),
    kind("Rain", "Wet roads, drive with care", AppIcon::WxRain, &["rain", "am_rain", "am_heavyrain", "am_drizzle", "am_shower", "am_heavyshowera", "am_heavyshowerb", "drizzle", "shower"]),
    kind("Storm", "Thunder, lightning, wet roads", AppIcon::WxStorm, &["thunder", "am_thunder", "am_thunder_lightning", "am_thunder_storm", "thunderstorm"]),
    kind("Hurricane", "Hold on to your roof", AppIcon::WxHurricane, &["hurricane", "am_hurricane", "am_tropical_storm"]),
    kind("Dynamic", "It changes by itself, hurricanes too", AppIcon::WxDynamic, &[]),
    kind("HAARP", "Government surplus. Controls the weather", AppIcon::WxHaarp, &[]),
];

/// The switch among them: weather that changes by itself.
pub const DYNAMIC: usize = 9;
/// What it takes to choose the weather himself: bought once.
pub const HAARP: usize = 10;

/// Whether a press on it needs HAARP.
pub fn locked(kind: usize) -> bool {
    (1..DYNAMIC).contains(&kind)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// Which of KINDS the title has.
    pub there: [bool; KINDS.len()],
    /// What it is now, if it is one of them.
    pub now: Option<usize>,
    pub dynamic: bool,
    /// A hurricane is on its way.
    pub warned: bool,
    /// Whether HAARP is his; else its price, and how much of that his bank
    /// lacks.
    pub haarp: bool,
    pub price: i64,
    pub short: i64,
}

/// An emergency alert over the game: its heading, its line, and until when.
static ALERT: Mutex<Option<(String, String, std::time::Instant)>> = Mutex::new(None);

pub fn set_alert(title: &str, line: &str, for_: std::time::Duration) {
    *ALERT.lock().unwrap_or_else(|e| e.into_inner()) = Some((title.into(), line.into(), std::time::Instant::now() + for_));
    // (Never while ALERT is held.)
    super::super::menu::hint();
}

pub fn clear_alert() {
    if ALERT.lock().unwrap_or_else(|e| e.into_inner()).take().is_some() {
        super::super::menu::hint();
    }
}

pub fn alert() -> Option<(String, String)> {
    let mut a = ALERT.lock().unwrap_or_else(|e| e.into_inner());
    a.take_if(|a| std::time::Instant::now() >= a.2);
    a.as_ref().map(|a| (a.0.clone(), a.1.clone()))
}

static VIEW: Mutex<Option<View>> = Mutex::new(None);
static WATCHED: AtomicBool = AtomicBool::new(false);
static ASKED: Mutex<Option<usize>> = Mutex::new(None);

pub fn publish(next: View) {
    if VIEW.lock().unwrap_or_else(|e| e.into_inner()).replace(next) != Some(next) {
        // (Never while VIEW is held.)
        super::super::phoneapp::refresh();
    }
}

pub fn view() -> Option<View> {
    *VIEW.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn watch(on: bool) {
    WATCHED.store(on, Ordering::Release);
}

pub fn watched() -> bool {
    WATCHED.load(Ordering::Acquire) && super::phone_page_open()
}

pub fn ask(kind: usize) {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(kind);
}

pub fn take_ask() -> Option<usize> {
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}
