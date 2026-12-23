//! The Radio app's script side: the stations of the title's own list, one of
//! them played on foot, how loud, and off. The title has a radio for the
//! player himself (its headphones); how it is best driven is not certain, so
//! the ways are tried in turn, each checked by what the title says it plays,
//! and the one that worked is kept. In a vehicle it stands back for the
//! vehicle's own radio. Nothing goes in the save.

use crate::modaddr::Addr;
use crate::shop::call;
use larp_hle::settings::shop::{self as menu, radio::{self, Ask, View}};
use std::sync::Mutex;
use std::time::{Duration, Instant};

type Entity = [u64; 2];

// Handlers of build 1794606036. Calls and layout: VISE (MIT, Copyright (c)
// 2026 letilav0), docs/re-deep/explosions-radio-weapons.
/// GET_NUM_UNLOCKED_RADIO_STATIONS (); GET_RADIO_STATION_NAME (index) -> its
/// hash; _GET_RADIO_STATION_INFO (hash, 0x18 bytes out: hash, label, ...).
const COUNT: Addr = Addr(0x4bf_4630);
const NAME: Addr = Addr(0x4bf_4a40);
const INFO: Addr = Addr(0x4bf_49f0);
/// _CHANGE_ENTITY_RADIO_STATION (entity 2, station, bool, bool) -> bool.
const CHANGE: Addr = Addr(0x4bf_27c0);
/// _TURN_ENTITY_RADIO_ON / OFF (entity 2, bool) -> bool.
const ENTITY_ON: Addr = Addr(0x4bf_a5c0);
const ENTITY_OFF: Addr = Addr(0x4bf_a550);
/// _GET_ENTITY_RADIO_STATION (entity 2) -> hash; _IS_ON (entity 2, bool).
const ENTITY_STATION: Addr = Addr(0x4bf_40d0);
const ENTITY_IS_ON: Addr = Addr(0x4bf_3ff0);
/// _SET_ENTITY_RADIO_VOLUME (entity 2, f32 0-1, bool) -> bool.
const ENTITY_VOLUME: Addr = Addr(0x4bf_8a10);
/// _REMOVE_ENTITY_RADIO_OVERRIDE and _STATE_OVERRIDE (entity 2): what this
/// script pushed.
const REMOVE_OVERRIDE: Addr = Addr(0x4bf_7db0);
const REMOVE_STATE: Addr = Addr(0x4bf_7e10);
/// _PUSH_LOCAL_PLAYER_RADIO_OVERRIDE (settings*) -> bool; the player's radio
/// on (bool), his own off (bool), and whether it is on.
const PUSH_LOCAL: Addr = Addr(0x4bf_74b0);
const PLAYER_ON: Addr = Addr(0x4bf_a6d0);
const LOCAL_OFF: Addr = Addr(0x4bf_a630);
const LOCAL_IS_ON: Addr = Addr(0x4bf_4590);
/// The labels of the song and who plays it (entity 2) -> hash.
const ARTIST: Addr = Addr(0x4bf_39b0);
const SONG: Addr = Addr(0x4bf_3a10);
/// IS_PED_IN_ANY_VEHICLE (ped 2, three flags).
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);

const NEEDED: [Addr; 13] = [COUNT, NAME, INFO, CHANGE, ENTITY_ON, ENTITY_OFF, ENTITY_STATION, ENTITY_IS_ON, PUSH_LOCAL, PLAYER_ON, LOCAL_OFF, LOCAL_IS_ON, ENTITY_VOLUME];
/// The title's word for no station.
const OFF: u32 = 0x077e_9145;
/// A way that plays nothing after this long gives place to the next.
const TRY_FOR: Duration = Duration::from_millis(900);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// The player as an entity with a radio.
    Entity,
    /// His own radio, the station at this byte of the settings.
    Local(usize),
}
const WAYS: [Way; 3] = [Way::Entity, Way::Local(0x10), Way::Local(0)];

struct Playing {
    at: usize,
    who: Entity,
    way: usize,
    since: Instant,
    /// The title says it plays.
    sure: bool,
    /// The settings a push points to stay where they are.
    settings: Box<[u32; 32]>,
}

struct State {
    generation: u64,
    stations: Vec<(u32, String)>,
    listed: Option<Instant>,
    at: usize,
    volume: u8,
    playing: Option<Playing>,
    /// Turned off by a vehicle: goes on when he is out of it.
    paused: bool,
    /// The way that worked.
    best: usize,
    /// Off: what was pushed is taken back a little later.
    tidy: Option<(Entity, Instant)>,
    next: Option<Instant>,
    song: String,
    told: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    generation: 0, stations: Vec::new(), listed: None, at: 0, volume: 7, playing: None, paused: false, best: 0, tidy: None, next: None, song: String::new(), told: false,
});

fn text(image: usize, label: u32) -> Option<String> {
    // SAFETY: on the script thread, the build checked by `tick`.
    let raw = unsafe { crate::shopnames::text_of(image, label) }?;
    let line = plain(&String::from_utf8_lossy(&raw));
    (!line.is_empty()).then_some(line)
}

/// Without the title's marks (`~x~`, `<x>`).
fn plain(raw: &str) -> String {
    let (mut out, mut until) = (String::new(), None);
    for ch in raw.chars() {
        match (until, ch) {
            (Some(end), c) if c == end => until = None,
            (Some(_), _) => {}
            (None, '~') => until = Some('~'),
            (None, '<') => until = Some('>'),
            (None, c) if c.is_control() => out.push(' '),
            (None, c) => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(48).collect()
}

/// # Safety
/// As `call`, on the script thread.
unsafe fn list(image: usize) -> Vec<(u32, String)> {
    let mut all: Vec<(u32, String)> = Vec::new();
    // SAFETY: by contract; the title fills 0x18 bytes.
    unsafe {
        let n = call(image + COUNT, &[])[0] as u32;
        for i in 0..n.min(64) {
            let hash = call(image + NAME, &[u64::from(i)])[0] as u32;
            if hash == 0 || hash == OFF || all.iter().any(|s| s.0 == hash) {
                continue;
            }
            let mut info = [0u32; 16];
            call(image + INFO, &[u64::from(hash), info.as_mut_ptr() as u64]);
            let label = info.as_ptr().add(1).read_volatile();
            let name = text(image, label).or_else(|| text(image, hash));
            tracing::info!("radio: station {i}: {hash:08x}, label {label:08x}: {name:?}");
            all.push((hash, name.unwrap_or_else(|| format!("Station {}", i + 1))));
        }
        tracing::info!("radio: {n} stations, {} listed", all.len());
    }
    all
}

/// # Safety
/// As `call`.
unsafe fn start(image: usize, p: &mut Playing, station: u32) {
    let me = p.who;
    // SAFETY: by contract; the settings live in `p`, larger than what is read.
    let said = unsafe {
        match WAYS[p.way] {
            Way::Entity => [
                call(image + CHANGE, &[me[0], me[1], u64::from(station), 1, 0])[0] & 0xff,
                call(image + ENTITY_ON, &[me[0], me[1], 1])[0] & 0xff,
            ],
            Way::Local(at) => {
                p.settings.fill(0);
                p.settings[at / 4] = station;
                [
                    call(image + PUSH_LOCAL, &[p.settings.as_mut_ptr() as u64])[0] & 0xff,
                    call(image + PLAYER_ON, &[1])[0] & 0xff,
                ]
            }
        }
    };
    (p.since, p.sure) = (Instant::now(), false);
    tracing::info!("radio: {station:08x} asked by {:?}: {said:?}", WAYS[p.way]);
}

/// What the title says he hears: on by either word, and the station.
///
/// # Safety
/// As `call`.
unsafe fn heard(image: usize, me: Entity) -> ([bool; 2], u32) {
    // SAFETY: by contract.
    unsafe {
        let on = [call(image + ENTITY_IS_ON, &[me[0], me[1], 1])[0] & 0xff != 0, call(image + LOCAL_IS_ON, &[])[0] & 0xff != 0];
        (on, call(image + ENTITY_STATION, &[me[0], me[1]])[0] as u32)
    }
}

/// # Safety
/// As `call`.
unsafe fn stop(image: usize, s: &mut State) {
    s.song.clear();
    let Some(p) = s.playing.take() else { return };
    // SAFETY: by contract.
    unsafe {
        call(image + ENTITY_OFF, &[p.who[0], p.who[1], 1]);
        call(image + LOCAL_OFF, &[1]);
    }
    s.tidy = Some((p.who, Instant::now() + Duration::from_millis(800)));
    tracing::info!("radio: off");
}

/// # Safety
/// On the script thread, `original` the handler that gives the player's ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let watched = radio::watched();
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = &mut *s;
    let now = Instant::now();
    if !watched && s.playing.is_none() && s.tidy.is_none() && !s.paused {
        return;
    }
    if !crate::modsave::ready() || s.next.is_some_and(|t| now < t) {
        return;
    }
    s.next = Some(now + Duration::from_millis(200));
    if s.generation != crate::modsave::generation() {
        // Another load: the radio he had is gone with it.
        s.generation = crate::modsave::generation();
        (s.playing, s.paused, s.tidy) = (None, false, None);
        s.song.clear();
    }
    if NEEDED.iter().any(|a| image + *a == 0) || crate::shopnames::build_check(image).is_err() {
        if !std::mem::replace(&mut s.told, true) {
            tracing::warn!("radio: this game version has no radio the app knows");
            menu::status("The radio does not work with this version of the game.");
        }
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let me = call(original, &[]);
        let me: Entity = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        // (Asked again now and then: stations are unlocked as he plays.)
        if watched && s.listed.is_none_or(|t| now > t + Duration::from_secs(120)) {
            let was = s.stations.get(s.at).map(|x| x.0);
            s.stations = list(image);
            s.listed = Some(now);
            s.at = was.and_then(|h| s.stations.iter().position(|x| x.0 == h)).unwrap_or(0);
            if let Some(p) = &mut s.playing {
                p.at = s.at;
            }
        }
        if s.tidy.is_some_and(|t| now >= t.1) && s.playing.is_none() && let Some((who, _)) = s.tidy.take() {
            // His own headphones answer to the game alone again.
            for a in [REMOVE_STATE, REMOVE_OVERRIDE] {
                if image + a != 0 {
                    call(image + a, &[who[0], who[1]]);
                }
            }
        }
        let driving = image + IN_ANY_VEHICLE != 0 && call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0;
        for a in radio::take_asked() {
            match a {
                Ask::Volume(v) => {
                    s.volume = v.min(10);
                    if s.playing.as_ref().is_some_and(|p| p.sure) {
                        loud(image, me, s.volume);
                    }
                }
                Ask::Off => {
                    stop(image, s);
                    s.paused = false;
                }
                Ask::Play(at) if at < s.stations.len() => {
                    s.at = at;
                    s.song.clear();
                    s.paused = driving;
                    if !driving {
                        play(image, s, me, at);
                    }
                }
                Ask::Play(_) => {}
            }
        }
        if driving && s.playing.is_some() {
            stop(image, s);
            s.paused = true;
        } else if !driving && s.paused {
            s.paused = false;
            play(image, s, me, s.at);
        }
        if s.playing.as_ref().is_some_and(|p| p.who != me) {
            // The other of the two now.
            stop(image, s);
        }
        check(image, s, me, now);
        if watched {
            radio::publish(View {
                stations: s.stations.iter().map(|x| x.1.clone()).collect(),
                at: s.at,
                on: s.playing.is_some(),
                song: s.song.clone(),
                volume: s.volume,
                in_vehicle: driving,
            });
        }
    }
}

/// # Safety
/// As `call`.
unsafe fn play(image: usize, s: &mut State, me: Entity, at: usize) {
    let Some(&(station, _)) = s.stations.get(at) else { return };
    s.tidy = None;
    let mut p = Playing { at, who: me, way: s.best, since: Instant::now(), sure: false, settings: Box::new([0; 32]) };
    // SAFETY: by contract.
    unsafe { start(image, &mut p, station) };
    s.playing = Some(p);
}

/// # Safety
/// As `call`.
unsafe fn loud(image: usize, me: Entity, volume: u8) {
    // SAFETY: by contract.
    let said = unsafe { call(image + ENTITY_VOLUME, &[me[0], me[1], u64::from((f32::from(volume) / 10.0).to_bits()), 1])[0] & 0xff };
    tracing::info!("radio: volume {volume}: {said}");
}

/// Whether it plays; if not, the next way.
///
/// # Safety
/// As `call`.
unsafe fn check(image: usize, s: &mut State, me: Entity, now: Instant) {
    let State { playing, stations, best, volume, song, .. } = s;
    let Some(p) = playing else { return };
    let Some(&(station, _)) = stations.get(p.at) else { return };
    // SAFETY: by contract, throughout.
    unsafe {
        if p.sure {
            let line: Vec<String> = [SONG, ARTIST].into_iter().filter(|a| image + *a != 0).filter_map(|a| text(image, call(image + a, &[me[0], me[1]])[0] as u32)).collect();
            *song = line.join(" - ");
            return;
        }
        let (on, plays) = heard(image, me);
        let right = plays == station;
        // (The station may not be told for his own radio.)
        if right && on[0] || on[1] && (right || plays == 0) {
            p.sure = true;
            *best = p.way;
            tracing::info!("radio: {station:08x} plays by {:?} (on {on:?}, plays {plays:08x})", WAYS[p.way]);
            loud(image, me, *volume);
        } else if now > p.since + TRY_FOR {
            tracing::info!("radio: nothing by {:?} (on {on:?}, plays {plays:08x})", WAYS[p.way]);
            p.way += 1;
            if p.way == WAYS.len() {
                // From the first again when the kept one failed.
                if *best > 0 {
                    p.way = 0;
                    *best = 0;
                    return start(image, p, station);
                }
                tracing::warn!("radio: no way plays it");
                *best = 0;
                stop(image, s);
                menu::status("No sound. Put on headphones from an electronics store, then try again.");
                return;
            }
            start(image, p, station);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lose_the_titles_marks() {
        assert_eq!(plain("~s~Flash  FM<br>"), "Flash FM");
        assert_eq!(plain("V-Rock\n"), "V-Rock");
        assert_eq!(plain("~r~"), "");
        assert_eq!(plain(&"x".repeat(90)).len(), 48);
    }

    #[test]
    fn the_settings_hold_the_station_where_each_way_wants_it() {
        for w in WAYS {
            if let Way::Local(at) = w {
                assert!(at % 4 == 0 && at / 4 < 32);
            }
        }
        assert_eq!(crate::shop::joaat(b"off"), OFF);
    }
}
