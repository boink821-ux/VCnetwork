//! What another DLL in the mods folder may use to have an app of its own on
//! the phone: one exported function that gives a table of functions. The
//! other mod looks for it in the modules loaded and does nothing without it.
//! Every function may be called from any thread and none waits for the title.

use larp_hle::settings::shop::guest;

pub const VERSION: u32 = 2;

#[repr(C)]
pub struct State {
    /// The app is open now (its pictures are shown and it gets the buttons).
    pub open: u32,
    /// How often it was opened.
    pub times_opened: u32,
    /// A save is in play and its money is known.
    pub ready: u32,
    /// Counts the saves loaded: to be given back with each bet.
    pub world: u32,
    pub cash: i64,
    pub chips: i64,
    /// Chips are being bought or paid out.
    pub busy: u32,
    /// Payments ended; the last one's result: 1 done, 2 no money, 3 refused.
    pub ended: u32,
    pub result: u32,
    /// The day in the game (0 from an older mod).
    pub day: u32,
    /// All that was bet in this save.
    pub bet: i64,
}

#[repr(C)]
pub struct Host {
    pub version: u32,
    pub size: u32,
    /// (name, its bytes, icon, its side): RGBA rows, `side` 16 to 512.
    pub register: unsafe extern "C" fn(*const u8, usize, *const [u8; 4], u32) -> u32,
    pub state: unsafe extern "C" fn(*mut State),
    /// A 512 x 1024 RGBA picture; 0 when the app is not open.
    pub show: unsafe extern "C" fn(*const [u8; 4], usize) -> u32,
    /// The next press (1 up, 2 down, 4 left, 8 right, 0x10 A, 0x20 B ...), 0 none.
    pub press: extern "C" fn() -> u32,
    pub close: extern "C" fn(),
    pub buy: extern "C" fn(u32) -> u32,
    pub cash_out: extern "C" fn() -> u32,
    /// Chips lost (less than 0) or won, in the world of `State::world`.
    pub change: extern "C" fn(i64, u32) -> u32,
    /// A line in PandaMart's log.
    pub log: unsafe extern "C" fn(*const u8, usize),
}

/// # Safety
/// `at` null or `len` readable bytes.
unsafe fn text(at: *const u8, len: usize) -> Option<String> {
    if at.is_null() || len > 512 {
        return None;
    }
    // SAFETY: by contract.
    Some(String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(at, len) }).into_owned())
}

unsafe extern "C" fn register(name: *const u8, len: usize, icon: *const [u8; 4], side: u32) -> u32 {
    // SAFETY: the caller's text and icon, of the sizes it gives.
    let Some(name) = (unsafe { text(name, len.min(32)) }) else { return 0 };
    if icon.is_null() || !(16..=512).contains(&side) {
        return 0;
    }
    let rgba = unsafe { std::slice::from_raw_parts(icon, (side * side) as usize) }.to_vec();
    u32::from(guest::register(larp_gpu::phonescreen::GuestIcon { name, side, rgba }))
}

unsafe extern "C" fn state(to: *mut State) {
    if to.is_null() {
        return;
    }
    let s = crate::shopchips::seen();
    let state = State {
        open: guest::is_open().into(),
        times_opened: guest::times_opened(),
        ready: s.ready.into(),
        world: s.world,
        cash: s.cash,
        chips: s.chips,
        busy: s.busy.into(),
        ended: s.ended,
        result: s.result,
        day: crate::shopchips::day(),
        bet: s.bet,
    };
    // SAFETY: the caller's own State.
    unsafe { to.write(state) };
}

unsafe extern "C" fn show(picture: *const [u8; 4], pixels: usize) -> u32 {
    if picture.is_null() || pixels != 512 * 1024 || !guest::is_open() {
        return 0;
    }
    // SAFETY: the caller's picture, of the one size taken.
    u32::from(guest::show(unsafe { std::slice::from_raw_parts(picture, pixels) }.to_vec()))
}

extern "C" fn press() -> u32 {
    guest::next_press()
}

extern "C" fn close() {
    guest::ask_close();
}

extern "C" fn buy(dollars: u32) -> u32 {
    crate::shopchips::buy(dollars).into()
}

extern "C" fn cash_out() -> u32 {
    crate::shopchips::cash_out().into()
}

extern "C" fn change(by: i64, world: u32) -> u32 {
    crate::shopchips::change(by, world).into()
}

unsafe extern "C" fn log(line: *const u8, len: usize) {
    // SAFETY: the caller's text.
    if let Some(line) = unsafe { text(line, len.min(512)) } {
        tracing::info!("phone guest: {line}");
    }
}

static HOST: Host = Host { version: VERSION, size: std::mem::size_of::<Host>() as u32, register, state, show, press, close, buy, cash_out, change, log };

/// The table, or null for a version this PandaMart does not have.
#[unsafe(no_mangle)]
pub extern "C" fn pandamart_app_host(version: u32) -> *const Host {
    if version == VERSION { &HOST } else { std::ptr::null() }
}
