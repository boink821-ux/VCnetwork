//! The mod's state per story save (merge of 2026-12-11): ONE store and ONE
//! writer for the businesses (business.rs) and the drug empire
//! (shopempire.rs). The save itself is never touched: beside the save
//! folder (`<data>\7952987A\larp-mod\`, never inside a provider folder,
//! which xgamesave would take for a container) each story save container
//! has one small text file, `state-<container>.txt`, written each time the
//! title commits that container (`xgamesave::on_write`, on the title's
//! saving thread) and read when the title reads a container whole (a load,
//! `xgamesave::last_load`). Loading an older save brings back that save's
//! state; another slot has its own file.
//!
//! The mods-folder DLL writes under phonemod-saves. A slot missing there
//! can start from the built-in mod's state and parking lot. Both files
//! come from one folder. The built-in files are only read. The title's
//! next save writes the state in play to the DLL folder as usual.
//!
//! THE SAVE'S OWN MONEY PICKS THE STATE (version 3). The title takes its
//! snapshot a moment before it commits, so a purchase or sale of the mod's
//! made in between is in the mod's state at the commit but its money is not
//! in the save (or the other way). The mod therefore samples (the cash total
//! of the inventory, the owners' lines) whenever no money request is out
//! (after each one that ends, and once a second), and at the commit writes
//! the state now plus the states of the last minute, each with its cash
//! total. At a load the inventory's cash total is read and the state with
//! the same total is taken (the newest such; the state now when it
//! matches). Each of the mod's money actions moves the total by its own
//! amount, so the state taken is the one the save's money belongs to,
//! whichever side of the snapshot the action fell. No match (the player's
//! own money moved in that moment too): the state now, with a warning.
//!
//! The file: a version line, the container and version it was written with,
//! `cash <total>` (the state's), then one line per thing, tagged by its owner
//! (`b` a business, `e` the empire), `tag name value ...`; `#` starts a
//! comment. Then the earlier states: `alt <k> cash <total> age <ms>` and
//! their lines prefixed `@<k> `. Each owner takes only its own tag and
//! ignores names it does not know; other lines are kept out of the way.
//! Written to a temporary file, then renamed over the old one. Versions 1
//! (`business-<container>.txt`) and 2 are read (the state now only).
//!
//! `clock <seconds>` is the title's date the state goes with. Deleting a
//! character, or the game, leaves these files; a new game then writes to the
//! same slot, and would have the last one's businesses, paid up to a date of
//! that game's: owned, and never any takings. So a state dated more than a
//! day after the world it is read into is another playthrough's: nothing is
//! owned, and the old file is kept as `old-state-<container>.txt`. A new game
//! begun without leaving the title is known the same way, by its date going
//! back and its money being another's, with no save read.
//!
//! When the state of a save is not read yet (the title saving before the
//! world), nothing is written (the file of the last mod save stays).

use crate::modaddr::Addr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::Instant;

use larp_hle::modules::xgamesave::{self, SaveSeen};

const VERSION: u32 = 3;
const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
/// Earlier states kept for a commit: this old at most, this many at most.
const KEEP_MS: u128 = 60_000;
const KEEP: usize = 40;

/// The state of the save in play has been read (or there is no save).
static READY: AtomicBool = AtomicBool::new(false);
// The title saves on another thread. Post the warning from a game tick.
static WRITE_FAILED: AtomicBool = AtomicBool::new(false);
/// Counts the loads applied (each owner restores once per new value).
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Held while a load is applied and while a save is written, so a save
/// never sees half of a load. Taken BEFORE an owner's own lock, never after.
static WRITE: Mutex<()> = Mutex::new(());

/// The title's date as last read, in seconds; 0 not yet.
static CLOCK: AtomicI64 = AtomicI64::new(0);
const DAY: i64 = 86_400;
/// How long a date must stay too early before it is believed: the world's
/// clock may be set a moment after the player is there.
const DOUBT_SECS: u64 = 15;

struct Store {
    /// The date and cash of the game in play, while they go on as they should.
    before: Option<(i64, i64)>,
    /// Since when the date has been too early.
    doubt: Option<Instant>,
    /// Loads seen (xgamesave), when a new one was noticed in the world, and
    /// the player's ped then.
    loads: u64,
    noticed: Option<Instant>,
    ped: [u64; 2],
    /// The container whose state is in play, and its version when read.
    container: Option<String>,
    version: u64,
}

static STORE: Mutex<Store> = Mutex::new(Store { before: None, doubt: None, loads: 0, noticed: None, ped: [0; 2], container: None, version: 0 });
static NEXT_MS: AtomicU64 = AtomicU64::new(0);

/// A sampled state: when, the inventory's cash total, the owners' lines.
#[derive(Clone)]
struct Point {
    at: Instant,
    cash: i64,
    lines: Vec<String>,
}

/// The states sampled since the last load (a leaf lock: taken last).
static POINTS: Mutex<Vec<Point>> = Mutex::new(Vec::new());
static SAMPLE_NEXT: AtomicU64 = AtomicU64::new(0);
static SAMPLE_ENDED: AtomicU64 = AtomicU64::new(u64::MAX);

/// The home clock has just jumped. Check the new date on the next idle
/// inventory sample, before the bed requests a native save. The normal
/// save guard, BuckMe readback and paid-through dates still apply.
pub(crate) fn woke_up() {
    SAMPLE_NEXT.store(0, Ordering::Relaxed);
}

/// Whether the state of the save in play has been read.
pub(crate) fn ready() -> bool {
    READY.load(Ordering::Acquire)
}

/// The title's date as last read; 0 not yet.
pub(crate) fn clock() -> i64 {
    CLOCK.load(Ordering::Relaxed)
}

/// Starts the store (with the shop): the title's commits are watched. Once.
pub(crate) fn install() {
    xgamesave::on_write(saved);
}

fn safe(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

fn file_of(seen: &SaveSeen) -> PathBuf {
    seen.mod_dir.join(format!("state-{}.txt", safe(&seen.name)))
}

fn legacy_file_of(seen: &SaveSeen) -> PathBuf {
    seen.mod_dir.join(format!("business-{}.txt", safe(&seen.name)))
}

fn owners_lines() -> Vec<String> {
    let mut lines = crate::business::save_lines();
    lines.extend(crate::shopempire::save_lines());
    lines.extend(crate::shopstash::save_lines());
    lines.extend(crate::shopentry::save_deed());
    lines.extend(crate::shoprooms::fixture_save_lines());
    lines.extend(crate::shoprooms::yacht::save_lines());
    lines.extend(crate::shoprooms::guards::save_lines());
    lines.extend(crate::business::upgrades::save_lines());
    lines.extend(crate::shoprooms::fitness::save_lines());
    lines.extend(crate::shoprooms::lot::save_lines());
    lines.extend(crate::shoprooms::hangar::save_lines());
    lines.extend(crate::shoprooms::dock::save_lines());
    lines.extend(crate::shoprooms::depot::save_lines());
    lines.extend(crate::shoprooms::grouper::save_lines());
    lines.extend(crate::shoprooms::flight::save_lines());
    lines.extend(crate::shoprooms::parked::save_lines());
    lines.extend(crate::shoprooms::alley::save_lines());
    lines.extend(crate::shoprooms::lucia::save_lines());
    lines.extend(crate::shoprooms::books::save_lines());
    lines.extend(crate::shoprooms::stranger::save_lines());
    lines.extend(crate::shoprooms::hits::save_lines());
    lines.extend(crate::shoprooms::casita::save_lines());
    lines.extend(crate::shoprooms::respect::save_lines());
    lines.extend(crate::shop::first_cars::save_lines());
    lines.extend(crate::shoprooms::trap::save_lines());
    lines.extend(crate::shoprooms::dealer::save_lines());
    lines.extend(crate::shopchips::save_lines());
    lines.extend(crate::shopsale::save_lines());
    lines.extend(crate::shopshillow::save_lines());
    lines.extend(crate::shopbank::save_lines());
    lines.extend(crate::shoplease::save_lines());
    lines.extend(crate::shopestate::save_lines());
    lines.extend(crate::shopestate::hotel::save_lines());
    lines.extend(crate::shopweather::save_lines());
    lines.extend(crate::shopclock::save_lines());
    lines.extend(crate::shoprooms::spawn::save_lines());
    lines
}

fn strip(l: &str) -> String {
    l.split('#').next().unwrap_or("").trim().to_owned()
}

/// The file's text: the state now (`lines`, with the cash total it goes
/// with if known) and the earlier states (newest first, one per total).
fn compose(seen: &SaveSeen, from: &str, lines: &[String], cash: Option<i64>, earlier: &[(i64, u128, Vec<String>)]) -> String {
    let mut text = format!("larp-mod-state {VERSION}\ncontainer {} version {}\nfrom {from}\ncash {}\n", seen.name, seen.version, cash.map_or_else(|| "-".to_owned(), |c| c.to_string()));
    let clock = CLOCK.load(Ordering::Relaxed);
    if clock > 0 {
        text.push_str(&format!("clock {clock}\n"));
    }
    for l in lines {
        text.push_str(l);
        text.push('\n');
    }
    for (k, (c, age, ls)) in earlier.iter().enumerate() {
        text.push_str(&format!("alt {} cash {c} age {age}\n", k + 1));
        for l in ls {
            text.push_str(&format!("@{} {l}\n", k + 1));
        }
    }
    text
}

/// The title committed a save (its saving thread): the state is written
/// beside it, if it is the state of the game in play.
fn saved(seen: &SaveSeen) {
    // Story saves only (the title also commits its profile, `Player`).
    if !seen.name.starts_with("SARC") {
        return;
    }
    let _write = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    if !READY.load(Ordering::Acquire) {
        tracing::info!("mod state: the title saved {} v{} before the state of the save in play was read; nothing written", seen.name, seen.version);
        return;
    }
    let from = {
        let s = STORE.lock().unwrap_or_else(|e| e.into_inner());
        s.container.as_ref().map_or_else(|| "-".to_owned(), |c| format!("{c} version {}", s.version))
    };
    let mut lines = owners_lines();
    // The cash total the state now goes with (the newest sample, if it is
    // this state), and the earlier states of the last minute, newest first,
    // one per cash total.
    let (cash, earlier) = {
        let points = POINTS.lock().unwrap_or_else(|e| e.into_inner());
        // The newest sample's total is the state now's, unless a money
        // request ended after it (the state may hold that request's
        // outcome, the sample not): then unknown. A change of the state with
        // no money (a load picked up) leaves the total as it was.
        let fresh = SAMPLE_ENDED.load(Ordering::Relaxed) == crate::shopmoney::ended();
        // Save callbacks run off the script thread. Only pair the
        // BuckMe record with the very same inventory observation.
        let latest = points.last().filter(|_| fresh);
        if let Some(p) = latest {
            lines.extend(p.lines.iter().filter(|l| l.starts_with("buckme ") || l.starts_with("box ")).cloned());
        }
        let cash = latest.map(|p| p.cash);
        let mut earlier: Vec<(i64, u128, Vec<String>)> = Vec::new();
        for p in points.iter().rev() {
            let age = p.at.elapsed().as_millis();
            if age > KEEP_MS || earlier.len() >= KEEP {
                break;
            }
            if Some(p.cash) == cash || earlier.iter().any(|e| e.0 == p.cash) {
                continue;
            }
            earlier.push((p.cash, age, p.lines.clone()));
        }
        (cash, earlier)
    };
    let text = compose(seen, &from, &lines, cash, &earlier);
    let path = file_of(seen);
    let tmp = path.with_extension("tmp");
    // Another playthrough's state in this slot is set aside, not lost.
    if let Ok(old) = std::fs::read_to_string(&path)
        && later_than(&parse(&old), CLOCK.load(Ordering::Relaxed))
    {
        let kept = seen.mod_dir.join(format!("old-state-{}.txt", safe(&seen.name)));
        match std::fs::write(&kept, &old) {
            Ok(()) => tracing::info!("mod state: {} is of a later date than this game: kept as {}", path.display(), kept.display()),
            Err(e) => tracing::warn!("mod state: {} not kept as {}: {e}", path.display(), kept.display()),
        }
        let lot = format!("lot-{}.txt", safe(&seen.name));
        let _ = std::fs::copy(seen.mod_dir.join(&lot), seen.mod_dir.join(format!("old-{lot}")));
    }
    let done = std::fs::create_dir_all(&seen.mod_dir)
        .and_then(|()| std::fs::write(&tmp, text.as_bytes()))
        .and_then(|()| crate::shoprooms::lot::saved(&seen.mod_dir, &seen.name))
        .and_then(|()| std::fs::rename(&tmp, &path));
    match done {
        Ok(()) => {
            // The save in play is this container now (a save to another slot).
            let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
            s.container = Some(seen.name.clone());
            s.version = seen.version;
            drop(s);
            WRITES.fetch_add(1, Ordering::AcqRel);
            tracing::info!(
                "mod state: the title saved {} v{}; state written to {} ({} lines, cash {cash:?}, {} earlier states {:?}): {}",
                seen.name,
                seen.version,
                path.display(),
                lines.len(),
                earlier.len(),
                earlier.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(),
                lines.join("; ")
            );
        }
        Err(e) => {
            tracing::warn!("mod state: state for {} not written to {}: {e}", seen.name, path.display());
            WRITE_FAILED.store(true, Ordering::Release);
        }
    }
}

/// A state file, read.
#[derive(Debug, Default, PartialEq)]
struct Parsed {
    version: u32,
    /// The container version it was written with.
    written: Option<u64>,
    /// The state now and its cash total.
    lines: Vec<String>,
    cash: Option<i64>,
    /// The title's date it was written on.
    clock: Option<i64>,
    /// The earlier states: (cash total, lines).
    earlier: Vec<(i64, Vec<String>)>,
}

fn parse(text: &str) -> Parsed {
    let mut p = Parsed::default();
    for line in text.lines() {
        let line = strip(line);
        let mut words = line.split_whitespace();
        match words.next() {
            Some("larp-mod-state") => p.version = words.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            Some("larp-business") => p.version = 1,
            Some("container") => p.written = words.nth(1).filter(|w| *w == "version").and_then(|_| words.next()).and_then(|v| v.parse().ok()),
            Some("cash") => p.cash = words.next().and_then(|v| v.parse().ok()),
            Some("from") => {}
            Some("clock") => p.clock = words.next().and_then(|v| v.parse().ok()),
            Some("alt") => {
                let w: Vec<&str> = words.collect();
                if let Some(c) = field::<i64>(&w, "cash") {
                    p.earlier.push((c, Vec::new()));
                }
            }
            Some(at) if at.starts_with('@') => {
                let k: usize = at[1..].parse().unwrap_or(0);
                if let Some(e) = k.checked_sub(1).and_then(|k| p.earlier.get_mut(k)) {
                    e.1.push(words.collect::<Vec<_>>().join(" "));
                }
            }
            Some(_) => p.lines.push(line.clone()),
            None => {}
        }
    }
    p
}

/// Whether a state is of a later date than the world: another playthrough's.
/// Files from before the date was written tell it by a business's own date,
/// which is never after the game's. A date ten years before the world's is
/// another playthrough's too: some saves count from 1970, and no one plays that
/// long (2026-12-25: a deleted save's stock came into a new game of 2019).
fn later_than(p: &Parsed, clock: i64) -> bool {
    let paid = tagged(&p.lines, "b").filter_map(|w| w.get(2)?.parse::<i64>().ok()).max();
    clock > 0 && p.clock.or(paid).is_some_and(|written| written > clock.saturating_add(DAY) || written > 0 && written < clock - 3650 * DAY)
}

/// The lines of a save's file as they stand, before the save is taken over
/// (shopspawn.rs asks while the world is still being made).
pub(crate) fn lines_of(seen: &SaveSeen) -> Vec<String> {
    std::fs::read_to_string(file_of(seen)).map(|t| parse(&t).lines).unwrap_or_default()
}

/// `later_than` for the file of a save.
fn of_another_game(seen: &SaveSeen, clock: i64) -> bool {
    [file_of(seen), legacy_file_of(seen)].iter().find_map(|p| std::fs::read_to_string(p).ok()).is_some_and(|text| later_than(&parse(&text), clock))
}

/// Which state of a file goes with a save whose inventory holds `cash`:
/// the state now when its total matches (or is unknown and nothing else
/// matches), else the newest earlier state with that total. Its lines and
/// a word for the log.
fn choose(p: &Parsed, cash: Option<i64>) -> (Vec<String>, String) {
    let Some(cash) = cash else { return (p.lines.clone(), "the state now (the save's cash not read)".into()) };
    if p.cash == Some(cash) {
        return (p.lines.clone(), format!("the state now (cash {cash} matches)"));
    }
    if let Some((k, e)) = p.earlier.iter().enumerate().find(|(_, e)| e.0 == cash) {
        return (e.1.clone(), format!("EARLIER STATE {} (cash {cash} matches it; the state now was at {:?}): the save was taken before the mod's last money action(s)", k + 1, p.cash));
    }
    if p.cash.is_none() && p.earlier.is_empty() {
        return (p.lines.clone(), format!("the state now (a version {} file: no cash recorded)", p.version));
    }
    (p.lines.clone(), format!("the state now, but NO recorded state has the save's cash {cash} (the state now: {:?}; earlier: {:?}): the player's own money moved too; check", p.cash, p.earlier.iter().map(|e| e.0).collect::<Vec<_>>()))
}

#[derive(Default, Debug)]
struct Slot {
    buckme: Option<crate::shopmoney::buckme::Snapshot>,
    /// What the load cut from BuckMe's first box.
    cut: i64,
    lines: Vec<String>,
    lot: Option<String>,
    hangar: crate::shoprooms::hangar::Hangar,
}

fn read_optional(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// Only an absent slot may fall back. A damaged or newer DLL file must
/// never be replaced with an older built-in copy on the next autosave.
fn read_slot(seen: &SaveSeen, cash: Option<i64>, imported: bool) -> Result<Option<Slot>, String> {
    let mut path = file_of(seen);
    let lot_path = seen.mod_dir.join(format!("lot-{}.txt", safe(&seen.name)));
    let text = match read_optional(&path)? {
        Some(text) => text,
        None => {
            path = legacy_file_of(seen);
            let Some(text) = read_optional(&path)? else {
                if lot_path.try_exists().map_err(|e| format!("cannot check {}: {e}", lot_path.display()))? {
                    return Err(format!("{} has no matching state file", lot_path.display()));
                }
                return Ok(None);
            };
            text
        }
    };
    let p = parse(&text);
    let container = text.lines().find_map(|line| line.strip_prefix("container ")?.split_whitespace().next());
    if !(1..=VERSION).contains(&p.version) || p.written.is_none() || container != Some(seen.name.as_str()) {
        return Err(format!("{} has an invalid header, unsupported version or different slot", path.display()));
    }
    if !imported && let Some(w) = p.written.filter(|w| *w < seen.version) {
        tracing::warn!("mod state: {} was written at v{w}, the save read is v{}; the older state is used", path.display(), seen.version);
    }
    // Recover only from a matching revision in this DLL slot. A stale
    // file, imported state or different sum cannot change the account.
    let (effective, buckme, cut) = match cash {
        Some(c) if !imported && p.written == Some(seen.version) && p.cash != Some(c) => {
            p.cash.map(|v| (v, &p.lines)).into_iter()
                .chain(p.earlier.iter().map(|(v, lines)| (*v, lines)))
                .find_map(|(v, lines)| {
                    if v == c { return Some((cash, None, 0)) }
                    if let Some(cut) = crate::shopmoney::limit::cut(lines, v, c) { return Some((Some(v), None, cut)) }
                    crate::shopmoney::buckme::Snapshot::matched(lines, v, c).map(|b| (Some(v), Some(b), 0))
                }).unwrap_or((cash, None, 0))
        }
        _ => (cash, None, 0),
    };
    let (lines, why) = choose(&p, effective);
    let hangar = crate::shoprooms::hangar::Hangar::parse(&lines)
        .map_err(|why| format!("{}: {why}", path.display()))?;
    let lot = if tagged(&lines, "l").any(|w| w.first() == Some(&"lot")) {
        let data = read_optional(&lot_path)?.ok_or_else(|| format!("{} is missing its parking lot file", path.display()))?;
        let mut header = data.lines();
        if header.next() != Some("larp-lot 1")
            || header.next().and_then(|l| l.strip_prefix("container ")) != Some(seen.name.as_str())
            || !matches!(header.next(), Some("bays 50" | "bays 100"))
        {
            return Err(format!("{} has an invalid header or different slot", lot_path.display()));
        }
        Some(data)
    } else {
        None
    };
    tracing::info!("mod state: state of {} (read v{}) from {} (version {}): {why}; {} lines: {}", seen.name, seen.version, path.display(), p.version, lines.len(), lines.join("; "));
    Ok(Some(Slot { lines, lot, buckme, cut, hangar }))
}

fn read_state(seen: &SaveSeen, cash: Option<i64>, built_in: Option<&Path>) -> Result<Slot, String> {
    if let Some(slot) = read_slot(seen, cash, false)? {
        if built_in.is_some() {
            tracing::info!("mod state: {} uses the existing DLL slot; built-in files are ignored", seen.name);
        }
        return Ok(slot);
    }
    if let Some(dir) = built_in {
        let source = SaveSeen { mod_dir: dir.to_owned(), ..seen.clone() };
        if let Some(slot) = read_slot(&source, cash, true)? {
            tracing::info!("mod state: {} read from built-in PandaMart; future saves go to {}", seen.name, seen.mod_dir.display());
            return Ok(slot);
        }
    }
    tracing::info!("mod state: {} has no state file; nothing owned", seen.name);
    Ok(Slot::default())
}

fn load_slot(seen: Option<&SaveSeen>, cash: Option<i64>) -> Result<Slot, String> {
    let Some(seen) = seen else { return Ok(Slot::default()) };
    // VODKA chooses LARP_DATA_DIR, portable data or the user's default.
    // This reads its path settings without creating a loader directory.
    let built_in = if crate::modaddr::in_dll() {
        Some(larp_core::Config::load().map_err(|e| e.to_string())?.data_dir.join("7952987A").join("larp-mod"))
    } else {
        None
    };
    read_state(seen, cash, built_in.as_deref())
}

/// The save to read for a new game: none.
fn new_game(seen: Option<&SaveSeen>) -> Option<SaveSeen> {
    tracing::info!("mod state: a new game (date {}); the state of {:?} is another playthrough's and is left out", CLOCK.load(Ordering::Relaxed), seen.map(|v| &v.name));
    None
}

/// Applies each owner and the matching BuckMe balance to a new world.
///
/// # Safety
/// On the script thread with the loaded inventory, as tick.
unsafe fn apply(seen: Option<SaveSeen>, image: usize, inventory: u32) {
    // SAFETY: the caller verified that the new inventory is ready.
    let all = unsafe { crate::shopmoney::stacks(image, inventory) };
    let cash = Some(crate::shopmoney::total(&all));
    // SAFETY: by contract, on the script thread.
    unsafe { crate::shopmoney::limit::report(image, inventory, &all) };
    let _write = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    READY.store(false, Ordering::Release);
    let loaded = load_slot(seen.as_ref(), cash);
    let mut valid = loaded.is_ok();
    let Slot { lines, lot, buckme, cut, hangar } = loaded.unwrap_or_else(|why| {
        tracing::warn!("mod state: {why}; writes blocked until another slot is loaded");
        Slot::default()
    });
    if let Some(saved) = buckme {
        // SAFETY: validated slot, matching inventory snapshot, script thread.
        valid = unsafe { saved.restore(image, inventory, &all) };
        if valid {
            tracing::info!("mod state: restored the saved BuckMe balance after the game applied its limit");
        } else {
            tracing::warn!("mod state: could not verify BuckMe on load; writes blocked until another slot is loaded");
        }
    }
    let destination = if valid {
        seen.as_ref().map(|v| (v.mod_dir.clone(), v.name.clone()))
    } else {
        None
    };
    {
        let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
        s.container = seen.as_ref().map(|v| v.name.clone());
        s.version = seen.as_ref().map_or(0, |v| v.version);
    }
    // (First: the others count by it.)
    crate::shopclock::restore(&lines);
    crate::business::restore(&lines);
    crate::shopempire::restore(&lines);
    crate::shopstash::restore(&lines);
    crate::shopentry::restore_deed(&lines);
    crate::shopestate::restore(&lines);
    crate::shopestate::hotel::restore(&lines);
    crate::shoplease::restore(&lines);
    crate::shopweather::restore(&lines);
    crate::shoprooms::fixture_restore(&lines);
    crate::shoprooms::yacht::restore(&lines);
    crate::shoprooms::guards::restore(&lines);
    let safes = crate::business::upgrades::restore(&lines);
    crate::shoprooms::fitness::restore(&lines);
    crate::shoprooms::lot::restore(&lines, destination, lot.as_deref());
    crate::shoprooms::hangar::restore(hangar);
    crate::shoprooms::dock::restore(if valid { &lines } else { &[] });
    crate::shoprooms::depot::restore(if valid { &lines } else { &[] });
    crate::shoprooms::grouper::restore(if valid { &lines } else { &[] });
    crate::shoprooms::flight::restore(if valid { &lines } else { &[] });
    crate::shoprooms::parked::restore(if valid { &lines } else { &[] });
    crate::shoprooms::alley::restore(if valid { &lines } else { &[] });
    crate::shoprooms::lucia::restore(if valid { &lines } else { &[] });
    crate::shoprooms::books::restore(if valid { &lines } else { &[] });
    crate::shoprooms::stranger::restore(if valid { &lines } else { &[] });
    crate::shoprooms::hits::restore(if valid { &lines } else { &[] });
    crate::shoprooms::casita::restore(if valid { &lines } else { &[] });
    crate::shoprooms::respect::restore(if valid { &lines } else { &[] });
    crate::shop::first_cars::restore(if valid { &lines } else { &[] });
    crate::shoprooms::trap::restore(if valid { &lines } else { &[] });
    crate::shoprooms::dealer::restore(if valid { &lines } else { &[] });
    crate::shopchips::restore(if valid { &lines } else { &[] });
    crate::shopsale::restore(if valid { &lines } else { &[] });
    crate::shopshillow::restore(if valid { &lines } else { &[] });
    crate::shopbank::restore(if valid { &lines } else { &[] });
    crate::shoprooms::spawn::restore(if valid { &lines } else { &[] });
    // The trooper car of 1.1 beta is gone: its price back, once (the line is
    // not written again).
    if valid && had_trooper(&lines) {
        crate::shopbank::put(32_000, "LHP Buffalo refund");
        tracing::info!("mod state: the trooper car is no longer sold: $32,000 to the bank");
    }
    // So are the night safes (the takings go to the bank by themselves now).
    if valid && safes > 0 {
        crate::shopbank::put(safes, "Night safe refund");
        tracing::info!("mod state: night safes are no longer sold: ${safes} to the bank");
    }
    // And the cruise ship with her packs.
    if valid {
        let paid = ship_paid(&lines, crate::shopconfig::ship_prices());
        if paid > 0 && seen.as_ref().is_some_and(|s| s.mod_dir.join(NO_SHIP_REFUND).exists()) {
            tracing::info!("mod state: the cruise ship is no longer sold; {NO_SHIP_REFUND} is there: nothing paid back");
        } else if paid > 0 {
            crate::shopbank::put(paid, "Cruise ship refund");
            tracing::info!("mod state: the cruise ship is no longer sold: ${paid} to the bank");
            larp_hle::settings::shop::status(format!("The cruise ship is no longer part of VC Network. {} is back in your bank.", crate::shopmoney::money(paid)));
        }
    }
    if valid {
        crate::shopempire::retest();
        crate::shopempire::refund_removed();
        crate::shoprooms::dock::refund_removed();
    }
    // (A load ends the police's look-away: it is not saved.)
    crate::shoprooms::bribes::reset();
    crate::shop::surplus::reset();
    crate::shophome::reset_lie();
    // What the owners hold now, as they would write it (a check against the
    // lines taken: the same but for comments and line order).
    // Compare sets of owner records. The account sample is kept separately.
    // ("s amount 0", written by builds before 4756bef, is what no stash line
    // restores: left out on both sides.)
    let tags = ["b ", "e ", "s ", "h ", "f ", "g ", "u ", "y ", "t ", "l ", "a ", "chips ", "sold ", "shillow ", "bank ", "dock ", "chat ", "ill ", "back ", "pete ", "alley ", "lucia ", "books ", "hit ", "casita ", "trap ", "lease ", "estate ", "depot "];
    let read: Vec<String> = lines.iter()
        .filter(|l| tags.iter().any(|t| l.starts_with(t)))
        .map(|l| strip(l)).filter(|l| l != "s amount 0").collect();
    // ("trailer seen" is new to a save from before dev185.)
    let held: Vec<String> = owners_lines().iter().filter(|l| *l != "trailer seen" && !l.starts_with("box ")).map(|l| strip(l)).collect();
    // (Only the kinds compared above: "yard", "slept" and the jackpots made
    // this say NOT the same at every load.)
    let same = read.iter().collect::<std::collections::BTreeSet<_>>() == held.iter().filter(|l| tags.iter().any(|t| l.starts_with(t))).collect::<std::collections::BTreeSet<_>>();
    tracing::info!("mod state: applied; the owners hold {} lines, {} the lines taken: {}", held.len(), if same { "the same as" } else { "NOT the same as" }, held.join("; "));
    if valid && seen.is_some() {
        crate::shopsale::give_back(cut);
    }
    POINTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    SAMPLE_NEXT.store(0, Ordering::Relaxed);
    GENERATION.fetch_add(1, Ordering::AcqRel);
    READY.store(valid, Ordering::Release);
    if !valid {
        larp_hle::settings::shop::status("VC Network could not read this save. Check the save files before reloading.");
    }
}

/// The number of loads applied so far.
/// State files written so far (one per story save the title commits).
static WRITES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn writes() -> u64 {
    WRITES.load(Ordering::Acquire)
}

pub(crate) fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// On the hook's calls: the first time in the world, the state of the save
/// read whole (or none); a save read whole later counts as a load once the
/// player's ped is another (the world made anew); a read with the same ped
/// (the title checking a slot) is left alone after a minute. While ready:
/// the state sampled with its cash total (after each money request that
/// ended, and once a second) when no request is out.
///
/// # Safety
/// On the hook's script thread inside a native call (as `shop::call`).
pub(crate) unsafe fn tick(image: usize, handler: usize, now: u64) {
    if now < NEXT_MS.load(Ordering::Relaxed) || image == 0 || handler == 0 {
        return;
    }
    NEXT_MS.store(now + 100, Ordering::Relaxed);
    if WRITE_FAILED.swap(false, Ordering::AcqRel) {
        larp_hle::settings::shop::status("VC Network could not save your purchases. Check the save folder and disk space.");
    }
    // SAFETY: by contract, throughout.
    let me = unsafe { crate::shop::call(handler, &[]) };
    let me = [me[0], me[1]];
    if me == [0, 0] {
        return;
    }
    // SAFETY: by contract.
    let inventory = unsafe { crate::shop::call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]]) }[0] as u32;
    // SAFETY: by contract.
    if !unsafe { crate::shopmoney::inventory_ready(image, inventory) } {
        return;
    }
    let (loads, seen) = xgamesave::last_load();
    // SAFETY: by contract.
    let clock = unsafe { crate::shopclock::raw_epoch(image) };
    CLOCK.store(clock, Ordering::Relaxed);
    let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let first = !READY.load(Ordering::Acquire) && s.noticed.is_none() && GENERATION.load(Ordering::Acquire) == 0;
    if first {
        let stale = seen.as_ref().is_some_and(|v| of_another_game(v, clock));
        if stale && s.doubt.get_or_insert_with(Instant::now).elapsed().as_secs() < DOUBT_SECS {
            NEXT_MS.store(now + 1000, Ordering::Relaxed);
            return;
        }
        s.doubt = None;
        s.before = None;
        s.loads = loads;
        s.ped = me;
        drop(s);
        let seen = if stale { new_game(seen.as_ref()) } else { seen };
        // SAFETY: by contract.
        unsafe { apply(seen, image, inventory) };
        return;
    }
    if loads != s.loads {
        let since = *s.noticed.get_or_insert_with(|| {
            tracing::info!("mod state: a save was read whole ({:?}) while in the world; waiting for the world to be made anew", seen.as_ref().map(|v| (&v.name, v.version)));
            Instant::now()
        });
        if me != s.ped {
            // A new world: nothing is acted on until its state is read.
            READY.store(false, Ordering::Release);
            if since.elapsed().as_secs() < 5 {
                return;
            }
            let stale = seen.as_ref().is_some_and(|v| of_another_game(v, clock));
            if stale && since.elapsed().as_secs() < DOUBT_SECS {
                NEXT_MS.store(now + 1000, Ordering::Relaxed);
                return;
            }
            s.doubt = None;
            s.before = None;
            s.loads = loads;
            s.ped = me;
            s.noticed = None;
            drop(s);
            let seen = if stale { new_game(seen.as_ref()) } else { seen };
            // SAFETY: by contract.
            unsafe { apply(seen, image, inventory) };
            return;
        } else if since.elapsed().as_secs() >= 60 {
            tracing::info!("mod state: the read of {:?} was no load (same player ped a minute on); state kept", seen.as_ref().map(|v| &v.name));
            s.loads = loads;
            s.noticed = None;
        }
    }
    s.ped = me;
    let stable = s.noticed.is_none();
    // A new game begun from the menu reads no save. Its date is long before
    // the last one's, and its money is not the last one's.
    if stable && clock > 0 && (READY.load(Ordering::Acquire) || s.doubt.is_some()) {
        let back = s.before.is_some_and(|(date, _)| date > clock.saturating_add(DAY));
        if back {
            // Nothing is acted on or written until it is certain.
            READY.store(false, Ordering::Release);
            if s.doubt.get_or_insert_with(Instant::now).elapsed().as_secs() < DOUBT_SECS {
                return;
            }
            // SAFETY: by contract; the inventory is ready.
            let cash = crate::shopmoney::total(&unsafe { crate::shopmoney::stacks(image, inventory) });
            let same = s.before.is_some_and(|(_, c)| c == cash);
            s.doubt = None;
            s.before = None;
            drop(s);
            if same {
                tracing::info!("mod state: the date went back with the same money: the same game, state kept");
                READY.store(true, Ordering::Release);
            } else {
                // SAFETY: by contract.
                unsafe { apply(new_game(None), image, inventory) };
            }
            return;
        }
        if s.doubt.take().is_some() {
            READY.store(true, Ordering::Release);
        }
        let cash = POINTS.lock().unwrap_or_else(|e| e.into_inner()).last().map(|p| p.cash);
        if let Some(cash) = cash {
            s.before = Some((clock, cash));
        }
    }
    drop(s);
    // A vault transfer owns the money slot until its single bank request
    // settles. Never require another hold or the player to stay in the room.
    if stable && ready() && crate::shopmoney::vault::busy() {
        let Ok(_write) = WRITE.try_lock() else { return };
        // SAFETY: the current idle world and inventory were verified above.
        unsafe {
            if let Some(text) = crate::shopempire::island_settle(image, inventory, now) {
                sample(image, inventory, &crate::shopmoney::stacks(image, inventory));
                crate::shoprooms::islandcollect::notice(text, now);
            }
        }
        return;
    }
    // Resolve physical safe interactions against the same idle cash sample
    // and save guard used for daily business deposits.
    let collect = crate::shopisland::listed()
        && unsafe { crate::shoprooms::islandcollect::prompt(image, me, stable, now) };
    // A sample of (cash, state) when they agree: no request out.
    let ended = crate::shopmoney::ended();
    if READY.load(Ordering::Acquire) && (collect || now >= SAMPLE_NEXT.load(Ordering::Relaxed) || ended != SAMPLE_ENDED.load(Ordering::Relaxed)) && crate::shopmoney::idle() {
        // A native save may have captured the cash just before a deposit.
        // Keep both observations until its callback can choose by cash.
        // Never wait on the saving thread from a game native.
        let Ok(_write) = WRITE.try_lock() else { return };
        SAMPLE_NEXT.store(now + 1000, Ordering::Relaxed);
        SAMPLE_ENDED.store(ended, Ordering::Relaxed);
        // SAFETY: the same idle inventory and script thread throughout.
        unsafe {
            let all = crate::shopmoney::stacks(image, inventory);
            sample(image, inventory, &all);
            if stable && crate::shopempire::island_credit_outstanding() {
                if let Some(text) = crate::shopempire::island_settle(image, inventory, now) {
                    sample(image, inventory, &crate::shopmoney::stacks(image, inventory));
                    crate::shoprooms::islandcollect::notice(text, now);
                } else if collect {
                    crate::shoprooms::islandcollect::notice(crate::shopmoney::vault::HELD.into(), now);
                }
            } else if stable && collect {
                if let Some(after) = crate::shoprooms::islandcollect::deposit(image, inventory, &all, now) {
                    sample(image, inventory, &after);
                }
            } else if stable && let Some(after) = crate::business::deposit_due(image, inventory, &all, now) {
                sample(image, inventory, &after);
            }
        }
    }
}

/// # Safety
/// On the script thread, with the save guard and an idle cash sample.
unsafe fn sample(image: usize, inventory: u32, all: &[crate::shop::Item]) {
    let cash = crate::shopmoney::total(all);
    let mut lines = owners_lines();
    // SAFETY: by contract.
    lines.extend(unsafe { crate::shopmoney::buckme::sample(image, inventory, all) });
    lines.extend(crate::shopmoney::limit::sample(all));
    let mut points = POINTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = points.last_mut().filter(|p| p.cash == cash && p.lines == lines) {
        p.at = Instant::now();
        return;
    }
    points.push(Point { at: Instant::now(), cash, lines });
    points.retain(|p| p.at.elapsed().as_millis() <= KEEP_MS * 2);
    let n = points.len();
    if n > KEEP * 2 {
        points.drain(..n - KEEP * 2);
    }
}

/// With a file of this name beside the state files the ship is not paid back.
const NO_SHIP_REFUND: &str = "no-ship-refund.txt";

/// What a save's cruise ship (line `c`) and her packs (the fixture flags of
/// 43525553) cost. Paid back once: neither line is written again.
fn ship_paid(lines: &[String], prices: [u32; 7]) -> i64 {
    if !tagged(lines, "c").any(|w| w.len() >= 3 && w.iter().take(3).all(|n| n.parse::<f32>().is_ok_and(f32::is_finite))) {
        return 0;
    }
    // (Only what the line itself knew: a bit above that says nothing.)
    let packs = tagged(lines, "f").find(|w| w.first() == Some(&"43525553")).map_or(0, |w| {
        let hex = |i: usize| w.get(i).and_then(|v| u32::from_str_radix(v, 16).ok());
        hex(1).unwrap_or(0) & hex(2).unwrap_or(0)
    });
    let bit = |g: &str| crate::shoprooms::FIXTURE_GROUPS.iter().position(|x| *x == g);
    let had = ["ship:suite", "ship:gym", "ship:crew", "ship:security", "ship:party", "ship:stash"].into_iter().zip(&prices[1..])
        .filter(|(g, _)| bit(g).is_some_and(|b| packs >> b & 1 != 0));
    i64::from(prices[0]) + had.map(|(_, p)| i64::from(*p)).sum::<i64>()
}

#[test]
fn the_cruise_ship_is_paid_back_with_the_packs_she_had() {
    let prices = crate::shopconfig::parse("").ship_for_test();
    let paid = |l: &[&str]| ship_paid(&l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>(), prices);
    let ship = "c 1500.00 -2600.00 90.0";
    assert_eq!(paid(&[ship]), 15_000_000);
    assert_eq!(paid(&[ship, "f 43525553 401 7fffff"]), 15_000_000);
    // The terrace (bit 15) and the stash (22); another home's flags are not hers.
    assert_eq!(paid(&[ship, "f 43525553 408401 7fffff", "f 03a8c82a ffffffff 7fffff"]), 16_750_000);
    assert_eq!(paid(&[ship, "f 43525553 ffffffff 7fffff"]), 20_100_000);
    // No ship, no money: what her packs left, a broken line, nothing.
    assert_eq!(paid(&["f 43525553 ffffffff 7fffff"]) + paid(&["c x"]) + paid(&["chat 0 0 1"]) + paid(&[]), 0);
    // A player's own prices from his old file.
    let own = crate::shopconfig::parse("[cruise_ship]\ncruise_ship = 1\ncruise_stash = 5\n");
    assert!(own.faults.is_empty());
    assert_eq!(ship_paid(&[ship.to_owned(), "f 43525553 400401 7fffff".to_owned()], own.ship_for_test()), 6);
}

/// Whether the save has the car that 1.1 beta sold.
fn had_trooper(lines: &[String]) -> bool {
    tagged(lines, "trooper").any(|w| w.first() == Some(&"owned"))
}

#[test]
fn only_a_bought_trooper_car_is_paid_back() {
    assert!(had_trooper(&["trooper owned".to_owned()]));
    assert!(!had_trooper(&["trooper parts 99b774ca".to_owned()]) && !had_trooper(&[]));
}

/// The words after `tag` of each line of `lines` that starts with it.
pub(crate) fn tagged<'a>(lines: &'a [String], tag: &str) -> impl Iterator<Item = Vec<&'a str>> + 'a {
    let tag = tag.to_owned();
    lines.iter().filter_map(move |l| {
        let mut w = l.split_whitespace();
        (w.next() == Some(tag.as_str())).then(|| w.collect())
    })
}

/// The value after `name` in `words` (name value pairs), parsed.
pub(crate) fn field<T: std::str::FromStr>(words: &[&str], name: &str) -> Option<T> {
    words.windows(2).find(|p| p[0] == name).and_then(|p| p[1].parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The state file The World Is Yours (1.0.7, rules.rs `start_state`) writes
    /// for its ready save, word for word.
    #[test]
    fn the_other_mods_new_game_is_read() {
        with_slots(|dll, _| {
            std::fs::create_dir_all(&dll.mod_dir).unwrap();
            std::fs::write(file_of(dll), "larp-mod-state 3\ncontainer SARC0015 version 1\nfrom -\ncash -\nh 3bbf01dd\ntrailer seen\ntwiy start\nslept 3bbf01dd -2679.320 -6052.010 4.090 1.344 then 0\n").unwrap();
            for cash in [None, Some(20_000)] {
                assert_eq!(read_state(dll, cash, None).unwrap().lines, ["h 3bbf01dd", "trailer seen", "twiy start", "slept 3bbf01dd -2679.320 -6052.010 4.090 1.344 then 0"]);
            }
            assert!(!of_another_game(dll, 7_700_000));
        });
    }

    fn with_slots(test: impl FnOnce(&SaveSeen, &SaveSeen)) {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("pandamart-slots-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let dll = SaveSeen { name: "SARC0015".into(), version: 1, mod_dir: root.join("phonemod-saves") };
        let built_in = SaveSeen { version: 97, mod_dir: root.join("7952987A").join("larp-mod"), ..dll.clone() };
        std::fs::create_dir(&dll.mod_dir).unwrap();
        std::fs::create_dir_all(&built_in.mod_dir).unwrap();
        test(&dll, &built_in);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_new_game_does_not_get_the_last_characters_businesses() {
        let began = 1_770_000_000i64;
        let coffee = "b 4d4a6161 1 1772000000 0";
        // As written before the date was: a business tells it.
        let old = parse(&format!("larp-mod-state 3\ncontainer SARC0015 version 92\ncash 500\n{coffee}\n"));
        assert!(later_than(&old, began));
        // The game it belongs to, loaded again, and later on.
        assert!(!later_than(&old, 1_772_000_000) && !later_than(&old, 1_772_900_000));
        // With the date, a state of homes alone is known too.
        let homes = parse("larp-mod-state 3\ncontainer SARC0015 version 92\ncash 500\nclock 1772000000\nh 504d4801\n");
        assert_eq!(homes.lines, ["h 504d4801"]);
        assert!(later_than(&homes, began) && !later_than(&homes, 1_772_000_000));
        // A save made a moment before the state, and a date not read yet.
        assert!(!later_than(&homes, 1_772_000_000 - 3_600) && !later_than(&homes, 0));
        // A deleted save that counted from 1970, and a new game of 2019; that same
        // save loaded again, and one last played with the mod a game year ago.
        let old = parse("larp-mod-state 3\ncontainer SARC0015 version 998\ncash 4550\nclock 305297\nh 504d4801\n");
        assert!(later_than(&old, 1_563_706_350) && !later_than(&old, 305_400));
        assert!(!later_than(&homes, 1_772_000_000 + 365 * DAY));
        // Nothing to go by: as before.
        assert!(!later_than(&parse("larp-mod-state 3\ncash 5\nh 504d4801\n"), began));
    }

    #[test]
    fn a_slot_is_checked_by_its_own_file() {
        with_slots(|dll, _| {
            assert!(!of_another_game(dll, 100));
            std::fs::write(file_of(dll), "larp-mod-state 3\ncontainer SARC0015 version 1\ncash 5\nclock 900000\n").unwrap();
            assert!(of_another_game(dll, 700_000) && !of_another_game(dll, 899_000));
            let other = SaveSeen { name: "SARC0000".into(), ..dll.clone() };
            assert!(!of_another_game(&other, 700_000));
        });
    }

    #[test]
    fn a_save_with_the_cruise_ship_reads_and_writes_without_her() {
        with_slots(|dll, _| {
            let old = vec!["c 1500.00 -2600.00 90.0".to_owned(), "f 43525553 7f8001 7fffff".to_owned(), "f 03a8c82a ff800401 7fffff".to_owned()];
            std::fs::write(file_of(dll), compose(dll, "-", &old, Some(100), &[])).unwrap();
            let lines = read_state(dll, Some(100), None).unwrap().lines;
            crate::shoprooms::fixture_restore(&lines);
            let now = crate::shoprooms::fixture_save_lines();
            crate::shoprooms::fixture_restore(&[]);
            assert_eq!(now.len(), 1);
            assert!(now[0].starts_with("f 03a8c82a "));
        });
    }

    #[test]
    fn furniture_follows_the_cash_snapshot_and_does_not_leak_into_older_slots() {
        with_slots(|dll, built_in| {
            let before = vec!["layout 504d4805 00000000 -7444 670 2.67 90 1".into()];
            let mut after = before.clone();
            after.push("furniture 504d4805 a0000001".into());
            after.push("layout 504d4805 a0000001 -7440 669 2.67 45 0".into());
            let text = compose(dll, "-", &after, Some(100), &[(200, 1000, before.clone())]);
            std::fs::write(file_of(dll), text).unwrap();
            assert_eq!(read_state(dll, Some(100), None).unwrap().lines, after);
            assert_eq!(read_state(dll, Some(200), None).unwrap().lines, before);
            let other = SaveSeen { name: "SARC0000".into(), ..dll.clone() };
            assert!(read_state(&other, Some(100), None).unwrap().lines.is_empty());
            let old = SaveSeen { mod_dir: built_in.mod_dir.clone(), ..other.clone() };
            std::fs::write(file_of(&old), compose(&old, "-", &["h 504d4805".into()], Some(100), &[])).unwrap();
            let legacy = read_state(&other, Some(100), Some(&built_in.mod_dir)).unwrap();
            assert_eq!(legacy.lines, ["h 504d4805"]);
        });
    }

    #[test]
    fn hangar_follows_the_selected_cash_snapshot_and_slot() {
        use crate::shoprooms::hangar::Hangar;
        with_slots(|dll, _| {
            let now = vec!["a fac10001 1 cb7d618d".to_string()];
            let before = vec!["a fac10001 0".to_string()];
            let text = compose(dll, "-", &now, Some(100), &[(200, 1000, before.clone()), (300, 2000, vec![])]);
            std::fs::write(file_of(dll), text).unwrap();
            let load = |cash| read_state(dll, Some(cash), None).unwrap().hangar;
            assert_eq!(load(100), Hangar::parse(&now).unwrap());
            assert_eq!(load(200), Hangar::parse(&before).unwrap());
            assert_eq!(load(300), Hangar::default());
            let other = SaveSeen { name: "SARC0000".into(), ..dll.clone() };
            assert_eq!(read_state(&other, Some(100), None).unwrap().hangar, Hangar::default());
            let broken = compose(dll, "-", &["a fac10001 2 cb7d618d".into()], Some(100), &[]);
            std::fs::write(file_of(dll), broken).unwrap();
            assert!(read_state(dll, Some(100), None).is_err());
        });
    }

    #[test]
    fn buckme_restore_is_bound_to_slot_version_and_matching_total() {
        with_slots(|dll, _| {
            let lines = vec!["buckme 3000000 80000000000000000000000500000001 80000000000000000000000500000002".into()];
            std::fs::write(file_of(dll), compose(dll, "-", &lines, Some(3_001_000), &[])).unwrap();
            assert!(read_state(dll, Some(401_000), None).unwrap().buckme.is_some());
            let other = SaveSeen { name: "SARC0001".into(), ..dll.clone() };
            let boxed = vec!["box 80000000000000000000000500000002 222098".into(), "h 504d4801".to_owned()];
            std::fs::write(file_of(&other), compose(&other, "-", &boxed, Some(1_245_336), &[])).unwrap();
            let read = |version, cash| read_state(&SaveSeen { version, ..other.clone() }, Some(cash), None).unwrap().cut;
            assert_eq!([read(1, 1_038_238), read(1, 1_038_237), read(1, 1_245_336), read(2, 1_038_238)], [207_098, 0, 0, 0]);
            assert!(read_state(dll, Some(401_001), None).unwrap().buckme.is_none());
            assert!(read_state(dll, Some(3_001_000), None).unwrap().buckme.is_none());
            let newer = SaveSeen { version: 2, ..dll.clone() };
            assert!(read_state(&newer, Some(401_000), None).unwrap().buckme.is_none());
        });
    }

    #[test]
    fn dll_carries_over_one_slot_without_writing_to_either_folder() {
        with_slots(|dll, built_in| {
            let original = compose(built_in, "-", &["s amount 700".into(), "l lot 50".into()], Some(300), &[(1000, 500, vec![])]);
            let cars = "larp-lot 1\ncontainer SARC0015\nbays 50\nlot-rt bay1 model 000000000000001a\n";
            let lot = built_in.mod_dir.join("lot-SARC0015.txt");
            std::fs::write(file_of(built_in), &original).unwrap();
            std::fs::write(&lot, cars).unwrap();
            let load = |save, cash| read_state(save, Some(cash), Some(&built_in.mod_dir)).unwrap();
            let slot = load(dll, 300);
            assert_eq!(slot.lines, ["s amount 700", "l lot 50"]);
            assert_eq!(slot.lot.as_deref(), Some(cars));
            let before_purchase = load(dll, 1000);
            assert!(before_purchase.lines.is_empty() && before_purchase.lot.is_none());
            let other = SaveSeen { name: "SARC0000".into(), ..dll.clone() };
            assert!(load(&other, 300).lines.is_empty());
            assert_eq!(std::fs::read_dir(&dll.mod_dir).unwrap().count(), 0);
            assert_eq!(std::fs::read_to_string(file_of(built_in)).unwrap(), original);
            assert_eq!(std::fs::read_to_string(lot).unwrap(), cars);
        });
    }

    #[test]
    fn dll_wins_even_at_lower_version_and_never_mixes_lots() {
        with_slots(|dll, built_in| {
            let original = compose(built_in, "-", &["s amount 700".into(), "l lot 50".into()], Some(300), &[]);
            std::fs::write(file_of(built_in), original).unwrap();
            std::fs::write(built_in.mod_dir.join("lot-SARC0015.txt"), "larp-lot 1\ncontainer SARC0015\nbays 50\n").unwrap();
            let load = || read_state(dll, Some(300), Some(&built_in.mod_dir));
            std::fs::write(legacy_file_of(dll), "larp-business 1\ncontainer SARC0015 version 1\nb 4d4a6161 1 15\n").unwrap();
            assert_eq!(load().unwrap().lines, ["b 4d4a6161 1 15"]);
            std::fs::write(file_of(dll), compose(dll, "-", &["s amount 40".into()], Some(300), &[])).unwrap();
            let slot = load().unwrap();
            assert_eq!(slot.lines, ["s amount 40"]);
            assert!(slot.lot.is_none());
            std::fs::write(file_of(dll), compose(dll, "-", &["l lot 50".into()], Some(300), &[])).unwrap();
            assert!(load().is_err());
            std::fs::write(dll.mod_dir.join("lot-SARC0015.txt"), "larp-lot 1\ncontainer SARC0000\nbays 50\n").unwrap();
            assert!(load().is_err());
        });
    }

    #[test]
    fn unreadable_or_mismatched_dll_files_block_fallback() {
        with_slots(|dll, built_in| {
            std::fs::write(file_of(built_in), compose(built_in, "-", &["s amount 700".into()], Some(300), &[])).unwrap();
            let load = || read_state(dll, Some(300), Some(&built_in.mod_dir));
            std::fs::write(dll.mod_dir.join("lot-SARC0015.txt"), "larp-lot 1\ncontainer SARC0015\nbays 50\n").unwrap();
            assert!(load().is_err());
            for text in ["", "larp-mod-state 3\n", "larp-mod-state 4\ncontainer SARC0015 version 1\n", "larp-mod-state 3\ncontainer SARC0000 version 1\n"] {
                std::fs::write(file_of(dll), text).unwrap();
                assert!(load().is_err());
                assert_eq!(std::fs::read_to_string(file_of(dll)).unwrap(), text);
            }
            std::fs::write(file_of(dll), [0xff]).unwrap();
            assert!(load().is_err());
        });
    }

    #[test]
    fn parses_every_version_and_ignores_unknown_lines() {
        let v1 = "larp-business 1\ncontainer SARC0015 version 28\nfrom SARC0015\nb 4d4a6161 1 1567370531 # Bump & Grind Coffee\n";
        let p = parse(v1);
        assert_eq!((p.version, p.written, p.cash), (1, Some(28), None));
        assert_eq!(p.lines, vec!["b 4d4a6161 1 1567370531".to_owned()]);
        let v2 = "larp-mod-state 2\ncontainer SARC0015 version 30\nfrom SARC0015 version 28\nb 4d4a6161 1 15\ne op 1 owned 1 stock 4 future 9\nz something new\n";
        let p = parse(v2);
        assert_eq!((p.version, p.written), (2, Some(30)));
        let e: Vec<Vec<&str>> = tagged(&p.lines, "e").collect();
        assert_eq!(e.len(), 1);
        assert_eq!(field::<u32>(&e[0], "stock"), Some(4));
        assert_eq!(field::<u32>(&e[0], "missing"), None);
        assert_eq!(tagged(&p.lines, "b").count(), 1);
    }

    #[test]
    fn the_saves_cash_picks_the_state() {
        let seen = SaveSeen { name: "SARC0015".into(), version: 31, mod_dir: PathBuf::from(".") };
        // Now: two businesses at cash 940,000; a minute ago one at 1,000,000.
        let now = vec!["b 4d4a6161 1 15 # Bump".to_owned(), "b ea17bc53 1 20 # RON".to_owned()];
        let before = vec!["b 4d4a6161 1 15 # Bump".to_owned()];
        let text = compose(&seen, "SARC0015 version 30", &now, Some(940_000), &[(1_000_000, 1800, before.clone())]);
        let p = parse(&text);
        assert_eq!((p.version, p.cash, p.earlier.len()), (3, Some(940_000), 1));
        // The save has the purchase's money taken: the state now.
        assert_eq!(choose(&p, Some(940_000)).0.len(), 2);
        // The save was taken before it: the state before it.
        assert_eq!(choose(&p, Some(1_000_000)).0, vec!["b 4d4a6161 1 15".to_owned()]);
        // Neither: the state now, with a warning.
        let (l, why) = choose(&p, Some(5));
        assert_eq!(l.len(), 2);
        assert!(why.contains("NO recorded state"));
        // Owners never see the earlier states' lines.
        assert_eq!(tagged(&p.lines, "b").count(), 2);
    }
}
