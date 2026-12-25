//! The game's unlock flags by name, the groups the settings turn on, and
//! the settings file.

/// Every known flag's name (gta6-hash-database's name lists).
const NAMES: &str = include_str!("flags.txt");

/// The name's hash as the game makes it (joaat of the lower-case name).
pub fn hash(name: &str) -> u32 {
    let mut h = 0u32;
    for b in name.bytes() {
        h = h.wrapping_add(u32::from(b.to_ascii_lowercase()));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// (setting, on in a new file, what the file says about it)
pub const GROUPS: [(&str, bool, &str); 18] = [
    ("progress", true, "Chapters 2, 3 and 4 count as finished wherever the game looks that up."),
    ("chapters", true, "Chapters 2, 3, 4 and 5 have started."),
    ("wardrobes", true, "The clothes of Chapters 2 to 5."),
    ("tools", true, "The Dye Pack Jammer (sells marked bills), the bigger bag, the better tracker detector, ammo crafting."),
    ("garages", true, "Registering cars, selling cars at Pay 'n' Spray, and the garages of Vice City Real Estate."),
    ("races", true, "Race tracks and street races."),
    ("dealers", true, "Better prices from Mo and Randy."),
    ("gangs", false, "The gangs of the later chapters."),
    ("bank", true, "The bank counts as opened."),
    ("story_complete", false, "The story is finished. Most likely to cause trouble."),
    ("open_content", true, "Opens what a Chapter 4 save has and Chapter 1 does not (banks, strangers and more). Only\r\n# on a save that is in Chapter 1."),
    ("mission_tags", true, "Missions of Chapters 1 to 4 count as done when a script asks. Only on a save that is\r\n# in Chapter 1."),
    ("open_places", true, "Gives the places the orders they have in Chapter 4 (open, on, unlocked)."),
    ("fences", true, "Randy, Moses, Dunk, Yasmani and Tyrone, and the gangs' places."),
    ("real_tags", true, "Gives the save the marks of Chapters 2 to 4 and takes some of Chapter 1's own away. They are\r\n# saved with the game, so use a spare save."),
    ("phone_apps", true, "BuckMe, RydeMe, Scooter Bros and Vice City Real Estate on the phone."),
    ("no_feng_shui", true, "Meet Cal (Feng Shui) is never offered, so Lucia never calls and the rest of the game goes on.\n# Do not turn this off again on the same save: the mission does not come back."),
    ("guns", true, "The gun stores sell every gun they carry, without buying others first. You still pay."),
];

/// The setting that keeps the story before Lucia's release, as a bit.
pub const KEEP_LUCIA: u32 = 1 << 30;
const KEEP_LUCIA_ABOUT: &str = "Lucia never calls: the story waits right after Feng Shui. No new story\r\n# missions or strangers show up while it waits. 0 lets the story go on.\r\n# Needs ViceHook.dll in the mods folder.";

/// The tags the story leaves behind (the names ch2entry.md of
/// 0x000NULL/gta6-save-editor worked out): which chapter it is, and which are
/// done. The chapter it is, and that Chapter 1 is done, are never faked: the
/// house in Key Lento and Lucia hang on them.
pub const TAGS: [&str; 10] = [
    "FlowChapter1", "FlowChapter2", "FlowChapter3", "FlowChapter4", "FlowChapter5",
    "FlowChapter1Complete", "FlowChapter2Complete", "FlowChapter3Complete", "FlowChapter4Complete", "FlowChapter5Complete",
];

pub fn tag(hash_: u32) -> Option<&'static str> {
    TAGS.into_iter().find(|t| hash(t) == hash_)
}

pub fn fakes_tag(name: &str, on: u32) -> bool {
    on & 1 != 0 && matches!(name, "FlowChapter2Complete" | "FlowChapter3Complete" | "FlowChapter4Complete")
}

/// What a Chapter 4 save has on and a Chapter 1 save has not: the GUIDs of
/// the content, and the tags its scripts found (both recorded in game by this
/// mod, 2026-12-24).
const CONTENT: &str = include_str!("content.txt");
const MISSION_TAGS: &str = include_str!("tags.txt");
pub const OPEN_CONTENT: u32 = 1 << 10;
pub const MISSION_TAGS_ON: u32 = 1 << 11;
pub const OPEN_PLACES: u32 = 1 << 12;
pub const FENCES: u32 = 1 << 13;
pub const REAL_TAGS: u32 = 1 << 14;
pub const PHONE_APPS: u32 = 1 << 15;
pub const NO_FENG_SHUI: u32 = 1 << 16;
pub const GUNS_ON: u32 = 1 << 17;
/// The store guns, by kit and by kind: a store asks for both before it sells one.
const GUNS: &str = include_str!("guns.txt");
/// Cal's text, the step after it and Feng Shui itself. Lucia's call comes only from the last.
pub const FENG_SHUI_STEPS: [u32; 3] = [0x0f6f_5fc9, 0xd71b_4dec, 0x2bdc_bccf];
/// The story's two steps that hold the switches of early_contexts on.
pub const CONTEXT_STEPS: [u32; 2] = [0xc652_26f6, 0xb692_7b8c];
/// The tags the story holds in Chapter 1 only (its open steps against those of
/// a Chapter 4 save). Not here: FlowChapter1 itself, which keeps the house.
/// The house in Key Lento is his home. It stays.
pub const HOME_TAG: &str = "FlowSafehouseKeys";
pub const EARLY_TAGS: [u32; 19] = [
    0xb5c6_409e, 0xe3fa_8c02, 0xa552_585c, 0x2cd8_89c0, 0xb20f_25e1, 0x7f79_717e,
    0xecbd_8eb2, 0xdc47_8938, 0x093c_eff4, 0x7f4e_9999, 0xb77e_d1ae,
    // The later homes, FlowSafehousePenthouse and FlowSafehouseHotel: builds before
    // 2026-12-24 07:55 gave them, and Jason's house was furnished for another time.
    0x00e2_0442, 0x0a60_b3b1,
    // Missions of Lucia moving in, given by those builds too: Feng Shui, Building
    // a Life, Coming Home, Day Release, Home Sweet Home, Discharge Time. The house
    // asks for them to place its furniture (a crib, the snake's tank).
    0xd934_96ca, 0x292a_4d8a, 0x89f5_44f8, 0xbdcf_1f58, 0xfa11_8c2a, 0xdfe6_8ce1,
];
/// The switches held on in Chapter 1 only: BuckMe off, and one whose name is not known.
pub fn early_contexts() -> [u32; 2] {
    [hash("buckmedisabled"), 0x187f_97aa]
}
/// Cut-Off Tool, Key Cloner, Dye Pack Jammer, Snap Gun.
pub const TOOLS: [u32; 4] = [0x4585_125a, 0x8071_8941, 0x8642_d967, 0xee91_6660];
pub const TOOLS_ON: u32 = 1 << 3;

/// Banks, loan shops, pawn shops, jewelers and fences by their hash.
pub fn places() -> Vec<(u32, &'static str)> {
    include_str!("places.txt").lines().filter_map(|l| l.split_once(' ')).filter_map(|(h, n)| Some((u32::from_str_radix(h, 16).ok()?, n.trim()))).collect()
}

/// Each GUID as the two cells the game's calls take.
pub fn content() -> Vec<[u64; 2]> {
    let half = |t: &str| u64::from_str_radix(t, 16).ok().map(u64::swap_bytes);
    CONTENT.lines().map(str::trim).filter(|l| l.len() == 32).filter_map(|l| Some([half(&l[..16])?, half(&l[16..])?])).collect()
}

pub fn mission_tags() -> Vec<u32> {
    MISSION_TAGS.lines().filter_map(|l| u32::from_str_radix(l.trim(), 16).ok()).collect()
}

/// What is seen of the story's steps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Story {
    /// Feng Shui is not done, or the story is long past her release.
    Elsewhere,
    /// After Feng Shui, before her release has begun: hold it here.
    Hold,
    /// She waits at the prison: holding the story stops nothing any more.
    TooLate,
}

/// Go Home and Sleep, the call of the morning, the drive to the prison (the
/// story steps' ids, as ViceHook's mission list has them).
const SLEEP: u32 = 0xd04c_a003;
const CALL: u32 = 0x7602_0812;
const PICK_UP: u32 = 0x82f7_1c77;

pub fn story(active: &[u32]) -> Story {
    if active.contains(&PICK_UP) {
        Story::TooLate
    } else if active.contains(&SLEEP) || active.contains(&CALL) {
        Story::Hold
    } else {
        Story::Elsewhere
    }
}

/// The group a flag belongs to. Payments and one-time story events have none:
/// they are never faked.
fn group(name: &str) -> Option<usize> {
    let of = |g: &str| GROUPS.iter().position(|(n, ..)| *n == g);
    let chapter = |end: &str| (2..=5).any(|c| name == format!("UNLOCK_FLOW_STORY000_CHAPTER_00{c}_{end}"));
    if chapter("START") {
        of("chapters")
    } else if chapter("WARDROBE") {
        of("wardrobes")
    } else if name.starts_with("UNLOCK_TOOL_") || name == "UNLOCK_GEAR_BAG_001" || name == "UNLOCK_AMMO_CRAFTING" {
        of("tools")
    } else if name.starts_with("UNLOCK_PAY") {
        of("garages")
    } else if name.starts_with("UNLOCK_RACING_") {
        of("races")
    } else if name.starts_with("UNLOCK_MO_TIER_") || name.starts_with("UNLOCK_RANDY_TIER_") {
        of("dealers")
    } else if name.starts_with("UNLOCK_GANG_") {
        of("gangs")
    } else if name == "UNLOCK_FLOW_CHAPTER_001_BANK" {
        of("bank")
    } else if name == "UNLOCK_FLOW_STORY000_STORY_COMPLETE" {
        of("story_complete")
    } else {
        None
    }
}

pub struct Flag {
    pub hash: u32,
    pub name: &'static str,
    /// The setting that fakes it, as a bit; 0: never faked.
    pub bit: u32,
}

/// The garages Vice City Real Estate sells: it lists those the game says are
/// unlocked (asked by the garage's own hash).
const FOR_SALE: [(u32, &str); 8] = [
    (0x3ce7_6600, "Mitchel Auto Center"),
    (0xd113_02f8, "7th Avenue Garage"),
    (0x4035_403b, "Vela Rota Drive Garage"),
    (0x846a_e545, "Garage (24)"),
    (0x7223_969a, "Wyatt Motors"),
    (0x1d29_20c4, "Bonita Court Garage"),
    (0x2579_7657, "Atlantic Court Garage"),
    (0x4b6d_c92f, "Store n' Bolt"),
];

/// Every flag, sorted by hash.
pub fn all() -> Vec<Flag> {
    let mut v: Vec<Flag> = NAMES.lines().map(str::trim).filter(|n| !n.is_empty()).map(|name| Flag { hash: hash(name), name, bit: group(name).map_or(0, |g| 1 << g) }).collect();
    let garages = GROUPS.iter().position(|g| g.0 == "garages").map_or(0, |g| 1 << g);
    v.extend(FOR_SALE.map(|(hash, name)| Flag { hash, name, bit: garages }));
    v.extend(GUNS.lines().map(str::trim).filter(|n| !n.is_empty()).map(|name| Flag { hash: hash(name), name, bit: GUNS_ON }));
    v.sort_by_key(|f| f.hash);
    v
}

pub fn find(flags: &[Flag], hash: u32) -> Option<&Flag> {
    flags.binary_search_by_key(&hash, |f| f.hash).ok().map(|i| &flags[i])
}

/// The cash that comes with the new BuckMe account when the file does not say.
pub const START_CASH: u32 = 5000;

/// A setting that is a number.
pub fn number(text: &str, name: &str) -> Option<u32> {
    text.lines().filter_map(|l| l.split('#').next()?.split_once('=')).find(|(k, _)| k.trim() == name)?.1.trim().parse().ok()
}

/// The groups that are on, as bits. A setting the file leaves out keeps its
/// default; `on = 0` turns all off.
pub fn read(text: &str) -> u32 {
    let mut bits = GROUPS.iter().enumerate().fold(0, |b, (i, g)| b | u32::from(g.1) << i) | KEEP_LUCIA;
    let mut on = true;
    for line in text.lines() {
        let Some((k, v)) = line.split('#').next().unwrap_or("").split_once('=') else { continue };
        let (k, yes) = (k.trim(), !matches!(v.trim(), "0" | "off" | "no" | "false"));
        if k == "on" {
            on = yes;
        } else if k == "keep_lucia_waiting" {
            bits = bits & !KEEP_LUCIA | if yes { KEEP_LUCIA } else { 0 };
        } else if let Some(i) = GROUPS.iter().position(|g| g.0 == k) {
            bits = bits & !(1 << i) | u32::from(yes) << i;
        }
    }
    if on { bits } else { 0 }
}

pub fn default_file() -> String {
    let mut s = String::from("# Chapter 1 Forever\r\n# The game is told these are unlocked. Your story stays where it is.\r\n# 1 = on, 0 = off. You can change this while the game runs: save the file and\r\n# it counts within a few seconds.\r\n\r\n# The whole mod.\r\non = 1\r\n");
    s += &format!("\r\n# {KEEP_LUCIA_ABOUT}\r\nkeep_lucia_waiting = 1\r\n");
    for (name, on, what) in GROUPS {
        s += &format!("\r\n# {what}\r\n{name} = {}\r\n", u8::from(on));
    }
    s += &format!("\r\n# Cash that comes with the new BuckMe account, once a save. 0 for none.\r\nstart_cash = {START_CASH}\r\n");
    s += "\r\n# 1 writes everything the game asks into Chapter1Forever.log. Only for bug reports: it slows the game a little.\r\ndetail_log = 0\r\n";
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_hash_as_the_game_does_and_each_group_has_flags() {
        assert_eq!(hash("UNLOCK_FLOW_STORY000_CHAPTER_005_START"), 0x7d49_3f92);
        assert_eq!(hash("UNLOCK_TOOL_DYEPACK_JAMMER"), 0x6219_63ca);
        let flags = all();
        assert_eq!(GROUPS[10].0, "open_content");
        assert_eq!(GROUPS[11].0, "mission_tags");
        assert_eq!(GROUPS[12].0, "open_places");
        assert_eq!(GROUPS[13].0, "fences");
        assert_eq!((GROUPS[14].0, GROUPS[3].0), ("real_tags", "tools"));
        assert_eq!(GROUPS[15].0, "phone_apps");
        assert_eq!(GROUPS[16].0, "no_feng_shui");
        assert_eq!(GROUPS[17].0, "guns");
        for h in [0xf953_c2db, 0x29eb_8ae0, 0x7489_0579, 0xd01b_fe8c] {
            assert_eq!(find(&flags, h).unwrap().bit, GUNS_ON);
        }
        assert_eq!((hash("tool_key_cloner"), hash("tool_dyepack_jammer")), (TOOLS[1], TOOLS[2]));
        assert!(hash(HOME_TAG) == 0xb580_be59 && !EARLY_TAGS.contains(&hash(HOME_TAG)));
        assert!(!mission_tags().iter().any(|t| EARLY_TAGS.contains(t) || *t == hash("FlowChapter1") || *t == hash("FlowChapter1Complete")));
        assert!(crate::later::OUT_PLACES.contains(&0xf220_2f3c) && crate::later::LATER_ORDERS.len() > 10);
        assert_eq!((hash("open"), hash("enabled"), hash("flow")), (0x9c78_3318, 0x5b12_990f, 0x72f9_fd0c));
        assert!(places().iter().any(|p| p.0 == 0x7766_a407 && p.1.starts_with("Fleeca - Key Lento")));
        assert_eq!((content().len(), mission_tags().len()), (364, 132));
        assert_eq!(content()[0][0].to_le_bytes(), [0x00, 0x04, 0x96, 0x01, 0x57, 0x89, 0x36, 0x12]);
        for (i, g) in GROUPS.iter().enumerate().take(10).skip(1) {
            assert!(flags.iter().any(|f| f.bit == 1 << i), "{}", g.0);
        }
        assert_eq!(find(&flags, 0x7d49_3f92).unwrap().bit, 2);
        for f in flags.iter().filter(|f| f.name.ends_with("_PAID") || f.name.ends_with("_ENABLED")) {
            assert_eq!(f.bit, 0, "{}", f.name);
        }
        assert_eq!(find(&flags, 0x4b6d_c92f).unwrap().name, "Store n' Bolt");
        assert!(flags.windows(2).all(|w| w[0].hash < w[1].hash));
    }

    #[test]
    fn the_file_turns_groups_on_and_off() {
        let new = read(&default_file());
        assert_eq!(new, read(""));
        assert_eq!(new & 2, 2);
        assert_eq!(read("chapters = 0") & 2, 0);
        assert_eq!(read("gangs = 1 # yes"), new | 1 << 7);
        assert_eq!(read("on = 0\nchapters = 1"), 0);
        assert_eq!(new & KEEP_LUCIA, KEEP_LUCIA);
        assert_eq!((number(&default_file(), "start_cash"), number(&default_file(), "detail_log")), (Some(5000), Some(0)));
        assert_eq!((number("start_cash = 0 # none", "start_cash"), number("", "start_cash")), (Some(0), None));
        assert_eq!(read("keep_lucia_waiting = 0"), new & !KEEP_LUCIA);
        if let Ok(to) = std::env::var("FAKE_INI_OUT") {
            std::fs::write(to, default_file()).unwrap();
        }
    }

    #[test]
    fn only_later_chapters_count_as_finished() {
        assert_eq!(tag(0x0161_2dbb), Some("FlowChapter1"));
        assert_eq!(tag(0x009d_fbed), Some("FlowChapter4Complete"));
        let faked: Vec<&str> = TAGS.into_iter().filter(|t| fakes_tag(t, read(""))).collect();
        assert_eq!(faked, ["FlowChapter2Complete", "FlowChapter3Complete", "FlowChapter4Complete"]);
        assert!(!TAGS.into_iter().any(|t| fakes_tag(t, read("progress = 0"))));
    }

    #[test]
    fn the_story_is_held_only_between_feng_shui_and_the_pick_up() {
        assert_eq!(story(&[]), Story::Elsewhere);
        assert_eq!(story(&[0x2bdc_bccf]), Story::Elsewhere); // Feng Shui still to do
        assert_eq!(story(&[1, SLEEP]), Story::Hold);
        assert_eq!(story(&[CALL]), Story::Hold);
        assert_eq!(story(&[SLEEP, PICK_UP]), Story::TooLate);
    }
}
