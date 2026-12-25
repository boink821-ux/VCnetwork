//! In the game: finds the script calls that ask about unlock flags, answers
//! yes for the flags the settings name, and logs what was asked.

use std::collections::HashMap;
use std::ffi::c_void;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use modsig::resolve::{Entry, How, Kind};
use windows_sys::Win32::Foundation::HINSTANCE;
use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW, GetModuleHandleW, GetProcAddress};
use windows_sys::core::{s, w};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

use crate::flags::{self, Flag};

/// What a native handler is given.
#[repr(C)]
struct Context {
    args: *mut u64,
    results: *mut u64,
    argc: i32,
    reserved: u32,
}

const COUNT: usize = 28;
/// The calls listened to: (name, id, whether an answer may be faked).
const CALLS: [(&str, u64, bool); COUNT] = [
    ("UNLOCK_IS_UNLOCKED", 0x49fb_f18a_3b49_9f38, true),
    ("UNLOCK_IS_VISIBLE", 0x8a50_f694_7a77_5eb4, true),
    ("UNLOCK_IS_UNLOCK_FLAG_SET", 0xf797_34d9_0e20_3bc7, true),
    // Only listened to: a second lead the story has not brought in yet would
    // have nothing to be made of.
    ("IS_STORY_CHARACTER_UNLOCKED", 0xceb7_9e5c_9bb2_370a, false),
    // Is the story tag there (the chapter it is, what is done)?
    ("HAS_TAG", 0xd0d3_fdb7_0a5f_ee95, false),
    // A piece of content (a mission, a shop, a stranger) by its GUID: is it
    // on, and turn it on or off. Written down, never changed.
    ("CONTENT_IS_ON", 0x4ef4_2d50_2828_5f5f, false),
    ("CONTENT_SET", 0x7467_dc6e_f5a1_6c74, false),
    // The story's choice of a set-up for a place (selector, who, config, 0, force).
    ("SELECTOR_SET", 0xeb25_9a73_6994_46f5, false),
    // These only written down: what tells a bank that is open from one that is not.
    ("SELECTOR_REMOVE", 0xe52e_a7d1_124f_58af, false),
    ("ROBBERY_SITE_STATE", 0x4be4_b429_4a8d_d724, false),
    ("ROBBERY_SITE_INFO", 0x31a6_80b2_3ada_811a, false),
    ("ROBBERY_FLAGS", 0xabad_de9e_489f_cd2a, false),
    ("LOCATION_DEFAULT", 0x33f3_ad9a_608a_c56e, false),
    ("LOCATION_ACTIVE", 0x3348_f633_e248_7727, false),
    ("LOCATION_STATE", 0xad99_f2be_bf0b_1ba8, false),
    ("LOCATION_FLAG", 0x1f24_6a04_bdda_99ae, false),
    ("DOOR_LOCK", 0x1de8_79fd_25af_2169, false),
    ("PLACE_TAG_ADD", 0x415d_c3bf_5915_8479, false),
    ("PLACE_TAG_REMOVE", 0x35aa_1a4e_49e4_3cea, false),
    ("CONTENT_TAG_ADD", 0x5dca_159a_ad62_eeab, false),
    ("SCENARIOS", 0x9154_7732_66da_1224, false),
    ("IPL_ON", 0x8565_1925_a689_83a5, false),
    ("IPL_OFF", 0x4bfe_b469_a5c1_a308, false),
    ("INTERIOR_OFF", 0x26fa_619e_ce2c_18f9, false),
    ("INTERIOR_ACTIVE", 0x7a34_40de_25f0_38b4, false),
    ("TAG_ADD", 0xdb93_7510_9c26_4048, false),
    ("CONTEXT_START", 0xb233_f62a_d149_82a9, false),
    ("CONTEXT_END", 0xbe7d_3217_92eb_ce8b, false),
];

static ORIGINAL: [AtomicUsize; COUNT] = [const { AtomicUsize::new(0) }; COUNT];
static ASKED: [AtomicU64; COUNT] = [const { AtomicU64::new(0) }; COUNT];
static FAKED: AtomicU64 = AtomicU64::new(0);
/// The call that gives a piece of content's name hash; only asked.
const NAME_OF: u64 = 0xfde5_09da_e3d9_6c66;
static NAME_AT: AtomicUsize = AtomicUsize::new(0);
/// The call that takes a tag away.
const TAG_REMOVE: u64 = 0x622c_67ff_3c2b_db16;
static REMOVE_AT: AtomicUsize = AtomicUsize::new(0);
const TAG_ADD: usize = 25;
const CONTEXT_END: usize = 27;
/// What the story itself gives TAG_ADD (the tag, then the rest), as last seen
/// for a tag of its own; the mod's tags are given in the same way.
static TAG_BLOCK: Mutex<Option<[u32; 8]>> = Mutex::new(None);

extern "win64" fn tag_add(context: *mut Context) {
    // SAFETY: the title's own call context; its argument points at the block.
    let at = unsafe {
        let c = &*context;
        if c.args.is_null() || c.argc < 1 { 0 } else { *c.args as usize }
    };
    if crate::title::readable(at, 32) {
        // SAFETY: just checked.
        let block = unsafe { std::ptr::read_unaligned(at as *const [u32; 8]) };
        if block[1..6].contains(&flags::hash("flow"))
            && let Ok(mut b) = TAG_BLOCK.try_lock()
        {
            if b.is_none() {
                log(&format!("a tag as the story gives it: {block:08x?}"));
            }
            *b = Some(block);
        }
    }
    original(TAG_ADD, context);
}
static MISSION_TAGS: OnceLock<Vec<u32>> = OnceLock::new();
/// The groups that are on (flags::GROUPS).
static ON: AtomicU32 = AtomicU32::new(0);
static FLAGS: OnceLock<Vec<Flag>> = OnceLock::new();
static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);
/// Whether everything the game asks is written down too (for finding faults).
static DETAIL: AtomicBool = AtomicBool::new(false);
/// The cash a new account comes with, in dollars.
static CASH: AtomicU32 = AtomicU32::new(flags::START_CASH);

struct Seen {
    /// (call, first argument) -> (the game's answer, the answer given)
    answers: HashMap<(usize, u32), (bool, bool)>,
    /// The other argument of each call, once a known flag was asked with it.
    other: [Option<u64>; COUNT],
    snapshot_at: Option<Instant>,
    snapshot: [Vec<u32>; COUNT],
}
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
/// Whether the mod itself is asking (no second look at its own questions).
static OWN: AtomicU32 = AtomicU32::new(0);
static STARTED: OnceLock<Instant> = OnceLock::new();

fn detail() -> bool {
    DETAIL.load(Ordering::Relaxed)
}

fn log(line: &str) {
    let s = STARTED.get_or_init(Instant::now).elapsed().as_secs_f32();
    if let Ok(mut l) = LOG.try_lock() {
        if let Some(f) = l.as_mut() {
            let _ = writeln!(f, "[{s:9.1}] {line}\r");
        }
    }
}

macro_rules! hook {
    ($name:ident, $i:literal) => {
        extern "win64" fn $name(context: *mut Context) {
            asked($i, context);
        }
    };
}
hook!(is_unlocked, 0);
hook!(is_visible, 1);
hook!(flag_set, 2);
hook!(character, 3);
hook!(has_tag, 4);
hook!(content_is_on, 5);
hook!(content_set, 6);
hook!(selector_set, 7);
extern "win64" fn noted<const I: usize>(context: *mut Context) {
    asked(I, context);
}
const SELECTOR_SET: usize = 7;
const SELECTOR_REMOVE: usize = 8;
const LOCATION_DEFAULT: usize = 12;
const LOCATION_STATE: usize = 14;
const LOCATION_FLAG: usize = 15;
const CONTENT_SET: usize = 6;
const CONTENT_IS_ON: usize = 5;
const HAS_TAG: usize = 4;

/// Calls a native handler of the game's, past this mod's own hook.
///
/// # Safety
/// On a script thread; `at` is a handler (or its trampoline) and `args` are its own.
unsafe fn ask(at: usize, args: &[u64]) -> u64 {
    if at == 0 {
        return 0;
    }
    let mut cells = [0u64; 32];
    cells[..args.len()].copy_from_slice(args);
    let mut results = [0u64; 4];
    let mut c = Context { args: cells.as_mut_ptr(), results: results.as_mut_ptr(), argc: args.len() as i32, reserved: 0 };
    // SAFETY: by contract.
    let f: extern "win64" fn(*mut Context) = unsafe { std::mem::transmute(at) };
    f(&mut c);
    results[0]
}

/// Whether the save loaded is in Chapter 1. On any other nothing is faked.
fn first_chapter() -> bool {
    let tag = ORIGINAL[HAS_TAG].load(Ordering::Acquire);
    // SAFETY: only called on the script thread, from a script's own call or ViceHook's fiber.
    let has = |t: &str| unsafe { ask(tag, &[u64::from(flags::hash(t))]) } & 0xff != 0;
    tag != 0 && has("FlowChapter1") && !has("FlowChapter1Complete")
}

/// Writes down how the game has each bank, shop and fence: its state and its
/// flags (bit 6 on). It only asks.
fn places() {
    if !detail() {
        return;
    }
    let (state, flag) = (ORIGINAL[LOCATION_STATE].load(Ordering::Acquire), ORIGINAL[LOCATION_FLAG].load(Ordering::Acquire));
    if state == 0 || flag == 0 {
        return;
    }
    for (h, name) in flags::places() {
        // SAFETY: on the script thread, with each call's own arguments.
        let (s, f) = unsafe {
            (ask(state, &[u64::from(h)]), (6..32u64).fold(0u32, |b, n| b | u32::from(ask(flag, &[u64::from(h), n]) & 0xff != 0) << n))
        };
        log(&format!("PLACE {h:08x} state {s:x} flags {f:08x} {name}"));
    }
}

/// Opens the content on a Chapter 1 save, a few pieces at a time, once per
/// load (the game shuts it all when it loads). Runs on ViceHook's fiber, twice a second.
struct Opener {
    list: Vec<[u64; 2]>,
    at: usize,
    done: bool,
    quiet: u32,
    /// Chapter 4's orders are given; the later fences are out.
    places: bool,
    fences: bool,
    /// The tags given and taken, once they were.
    tags: Option<(Vec<u32>, Vec<u32>)>,
}

/// Adds a tag as the story does. False: not known how yet, or it did not take.
fn give_tag(tag: u32) -> bool {
    let Some(mut block) = TAG_BLOCK.lock().ok().and_then(|b| *b) else { return false };
    block[0] = tag;
    // SAFETY: on the script thread; the block is the story's own with another tag, and outlives the call.
    unsafe {
        ask(ORIGINAL[TAG_ADD].load(Ordering::Acquire), &[block.as_ptr() as u64]);
        ask(ORIGINAL[HAS_TAG].load(Ordering::Acquire), &[u64::from(tag)]) & 0xff != 0
    }
}

/// Ends the switches Chapter 1 holds on: BuckMe's ATM finder, ATMs and RydeMe
/// say "service unavailable" while they are.
fn end_early_contexts() {
    for c in flags::early_contexts() {
        // SAFETY: on the script thread; ending a context that is not on does nothing.
        unsafe { ask(ORIGINAL[CONTEXT_END].load(Ordering::Acquire), &[u64::from(c)]) };
    }
}

fn take_tag(tag: u32) -> bool {
    // SAFETY: on the script thread, with the call's own argument.
    unsafe {
        ask(REMOVE_AT.load(Ordering::Acquire), &[u64::from(tag)]);
        ask(ORIGINAL[HAS_TAG].load(Ordering::Acquire), &[u64::from(tag)]) & 0xff == 0
    }
}

impl Opener {
    /// Gives a Chapter 1 save the later tags and takes its own early ones, or puts both back.
    fn tags(&mut self, on: bool) {
        // SAFETY: on the script thread, with the call's own argument.
        let has = |t: u32| unsafe { ask(ORIGINAL[HAS_TAG].load(Ordering::Acquire), &[u64::from(t)]) } & 0xff != 0;
        if on && self.tags.is_none() {
            if TAG_BLOCK.lock().map_or(true, |b| b.is_none()) || REMOVE_AT.load(Ordering::Acquire) == 0 {
                return;
            }
            let later = ["FlowChapter2Complete", "FlowChapter3Complete", "FlowChapter4Complete", flags::HOME_TAG].map(flags::hash);
            let want: Vec<u32> = later.into_iter().chain(flags::mission_tags()).filter(|t| !has(*t)).collect();
            let given: Vec<u32> = want.iter().copied().filter(|t| give_tag(*t)).collect();
            let there: Vec<u32> = flags::EARLY_TAGS.into_iter().filter(|t| has(*t)).collect();
            let taken: Vec<u32> = there.iter().copied().filter(|t| take_tag(*t)).collect();
            end_early_contexts();
            log(&format!("tags: {} of {} given, {} of {} early ones taken: {taken:08x?}", given.len(), want.len(), taken.len(), there.len()));
            self.tags = Some((given, taken));
        } else if !on && let Some((given, taken)) = self.tags.take() {
            let back = given.into_iter().filter(|t| take_tag(*t)).count();
            let again = taken.into_iter().filter(|t| give_tag(*t)).count();
            log(&format!("tags: {back} taken back, {again} early ones given again"));
        }
    }

    fn step(&mut self) {
        let of = |i: usize| ORIGINAL[i].load(Ordering::Acquire);
        let (is_on, set) = (of(CONTENT_IS_ON), of(CONTENT_SET));
        if is_on == 0 || set == 0 {
            return;
        }
        // SAFETY: on the script thread, with each call's own arguments.
        let on = |g: &[u64; 2]| unsafe { ask(is_on, &[g[0], g[1]]) } & 0xff != 0;
        let bits = ON.load(Ordering::Relaxed);
        let first = first_chapter();
        if !first {
            (self.places, self.fences, self.tags) = (false, false, None);
        } else {
            self.tags(bits & flags::REAL_TAGS != 0);
            let on = bits & flags::OPEN_PLACES != 0;
            if on != self.places {
                for (who, place, order) in crate::later::LATER_ORDERS {
                    let (who, place) = (u64::from(who), u64::from(place));
                    // SAFETY: as above; the calls the story itself makes to give and end an order.
                    unsafe {
                        if on {
                            ask(of(SELECTOR_SET), &[who, place, u64::from(order), 0, 1, 0, 0, 0]);
                        } else {
                            ask(of(SELECTOR_REMOVE), &[who, place, 1]);
                        }
                    }
                }
                for (who, place, order) in crate::later::EARLY_ORDERS {
                    let (who, place) = (u64::from(who), u64::from(place));
                    // SAFETY: as above.
                    unsafe {
                        if on {
                            ask(of(SELECTOR_REMOVE), &[who, place, 1]);
                        } else {
                            ask(of(SELECTOR_SET), &[who, place, u64::from(order), 0, 1, 0, 0, 0]);
                        }
                    }
                }
                self.places = on;
                log(if on { "places: the orders of Chapter 4 are given" } else { "places: the orders of Chapter 4 are taken back" });
            }
            if !self.fences && bits & flags::FENCES != 0 {
                for place in crate::later::OUT_PLACES {
                    // SAFETY: as above; how the story brings a place out.
                    unsafe { ask(of(LOCATION_DEFAULT), &[u64::from(place), crate::later::state(place)]) };
                }
                self.fences = true;
                log("fences: the later fences and the gangs' places are out");
                places();
            }
        }
        let wanted = bits & flags::OPEN_CONTENT != 0;
        if !wanted || !first {
            (self.at, self.done, self.quiet) = (0, false, 0);
            return;
        }
        self.quiet += 1;
        if self.done {
            // Loaded again: nearly all of it is shut.
            if self.quiet % 20 == 0 && self.list.iter().filter(|g| on(g)).count() < self.list.len() / 4 {
                log("the save was loaded again: opening once more");
                (self.at, self.done, self.quiet) = (0, false, 0);
                (self.places, self.fences, self.tags) = (false, false, None);
            }
            return;
        }
        // From a second after the load, before the map is looked at.
        if self.quiet < 2 {
            return;
        }
        for g in self.list.iter().skip(self.at).take(60) {
            // SAFETY: as above.
            let name = unsafe { ask(NAME_AT.load(Ordering::Acquire), &[g[0], g[1]]) } as u32;
            let was = on(g);
            if !was {
                // SAFETY: as above; the call the story itself makes.
                unsafe { ask(set, &[g[0], g[1], 1]) };
            }
            let guid: String = g[0].to_le_bytes().iter().chain(&g[1].to_le_bytes()).map(|b| format!("{b:02x}")).collect();
            if detail() {
                log(&format!("OPEN {guid} name {name:08x}: {} -> {}", u8::from(was), u8::from(on(g))));
            }
        }
        self.at += 60;
        if self.at >= self.list.len() {
            self.done = true;
            self.quiet = 0;
            log(&format!("opened: {} of {} are on now", self.list.iter().filter(|g| on(g)).count(), self.list.len()));
        }
    }
}

fn original(i: usize, context: *mut Context) {
    // SAFETY: the handler as it was (the detour's trampoline), set before the
    // hook can be reached.
    let f: extern "win64" fn(*mut Context) = unsafe { std::mem::transmute(ORIGINAL[i].load(Ordering::Acquire)) };
    f(context);
}

/// A content call written down, each different one once.
fn content(i: usize, context: *mut Context) {
    static TOLD: Mutex<Option<std::collections::HashSet<(usize, [u64; 4])>>> = Mutex::new(None);
    let mut a = [0u64; 5];
    // SAFETY: the title's own call context, live for this call.
    unsafe {
        let c = &*context;
        if !c.args.is_null() {
            for (n, cell) in a.iter_mut().enumerate().take(c.argc.clamp(0, 5) as usize) {
                *cell = *c.args.add(n);
            }
        }
    }
    original(i, context);
    ASKED[i].fetch_add(1, Ordering::Relaxed);
    if !detail() {
        return;
    }
    // SAFETY: as above; only the question has an answer.
    let answer = unsafe {
        let r = (*context).results;
        if (i == CONTENT_IS_ON || i > SELECTOR_REMOVE) && !r.is_null() { *r & 0xff } else { 0 }
    };
    if let Ok(mut told) = TOLD.try_lock() {
        let told = told.get_or_insert_default();
        if i >= SELECTOR_SET {
            // Pointers and leftovers in the high halves would make every call a new one.
            for cell in &mut a {
                *cell = u64::from(*cell as u32);
            }
            if i == 10 || i == 11 {
                a[1] = 0;
            }
        }
        if told.len() < 12_000 && told.insert((i, [a[0], a[1], a[2] ^ a[4] << 32, answer])) {
            if i >= SELECTOR_SET {
                log(&format!("NOTE {} {:08x} {:08x} {:08x} {:x} {:x}: {answer}", CALLS[i].0, a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32, a[4] as u32));
                return;
            }
            // The GUID's 16 bytes as the game's files have them.
            let guid: String = a[0].to_le_bytes().iter().chain(&a[1].to_le_bytes()).map(|b| format!("{b:02x}")).collect();
            log(&format!("{} {guid} {:x}{}", CALLS[i].0, a[2], if i == CONTENT_IS_ON { format!(": {answer}") } else { String::new() }));
        }
    }
}

fn asked(i: usize, context: *mut Context) {
    if i >= CONTENT_IS_ON {
        return content(i, context);
    }
    // SAFETY: the title's own call context, live for this call.
    let (key, other) = unsafe {
        let c = &*context;
        if c.args.is_null() || c.argc < 1 { (0, 0) } else { (*c.args as u32, if c.argc > 1 { *c.args.add(1) } else { 0 }) }
    };
    original(i, context);
    // SAFETY: as above.
    let results = unsafe { (*context).results };
    if results.is_null() || OWN.load(Ordering::Relaxed) != 0 {
        return;
    }
    ASKED[i].fetch_add(1, Ordering::Relaxed);
    // SAFETY: a bool's answer is in the first result cell.
    let real = unsafe { *results } & 0xff != 0;
    let tag = if i == HAS_TAG { flags::tag(key) } else { None };
    let flag = if i == HAS_TAG { None } else { FLAGS.get().and_then(|f| flags::find(f, key)) };
    let mission = i == HAS_TAG && ON.load(Ordering::Relaxed) & flags::MISSION_TAGS_ON != 0 && MISSION_TAGS.get().is_some_and(|t| t.contains(&key));
    // Guns: only whether they may be bought (0, 2), not whether a store shows them (1).
    let fake = !real && mission || !real && tag.is_some_and(|t| flags::fakes_tag(t, ON.load(Ordering::Relaxed))) || !real && CALLS[i].2 && flag.is_some_and(|f| f.bit & ON.load(Ordering::Relaxed) != 0 && (f.bit != flags::GUNS_ON || i != 1));
    let bits = ON.load(Ordering::Relaxed);
    let tool = !real && i < 3 && bits & flags::TOOLS_ON != 0 && flags::TOOLS.contains(&key);
    // The tags only Chapter 1 holds are not there, when a script asks.
    if real && i == HAS_TAG && bits & flags::REAL_TAGS != 0 && flags::EARLY_TAGS.contains(&key) && first_chapter() {
        // SAFETY: as above.
        unsafe { *results = 0 };
        FAKED.fetch_add(1, Ordering::Relaxed);
    }
    let fake = (fake || tool) && first_chapter();
    if fake {
        // SAFETY: as above.
        unsafe { *results = 1 };
        FAKED.fetch_add(1, Ordering::Relaxed);
    }
    if !detail() {
        return;
    }
    let Ok(mut guard) = SEEN.try_lock() else { return };
    let Some(seen) = guard.as_mut() else { return };
    if flag.is_some() {
        seen.other[i] = Some(other);
    }
    let now = (real, real || fake);
    if seen.answers.len() < 6000 && seen.answers.insert((i, key), now) != Some(now) {
        let name = tag.or(flag.map(|f| f.name)).map_or_else(|| format!("{key:08x}"), str::to_owned);
        log(&format!("asked: {} {name} ({other:x}): the game says {}{}", CALLS[i].0, if real { "yes" } else { "no" }, if fake { ", told YES" } else { "" }));
    }
    if seen.snapshot_at.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
        seen.snapshot_at = Some(Instant::now());
        snapshot(seen);
    }
}

/// Which known flags are really set in this save, asked the way the game
/// asked; logged when it changes. It only asks.
fn snapshot(seen: &mut Seen) {
    let Some(flags) = FLAGS.get() else { return };
    OWN.store(1, Ordering::Relaxed);
    for i in 0..3 {
        let Some(other) = seen.other[i] else { continue };
        let set: Vec<u32> = flags
            .iter()
            .filter(|f| {
                let mut args = [0u64; 32];
                (args[0], args[1]) = (u64::from(f.hash), other);
                let mut results = [0u64; COUNT];
                let mut c = Context { args: args.as_mut_ptr(), results: results.as_mut_ptr(), argc: 2, reserved: 0 };
                original(i, &mut c);
                results[0] & 0xff != 0
            })
            .map(|f| f.hash)
            .collect();
        if set != seen.snapshot[i] {
            let name = |h: &u32| flags::find(flags, *h).map_or("", |f| f.name);
            let new: Vec<&str> = set.iter().filter(|h| !seen.snapshot[i].contains(h)).map(name).collect();
            let gone: Vec<&str> = seen.snapshot[i].iter().filter(|h| !set.contains(h)).map(name).collect();
            log(&format!("really set in this save by {}: {} of {}; new: {}; gone: {}", CALLS[i].0, set.len(), flags.len(), new.join(" "), gone.join(" ")));
            seen.snapshot[i] = set;
        }
    }
    OWN.store(0, Ordering::Relaxed);
}

/// ViceHook's story functions (its plugin interface, MIT).
struct Vice {
    wait: unsafe extern "C" fn(u32),
    state: unsafe extern "C" fn(*mut VhFlow) -> i32,
    active: unsafe extern "C" fn(*mut u32, i32) -> i32,
    set_running: unsafe extern "C" fn(i32) -> i32,
    run: Option<unsafe extern "C" fn(*const u8, *mut u8, i32) -> i32>,
    apps: Option<unsafe extern "C" fn(*mut u32, i32) -> i32>,
    watch: Option<unsafe extern "C" fn(u64, Watcher) -> i32>,
    call: Option<crate::phone::Call>,
    natives: Option<crate::bank::Natives>,
    money: Option<unsafe extern "C" fn(i32, i64) -> i32>,
}
type Watcher = extern "C" fn(u64, *const u64, i32, *const u64);
/// The game's image, once its calls were found in it.
static BASE: AtomicUsize = AtomicUsize::new(0);
/// Whether the four later apps belong on the phone now.
pub fn phone_wanted() -> bool {
    ON.load(Ordering::Relaxed) & flags::PHONE_APPS != 0 && CHAPTER_ONE.load(Ordering::Relaxed)
}
static CHAPTER_ONE: AtomicBool = AtomicBool::new(false);

static VICE: OnceLock<Vice> = OnceLock::new();

/// ViceHook's VhFlow.
#[repr(C)]
#[derive(Default)]
struct VhFlow {
    running: i32,
    ticking: i32,
    busy: i32,
    active_nodes: i32,
}

/// Has ViceHook call `script` on its script fiber.
fn join_vicehook(module: usize) {
    // SAFETY: names end in NUL; the functions have the types ViceHook's
    // header gives them, and ViceHook stays loaded.
    unsafe {
        let vh = GetModuleHandleW(w!("ViceHook.dll"));
        if vh.is_null() {
            log("ViceHook.dll is not there: the story cannot be held, Lucia will call");
            return;
        }
        let (Some(register), Some(wait), Some(state), Some(active), Some(set)) = (
            GetProcAddress(vh, s!("scriptRegister")),
            GetProcAddress(vh, s!("scriptWait")),
            GetProcAddress(vh, s!("getFlowState")),
            GetProcAddress(vh, s!("getFlowActiveNodes")),
            GetProcAddress(vh, s!("setFlowRunning")),
        ) else {
            log("this ViceHook is too old to hold the story: Lucia will call");
            return;
        };
        let _ = VICE.set(Vice {
            wait: std::mem::transmute::<_, unsafe extern "C" fn(u32)>(wait),
            state: std::mem::transmute::<_, unsafe extern "C" fn(*mut VhFlow) -> i32>(state),
            active: std::mem::transmute::<_, unsafe extern "C" fn(*mut u32, i32) -> i32>(active),
            set_running: std::mem::transmute::<_, unsafe extern "C" fn(i32) -> i32>(set),
            run: GetProcAddress(vh, s!("flowRun")).map(|f| std::mem::transmute::<_, unsafe extern "C" fn(*const u8, *mut u8, i32) -> i32>(f)),
            apps: GetProcAddress(vh, s!("phoneHomeApps")).map(|f| std::mem::transmute::<_, unsafe extern "C" fn(*mut u32, i32) -> i32>(f)),
            watch: GetProcAddress(vh, s!("nativeWatch")).map(|f| std::mem::transmute::<_, unsafe extern "C" fn(u64, Watcher) -> i32>(f)),
            call: GetProcAddress(vh, s!("scriptFunctionCall")).map(|f| std::mem::transmute::<_, crate::phone::Call>(f)),
            money: GetProcAddress(vh, s!("moneyAdd")).map(|f| std::mem::transmute::<_, unsafe extern "C" fn(i32, i64) -> i32>(f)),
            natives: match (GetProcAddress(vh, s!("nativeInit")), GetProcAddress(vh, s!("nativePush64")), GetProcAddress(vh, s!("nativeCall"))) {
                (Some(init), Some(push), Some(call)) => Some(crate::bank::Natives {
                    init: std::mem::transmute::<_, unsafe extern "C" fn(u64)>(init),
                    push: std::mem::transmute::<_, unsafe extern "C" fn(u64)>(push),
                    call: std::mem::transmute::<_, unsafe extern "C" fn() -> *mut u64>(call),
                }),
                _ => None,
            },
        });
        let register: unsafe extern "C" fn(*mut c_void, extern "C" fn()) = std::mem::transmute(register);
        register(module as *mut c_void, script);
        log("the story can be held (ViceHook)");
    }
}

/// On ViceHook's script fiber: twice a second, is it time to hold the story?
extern "C" fn script() {
    let Some(v) = VICE.get() else { return };
    let mut nodes = vec![0u32; 8192];
    let mut held = false;
    let mut last = String::new();
    // The open steps as last written down, and since when they are the same.
    let mut kept: Vec<u32> = Vec::new();
    let mut before: Vec<u32> = Vec::new();
    let mut same = 0;
    let mut phone: Vec<u32> = Vec::new();
    let mut watching = false;
    let mut phone_off = false;
    let mut bank_done = false;
    let (mut looked, mut switched) = (0u32, false);
    let mut phone_told = String::new();
    let mut opener = Opener { list: flags::content(), at: 0, done: false, quiet: 0, places: false, fences: false, tags: None };
    loop {
        // SAFETY: on the script fiber, as ViceHook asks.
        unsafe { (v.wait)(500) };
        let mut f = VhFlow::default();
        // SAFETY: as above; the struct is ViceHook's.
        if unsafe { (v.state)(&mut f) } == 0 {
            continue;
        }
        // SAFETY: as above, with our buffer's length.
        let n = unsafe { (v.active)(nodes.as_mut_ptr(), nodes.len() as i32) }.clamp(0, nodes.len() as i32) as usize;
        let story = flags::story(&nodes[..n]);
        let wanted = ON.load(Ordering::Relaxed) & flags::KEEP_LUCIA != 0;
        let line = format!("story: {story:?}, running {}, ticking {}, busy {}, {n} steps open", f.running, f.ticking, f.busy);
        let short = format!("{story:?} {} {}", f.running, f.ticking);
        if short != last {
            log(&line);
            last = short;
        }
        if f.busy != 0 || n == 0 {
            continue;
        }
        opener.step();
        CHAPTER_ONE.store(first_chapter(), Ordering::Relaxed);
        if !watching {
            watching = true;
            let base = BASE.load(Ordering::Acquire);
            let ready = base != 0;
            // SAFETY: on the script fiber; the watchers have ViceHook's shape.
            let both = ready && v.watch.is_some_and(|w| unsafe { w(crate::phone::CLEARED, crate::phone::emptied) != 0 && w(crate::phone::TEXT, crate::phone::text) != 0 });
            log(&format!("PHONE apps: {}", if both { "ready" } else if ready { "ViceHook would not watch" } else { "this game build is another one" }));
        }
        // The phone was opened: its later apps, the way the story turns them on.
        if !phone_off
            && watching
            && BASE.load(Ordering::Acquire) != 0
            && phone_wanted()
            && let Some(call) = v.call
            // SAFETY: on the script fiber, with ViceHook's function.
            && let Some(done) = unsafe { crate::phone::unlock(BASE.load(Ordering::Acquire), call) }
        {
            match done {
                Ok(told) if told == phone_told && !told.contains("turned on") => {}
                Ok(told) => {
                    // Something was off again: another save was loaded.
                    bank_done &= !told.contains("turned on");
                    log(&format!("PHONE {told}"));
                    phone_told = told;
                }
                // Not tried again: ViceHook refuses calls after one that failed.
                Err(e) => {
                    log(&format!("PHONE apps not turned on: {e}"));
                    phone_off = true;
                }
            }
        }
        // The account behind BuckMe, once a load, after the phone was opened.
        let script = crate::phone::PHONE.load(Ordering::Acquire);
        if script != 0
            && !bank_done
            && phone_wanted()
            && f.running == 1
            && f.ticking != 0
            && let Some(natives) = &v.natives
        {
            // SAFETY: on the script fiber, with ViceHook's functions.
            let (done, told) = unsafe { crate::bank::open(BASE.load(Ordering::Acquire), natives, script) };
            bank_done = done;
            if done {
                log(&format!("BANK {told}"));
                // Something to start with, in the pocket: with the account, so once a save.
                if told.contains("gave")
                    && let Some(money) = v.money
                {
                    let cash = i64::from(CASH.load(Ordering::Relaxed));
                    // SAFETY: on the script fiber; 0 is the wallet.
                    let paid = cash > 0 && unsafe { money(0, cash) } != 0;
                    log(&format!("BANK ${cash} to start with: {}", if paid { "paid" } else { "not paid" }));
                }
            }
        }
        // The steps that hold BuckMe and the like off are told to leave: they
        // have no exit of their own, so no later step begins (event kind 0, port 0).
        // Feng Shui goes the same way, before it can be played.
        let on = ON.load(Ordering::Relaxed);
        if f.running == 1 && f.ticking != 0 && first_chapter() {
            let phone = flags::CONTEXT_STEPS.iter().filter(|_| on & flags::PHONE_APPS != 0);
            let cal = flags::FENG_SHUI_STEPS.iter().filter(|_| on & flags::NO_FENG_SHUI != 0);
            for step in phone.chain(cal).filter(|s| nodes[..n].contains(s)) {
                if let Some(run) = v.run {
                    let line = std::ffi::CString::new(format!("post {step:08X} 0 0")).unwrap_or_default();
                    let mut text = vec![0u8; 2048];
                    // SAFETY: on the script fiber; a line that ends in NUL and our buffer with its size.
                    unsafe { run(line.as_ptr().cast(), text.as_mut_ptr(), text.len() as i32) };
                    let end = text.iter().position(|b| *b == 0).unwrap_or(0);
                    log(&format!("step {step:08X} told to leave: {}", String::from_utf8_lossy(&text[..end]).replace('\n', " ")));
                }
            }
        }
        // In a new game those steps begin in the very moment the tags are given and
        // put their switches on after they were ended, with no step left to end them:
        // so they are ended again every two seconds, outside missions.
        looked = looked.wrapping_add(1);
        if looked % 4 == 0 && f.running == 1 && f.ticking != 0 && on & flags::PHONE_APPS != 0 && first_chapter() && !flags::CONTEXT_STEPS.iter().any(|s| nodes[..n].contains(s)) {
            end_early_contexts();
            if !switched {
                switched = true;
                log("ATMs and RydeMe: the switches that keep them off are ended, and kept off");
            }
        }
        // What is on the phone, for the log.
        if detail() && let Some(apps) = v.apps {
            let mut ids = [0u32; 64];
            // SAFETY: our buffer with its length.
            let count = unsafe { apps(ids.as_mut_ptr(), 64) }.clamp(0, 64) as usize;
            if count > 0 && ids[..count] != phone[..] {
                phone = ids[..count].to_vec();
                log(&format!("PHONE {count} apps: {phone:08x?}"));
            }
        }
        // The open steps, sorted, once they stand still for two seconds: all
        // of them after a load, then what came and went.
        let mut now: Vec<u32> = nodes[..n].to_vec();
        now.sort_unstable();
        same = if !detail() { 0 } else if now == before { same + 1 } else { 0 };
        if same == 4 && now != kept {
            let hex = |v: &[u32]| v.iter().map(|n| format!("{n:08X}")).collect::<Vec<_>>().join(" ");
            let new: Vec<u32> = now.iter().copied().filter(|n| kept.binary_search(n).is_err()).collect();
            let gone: Vec<u32> = kept.iter().copied().filter(|n| now.binary_search(n).is_err()).collect();
            if kept.is_empty() || new.len() + gone.len() > 150 {
                places();
                log(&format!("STEPS open, all {n}: {}", hex(&now)));
                if let Some(run) = v.run {
                    let mut text = vec![0u8; 1 << 17];
                    // SAFETY: on the script fiber; a line that ends in NUL and our buffer with its size.
                    unsafe { run(c"finished 9000".as_ptr().cast(), text.as_mut_ptr(), text.len() as i32) };
                    let end = text.iter().position(|b| *b == 0).unwrap_or(0);
                    log(&format!("STEPS finished: {}", String::from_utf8_lossy(&text[..end]).replace('\n', " ")));
                }
            } else {
                log(&format!("STEPS new: {}; gone: {}", hex(&new), hex(&gone)));
            }
            kept.clone_from(&now);
        }
        before = now;
        if wanted && story == flags::Story::Hold && f.running == 1 && f.ticking != 0 {
            // SAFETY: as above.
            held = unsafe { (v.set_running)(0) } != 0;
            log(if held { "Lucia waits: the story is held after Feng Shui" } else { "the story could not be held (see ViceHook.log)" });
            if !held {
                // SAFETY: as above.
                unsafe { (v.wait)(5000) };
            }
        } else if held && !wanted && f.running == 0 {
            // SAFETY: as above.
            let on = unsafe { (v.set_running)(1) } != 0;
            log(if on { "the story goes on" } else { "the story could not be started again: load the save again" });
            held = false;
        }
    }
}

fn module_path(module: usize) -> Option<PathBuf> {
    let mut b = [0u16; 1024];
    // SAFETY: our buffer and its length.
    let n = unsafe { GetModuleFileNameW(module as *mut c_void, b.as_mut_ptr(), b.len() as u32) } as usize;
    (n > 0 && n < b.len()).then(|| PathBuf::from(String::from_utf16_lossy(&b[..n])))
}

fn install(base: usize) -> Result<(), String> {
    // SAFETY: the title's mapped image.
    let mapped = unsafe { modsig::Image::from_mapped(base as *const u8) }.map_err(|e| e.to_string())?;
    // The file has the code as it was before any mod changed it.
    let bytes = module_path(base).and_then(|p| std::fs::read(p).ok());
    let file = bytes.as_deref().and_then(|b| modsig::Image::from_file(b).ok()).filter(|i| i.timestamp == mapped.timestamp && i.size_of_image == mapped.size_of_image);
    let image = file.as_ref().unwrap_or(&mapped);
    let mut entries: Vec<Entry> = CALLS.iter().enumerate().map(|(i, c)| Entry { name: c.0, legacy: i as u32, group: "", kind: Kind::Native, how: How::Native(c.1) }).collect();
    entries.push(Entry { name: "TAG_REMOVE", legacy: 98, group: "", kind: Kind::Native, how: How::Native(TAG_REMOVE) });
    entries.push(Entry { name: "NAME_OF", legacy: 99, group: "", kind: Kind::Native, how: How::Native(NAME_OF) });
    let report = modsig::resolve(image, &entries);
    if let Some(Ok(rva)) = report.entries.last().map(|r| r.result.as_ref()) {
        NAME_AT.store(base + *rva as usize, Ordering::Release);
    }
    if let Some(Ok(rva)) = report.entries.get(CALLS.len()).map(|r| r.result.as_ref()) {
        REMOVE_AT.store(base + *rva as usize, Ordering::Release);
    }
    log(&format!("game build {:#x}, {} script calls found", report.timestamp, report.handlers));
    let hooks: [extern "win64" fn(*mut Context); COUNT] = [is_unlocked, is_visible, flag_set, character, has_tag, content_is_on, content_set, selector_set,
        noted::<8>, noted::<9>, noted::<10>, noted::<11>, noted::<12>, noted::<13>, noted::<14>, noted::<15>, noted::<16>,
        noted::<17>, noted::<18>, noted::<19>, noted::<20>, noted::<21>, noted::<22>, noted::<23>, noted::<24>,
        tag_add, noted::<26>, noted::<27>];
    let mut done = 0;
    for (i, r) in report.entries.iter().enumerate().take(CALLS.len()) {
        match &r.result {
            Ok(rva) => {
                let at = base + *rva as usize;
                // SAFETY: a native handler's start; the hook has its signature.
                match unsafe { larp_loader::detour_found(at, at + 0x60, hooks[i] as usize, &ORIGINAL[i]) } {
                    Ok(()) => {
                        done += 1;
                        log(&format!("listening to {} at game+{rva:#x}", CALLS[i].0));
                    }
                    Err(e) => log(&format!("{}: not listened to: {e:?}", CALLS[i].0)),
                }
            }
            Err(m) => log(&format!("{}: {m}", CALLS[i].0)),
        }
    }
    if report.timestamp == crate::phone::BUILD {
        BASE.store(base, Ordering::Release);
    }
    if done == 0 { Err("none of the calls could be used".into()) } else { Ok(()) }
}

/// The settings file, made if it is not there; true when they changed.
fn settings(ini: &Path) -> bool {
    let text = std::fs::read_to_string(ini).unwrap_or_else(|_| {
        let t = flags::default_file();
        let _ = std::fs::write(ini, &t);
        t
    });
    let bits = flags::read(&text);
    CASH.store(flags::number(&text, "start_cash").map_or(flags::START_CASH, |n| n.min(1_000_000)), Ordering::Relaxed);
    DETAIL.store(flags::number(&text, "detail_log").is_some_and(|n| n != 0), Ordering::Relaxed);
    ON.swap(bits, Ordering::Relaxed) != bits
}

fn told() -> String {
    let bits = ON.load(Ordering::Relaxed);
    if bits == 0 {
        return "off: the game gets its own answers".into();
    }
    let names: Vec<&str> = flags::GROUPS.iter().enumerate().filter(|(i, _)| bits >> i & 1 != 0).map(|(_, g)| g.0).collect();
    format!("on: {}; Lucia {}", names.join(", "), if bits & flags::KEEP_LUCIA != 0 { "is kept waiting" } else { "comes out as usual" })
}

fn run(module: usize) {
    let dll = module_path(module).unwrap_or_else(|| PathBuf::from("Chapter1Forever.dll"));
    if let Ok(mut l) = LOG.lock() {
        // The last run's log is kept beside the new one.
        let _ = std::fs::rename(dll.with_extension("log"), dll.with_extension("last.log"));
        *l = std::fs::File::create(dll.with_extension("log")).ok();
    }
    log(&format!("Chapter 1 Forever {}", env!("CARGO_PKG_VERSION")));
    let _ = FLAGS.set(flags::all());
    let _ = MISSION_TAGS.set(flags::mission_tags());
    *SEEN.lock().unwrap() = Some(Seen { answers: HashMap::new(), other: [None; COUNT], snapshot_at: None, snapshot: Default::default() });
    let ini = dll.with_extension("ini");
    settings(&ini);
    log(&told());
    let base = loop {
        if let Some(b) = crate::title::find() {
            break b;
        }
        if STARTED.get_or_init(Instant::now).elapsed() > Duration::from_secs(600) {
            log("the game did not show up: off");
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    // A patch stops the game's other threads for a moment. VC Network patches
    // in the first seconds and again as the world begins (a minute in): two
    // mods stopping each other's threads would both stand still.
    std::thread::sleep(Duration::from_secs(12));
    // The test builds had another name. Both at once would do everything twice.
    // SAFETY: only asks whether a module of that name is loaded.
    if !unsafe { GetModuleHandleW(w!("FakeChapter5.dll")) }.is_null() {
        log("off: FakeChapter5.dll, the old name of this mod, is in the mods folder too. Take it out");
        return;
    }
    if let Err(e) = install(base) {
        log(&format!("nothing is unlocked: {e}"));
    }
    join_vicehook(module);
    let mut last = String::new();
    for n in 1u64.. {
        std::thread::sleep(Duration::from_secs(3));
        if settings(&ini) {
            log(&format!("settings changed; {}", told()));
        }
        if detail() && n % 20 == 0 {
            let counts: Vec<String> = CALLS.iter().zip(&ASKED).map(|(c, a)| format!("{} {}", c.0, a.load(Ordering::Relaxed))).collect();
            let line = format!("asked so far: {}; told yes {} times", counts.join(", "), FAKED.load(Ordering::Relaxed));
            if line != last {
                log(&line);
                last = line;
            }
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        // SAFETY: our own module handle.
        unsafe { DisableThreadLibraryCalls(module) };
        let module = module as usize;
        let _ = std::thread::Builder::new().name("chapter1forever".into()).spawn(move || run(module));
    }
    1
}
