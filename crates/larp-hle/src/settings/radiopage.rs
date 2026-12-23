//! The Radio app: left and right change the station, up and down how loud,
//! A turns it on and off.

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, UP, shop, tr};
use larp_gpu::phonescreen::{Radio, Tile};
use shop::radio::{self, Ask, View};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    /// Asked for and not in the view yet: the station, on, the volume.
    ahead: Option<(usize, bool, u8, std::time::Instant)>,
}

/// Part of a station's name, its letters, what it plays, the tile's colours.
/// (Tiles of the mod's own, not the stations' logos.)
const KNOWN: [(&str, &str, &str, u32, u32); 24] = [
    ("flash", "F", "Pop", 0xff3d8b, 0xffd23f),
    ("vice city fm", "VC", "80s pop", 0x7a3cff, 0x5ff0ff),
    ("v-rock", "V", "Classic and hard rock", 0xc3202f, 0xffffff),
    ("la ola", "LO", "Salsa and Latin", 0xff8a1f, 0xfff3c4),
    ("back country", "BC", "Country", 0x2c7a4b, 0xffe08a),
    ("emotion", "E", "Soft rock", 0xe85d9c, 0xffffff),
    ("chamber", "X", "Metal", 0x32323c, 0xe9e9ef),
    ("honey", "H", "90s R&B", 0xf0a81c, 0x3a1d00),
    ("jazz", "J", "Jazz", 0x1f5fae, 0xffe9b0),
    ("afrobank", "AB", "African music", 0x0f8a5f, 0xffd23f),
    ("circoloco", "CL", "House", 0xd4202a, 0xffffff),
    ("cocoteo", "CO", "Latin and reggaeton", 0x00a7a0, 0xfff0a8),
    ("dirty south", "DS", "Hip-hop classics", 0x6b3fa0, 0xffd23f),
    ("blues", "GB", "Blues", 0x2a4f9e, 0xcfe4ff),
    ("kal", "K", "Songs from everywhere", 0xff6a3d, 0xffffff),
    ("on-u", "ON", "Dub and reggae", 0x3d8a2e, 0xffe14a),
    ("stockyard", "SY", "Indie and electronic", 0x8a4b2a, 0xffe3c0),
    ("symphony", "S", "Classical", 0x4a3a7a, 0xf3e6c0),
    ("rap", "VR", "Hip-hop and rap", 0x202a4a, 0xff5f92),
    ("vcrr", "VR", "Hip-hop and rap", 0x202a4a, 0xff5f92),
    ("worldwide", "WW", "Jazz, house and more", 0x127ab8, 0xffffff),
    ("vault", "TV", "Dance and electronic", 0x4a4f5e, 0x8affc8),
    ("wipe", "TW", "Talk", 0x9a2f6b, 0xffffff),
    ("wktt", "WK", "Talk", 0x7a2020, 0xffffff),
];

fn face(name: &str) -> (Tile, &'static str) {
    let low = name.to_lowercase();
    if let Some(k) = KNOWN.iter().find(|k| low.contains(k.0)) {
        return (Tile { letters: k.1.into(), ground: k.3, ink: k.4 }, k.2);
    }
    let letters: String = name.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_alphanumeric()).take(2).collect::<String>().to_uppercase();
    let ground = [0x3a6ea5, 0xa5533a, 0x5a8a3a, 0x7a4aa5, 0xa58a2a][low.bytes().map(usize::from).sum::<usize>() % 5];
    (Tile { letters: if letters.is_empty() { "?".into() } else { letters }, ground, ink: 0xffffff }, "")
}

pub(super) fn open(a: &mut App) {
    a.radio = Browser { open: true, ahead: None };
    radio::watch(true);
}

impl Browser {
    /// What is shown: the view, with what was just asked for.
    fn now(&self, v: &View) -> (usize, bool, u8) {
        match self.ahead {
            Some((at, on, vol, when)) if when.elapsed().as_millis() < 1_500 => (at.min(v.stations.len().saturating_sub(1)), on, vol),
            _ => (v.at.min(v.stations.len().saturating_sub(1)), v.on, v.volume),
        }
    }

    fn input(&mut self, v: &View, act: u32) -> Option<Ask> {
        if act & BACK != 0 {
            self.open = false;
            return None;
        }
        let n = v.stations.len();
        if n == 0 || v.in_vehicle {
            return None;
        }
        let (mut at, mut on, mut vol) = self.now(v);
        let ask = if act & (RIGHT | NEXT_PAGE) != 0 {
            (at, on) = ((at + 1) % n, true);
            Ask::Play(at)
        } else if act & (LEFT | PREV_PAGE) != 0 {
            (at, on) = ((at + n - 1) % n, true);
            Ask::Play(at)
        } else if act & UP != 0 {
            vol = (vol + 1).min(10);
            Ask::Volume(vol)
        } else if act & DOWN != 0 {
            vol = vol.saturating_sub(1);
            Ask::Volume(vol)
        } else if act & CONFIRM != 0 {
            on = !on;
            if on { Ask::Play(at) } else { Ask::Off }
        } else {
            return None;
        };
        self.ahead = Some((at, on, vol, std::time::Instant::now()));
        Some(ask)
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.radio.open {
        return false;
    }
    if let Some(ask) = a.radio.input(&radio::view(), act) {
        radio::ask(ask);
    }
    if !a.radio.open {
        radio::watch(false);
    }
    true
}

pub(super) fn page(a: &mut App, notice: Option<String>) -> Page {
    draw(&a.radio, &radio::view(), notice)
}

fn draw(b: &Browser, v: &View, notice: Option<String>) -> Page {
    let (at, on, volume) = b.now(v);
    let on = on && !v.in_vehicle && !v.stations.is_empty();
    let faces: Vec<_> = v.stations.iter().map(|n| face(n)).collect();
    let (name, about) = if v.in_vehicle {
        (tr("In a vehicle"), tr("Use its own radio. This one plays on foot."))
    } else if v.stations.is_empty() {
        (tr("Radio"), tr("Looking for stations..."))
    } else if on {
        (v.stations[at].clone(), tr(faces[at].1))
    } else {
        (tr("Radio is off"), tr("Press A to turn it on"))
    };
    Page {
        radio: Some(Radio {
            on, name, about, volume,
            song: if on && at == v.at { v.song.clone() } else { String::new() },
            tiles: faces.into_iter().map(|f| f.0).collect(),
            chosen: at,
            hints: [tr(if on { "A  Turn off" } else { "A  Turn on" }), tr("B  Back")],
            keys: format!("\u{25c4} \u{25ba}  {}        \u{25b2} \u{25bc}  {}", tr("Station"), tr("Volume")),
            notice,
        }),
        ..Page::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dial() -> View {
        View { stations: ["Flash FM", "Vice City FM", "WKTT", "Some New Radio"].map(String::from).into(), at: 1, on: false, volume: 7, ..View::default() }
    }

    #[test]
    fn it_turns_on_and_off_and_goes_round_the_dial() {
        let mut b = Browser { open: true, ahead: None };
        let mut v = dial();
        assert_eq!(b.input(&v, CONFIRM), Some(Ask::Play(1)));
        // Shown at once, before the game answers; again turns it off.
        assert!(draw(&b, &v, None).radio.unwrap().on);
        assert_eq!(b.input(&v, CONFIRM), Some(Ask::Off));
        assert_eq!(b.input(&v, RIGHT), Some(Ask::Play(2)));
        assert_eq!(b.input(&v, RIGHT), Some(Ask::Play(3)));
        assert_eq!(b.input(&v, RIGHT), Some(Ask::Play(0)));
        assert_eq!(b.input(&v, LEFT), Some(Ask::Play(3)));
        for want in [8, 9, 10, 10] {
            assert_eq!(b.input(&v, UP), Some(Ask::Volume(want)));
        }
        v.in_vehicle = true;
        assert_eq!(b.input(&v, CONFIRM), None);
        assert!(!draw(&b, &v, None).radio.unwrap().on);
        assert!(b.input(&View::default(), RIGHT).is_none());
        b.input(&v, BACK);
        assert!(!b.open);
    }

    #[test]
    fn stations_have_tiles_known_or_not() {
        assert_eq!((face("Emotion 98.3").1, face("Vice City Rap Radio").0.letters.as_str(), face("Vice City FM").0.letters.as_str()), ("Soft rock", "VR", "VC"));
        assert_eq!(face("Some New Radio").0.letters, "SN");
        assert_eq!(face("").0.letters, "?");
        assert_eq!(draw(&Browser::default(), &dial(), None).radio.unwrap().tiles.len(), 4);
    }
}
