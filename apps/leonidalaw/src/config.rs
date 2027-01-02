//! The settings: `LeonidaLaw.ini` beside the DLL, written with the built-in
//! numbers when it isn't there.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

const FILE: &str = "LeonidaLaw.ini";

pub(crate) struct Tunable {
    pub(crate) key: &'static str,
    pub(crate) default: i64,
    pub(crate) min: i64,
    pub(crate) max: i64,
    pub(crate) unit: &'static str,
    pub(crate) doc: &'static str,
}

macro_rules! tunables {
    ($($id:ident: $sec:literal $key:literal $def:literal [$min:tt, $max:tt] $dec:literal $unit:literal $doc:literal;)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum K { $($id,)* BUCKME_NO_LIMIT }
        pub(crate) static TABLE: &[Tunable] = &[$(Tunable { key: $key, default: $def, min: $min, max: $max, unit: $unit, doc: $doc }),*];
    };
}

tunables! {
    SPEEDOMETER: "driving" "speedometer" 1 [0, 1] 0 "1 on, 0 off" "A small speedometer at the bottom of the screen while you drive: speed, engine speed, fuel, and the road's speed limit on a little sign. Red numbers mean fast enough for a star.";
    POLICE_HIDE_PERCENT: "police" "hide_time_percent" 150 [100, 500] 0 "percent" "How long you must stay hidden before your stars go, against the game's own time. Each star after the first adds 25. 100 is the game's own time.";
    POLICE_FINE_PERCENT: "police" "busted_fine_percent" 100 [0, 1000] 0 "percent" "The fine when you are busted, or die while wanted: $1,000 for one star up to $20,000 for five. 200 doubles it, 0 is no fine.";
    POLICE_CASH_PERCENT: "police" "busted_cash_percent" 10 [0, 50] 0 "percent" "The share of your cash taken on top of the fine, $25,000 at most. Fine and share together never take more than half of your cash.";
    POLICE_TAKE_DRUGS: "police" "busted_take_drugs" 1 [0, 1] 0 "1 on, 0 off" "Busted, or dead while wanted, you also lose the drugs on you.";
    JAIL: "police" "jail" 1 [0, 1] 0 "1 on, 0 off" "Busted, or dead while wanted, you wake up in the cell of the Hamlet police station. With VC Network you can pay a bond on your phone, in Grifter & Grifts, instead of the fine. Without it you wait or pick the lock. Off, the fine is taken as before.";
    BOND_PERCENT: "police" "bond_percent" 100 [0, 1000] 0 "percent" "The bond: $10,000 for one star, $25,000 for two, $50,000 for three, $100,000 for four, $200,000 for five. 200 doubles it, 0 is no bond.";
    JAIL_SECONDS: "police" "jail_seconds" 180 [10, 3600] 0 "seconds" "How long you sit in the cell for one star, a third more for each star after it. With VC Network and the money for the bond, four times as long.";
    JAIL_BREAK: "police" "jail_break" 1 [0, 1] 0 "1 on, 0 off" "You can pick the lock of the cell with the stick. Get it open and you are out without paying, with two stars once they notice. Three slips and the guard takes your pick.";
    PEACEFUL_STARS: "police" "peaceful_profile_stars" 2 [0, 5] 0 "stars" "Up to this many stars the police treat you as if your criminal profile were a peaceful one: they try to arrest you, and don't shoot on sight because of it. Your profile itself doesn't change. 0 is the game's own way.";
    POLICE_CHASE_POWER: "police" "chase_extra_power_percent" 25 [0, 100] 0 "percent" "Police cars that fall behind in a chase get this much more power till they are close again. 0 is off.";
    POLICE_TRAFFIC_STAR: "police" "traffic_star" 1 [0, 1] 0 "1 on, 0 off" "Speeding, driving on the wrong side of the road or running a red light where a cop sees it gives you one star.";
    POLICE_PULL_OVER: "police" "pull_over" 1 [0, 1] 0 "1 on, 0 off" "A police car that sees you drive badly comes up behind you. Stop within 10 seconds and you get a ticket of $250 to $1,000 and the star goes. Drive on, run, or have drugs on you and it is two stars. Needs traffic_star.";
    POLICE_SPEEDING_OVER: "police" "speeding_over_mph" 15 [0, 60] 0 "mph" "How far over the road's own speed limit you can go before a cop minds.";
    POLICE_CHASE_STAR_SECONDS: "police" "chase_star_seconds" 90 [0, 600] 0 "seconds" "Running from the police in their sight this long at one star brings the second, half as much longer the third. Never more than 3 stars this way. 0 is off.";
    LHP_PATROL_MINUTES: "police" "highway_patrol_minutes" 2 [0, 60] 0 "minutes of fast driving" "About how often a Leonida Highway Patrol car turns up while you drive fast. In a chase on a fast road the police cars the game sends are theirs. 0 is off.";
    LHP_SPEED_TRAPS: "police" "highway_patrol_speed_traps" 1 [0, 1] 0 "1 on, 0 off" "On highways a patrol car rolls along ahead of you more often, as a speed trap. Off, only the usual patrols.";
    LHP_BACKUP: "police" "highway_patrol_backup" 3 [0, 5] 0 "patrol cars" "In a chase with the Highway Patrol this many more of the police cars the game sends are theirs, the rest are the city's. No extra cars come. 0 is one patrol car only.";
    LHP_CALLED_SECONDS: "police" "highway_patrol_called_seconds" 45 [0, 600] 0 "seconds" "After speeding this long a Leonida Highway Patrol car waits by the road ahead of you. 0 is off.";
}

static VALUES: OnceLock<Vec<i64>> = OnceLock::new();

pub(crate) fn int(k: K) -> i64 {
    // (BuckMe's own limit is VC Network's business, and none of this mod's.)
    let Some(t) = TABLE.get(k as usize) else { return 0 };
    VALUES.get().map_or(t.default, |v| v[k as usize])
}

/// The lines `key = number`, whatever else is there.
fn numbers(text: &str) -> BTreeMap<String, f64> {
    text.trim_start_matches('\u{feff}').lines().filter_map(|l| {
        let (k, v) = l.split('#').next()?.split_once('=')?;
        Some((k.trim().to_ascii_lowercase(), v.trim().parse().ok()?))
    }).collect()
}

/// (A number outside its range is the nearest end of it.)
fn values(set: &BTreeMap<String, f64>) -> Vec<i64> {
    TABLE.iter().map(|t| set.get(t.key).filter(|v| v.is_finite()).map_or(t.default, |v| (v.round() as i64).clamp(t.min, t.max))).collect()
}

fn file(values: &[i64]) -> String {
    let mut s = String::from("# Leonida Law's settings.\n#\n# Change a number after the = sign, save the file, and start the game again.\n# To go back to the mod's own numbers, delete this file.\n\n[police]\n");
    for (t, v) in TABLE.iter().zip(values) {
        s.push_str(&line(t, *v));
    }
    s
}

fn line(t: &Tunable, v: i64) -> String {
    format!("\n# {} Unit: {}. Default {}. From {} to {}.\n{} = {v}\n", t.doc, t.unit, t.default, t.min, t.max, t.key)
}

/// The settings a file of an older build lacks, for its end.
fn lacking(set: &BTreeMap<String, f64>, old: &BTreeMap<String, f64>) -> String {
    TABLE.iter().zip(values(old)).filter(|(t, _)| !set.contains_key(t.key)).map(|(t, v)| line(t, v)).collect()
}

pub(crate) fn init(dir: &Path) {
    let at = dir.join(FILE);
    let v = match std::fs::read_to_string(&at) {
        Ok(text) => {
            let mut set = numbers(&text);
            let old = std::fs::read_to_string(dir.join("pandamart.ini")).map(|t| numbers(&t)).unwrap_or_default();
            let more = lacking(&set, &old);
            if !more.is_empty() {
                // (Only added to: what is in the file stays as it is.)
                let wrote = std::fs::OpenOptions::new().append(true).open(&at).and_then(|mut f| std::io::Write::write_all(&mut f, more.as_bytes()));
                tracing::info!("settings: {FILE} gets its new ones: {wrote:?}");
                set.extend(numbers(&more));
            }
            values(&set)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // (These were in VC Network's file till dev413: what was set there stays.)
            let v = values(&std::fs::read_to_string(dir.join("pandamart.ini")).map(|t| numbers(&t)).unwrap_or_default());
            if let Err(e) = std::fs::write(&at, file(&v)) {
                tracing::warn!("settings: {FILE} not written: {e}");
            }
            v
        }
        Err(e) => {
            tracing::warn!("settings: {FILE} not read: {e}; the mod's own numbers are used");
            values(&BTreeMap::new())
        }
    };
    let other: Vec<String> = TABLE.iter().zip(&v).filter(|(t, v)| t.default != **v).map(|(t, v)| format!("{} {v}", t.key)).collect();
    tracing::info!("settings: {}", if other.is_empty() { "all as they come".to_owned() } else { other.join(", ") });
    let _ = VALUES.set(v);
}

#[test]
fn the_file_reads_back_and_ranges_hold() {
    let v = values(&numbers("[police]\r\npull_over = 0 # no\r\nspeeding_over_mph=999\nhighway_patrol_backup = x\n"));
    assert_eq!((v[K::POLICE_PULL_OVER as usize], v[K::POLICE_SPEEDING_OVER as usize], v[K::LHP_BACKUP as usize]), (0, 60, 3));
    assert_eq!(values(&numbers(&file(&v))), v);
    assert_eq!(int(K::BUCKME_NO_LIMIT), 0);
    // A file without the speedometer gets it, as VC Network's had it, and nothing else.
    let old = numbers("speedometer = 0\npull_over = 0");
    let mut set = numbers(&file(&v));
    set.remove("speedometer");
    let more = lacking(&set, &old);
    assert!(more.contains("speedometer = 0") && !more.contains("pull_over = "), "{more}");
}
