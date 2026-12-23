//! The casino's sounds, all made here from tones and noise: no files. A
//! small mixer adds up what is playing; the speaker (windows) is only open
//! while there is something to hear.

pub const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// The cursor moved.
    Move,
    /// Something chosen.
    Pick,
    /// Not possible.
    No,
    /// Chips bought, bet or paid out.
    Chips,
    /// A reel passes a stop.
    Tick,
    /// A reel stops.
    Stop,
    Card,
    /// The bet back, a win, a win of 10 bets or more, five flamingos.
    Even,
    Win,
    Big,
    Jackpot,
    Lose,
    /// The high roller room opens.
    Unlock,
    /// The horses: called to the post, off, a hoof beat, the crowd.
    Post,
    Off,
    Hoof,
    Crowd,
}

pub const ALL: [Sound; 17] = [Sound::Move, Sound::Pick, Sound::No, Sound::Chips, Sound::Tick, Sound::Stop, Sound::Card, Sound::Even, Sound::Win, Sound::Big, Sound::Jackpot, Sound::Lose, Sound::Unlock, Sound::Post, Sound::Off, Sound::Hoof, Sound::Crowd];

struct Wave(Vec<f32>);

impl Wave {
    fn new(seconds: f32) -> Wave {
        Wave(vec![0.0; (seconds * RATE as f32) as usize])
    }

    /// A struck tone from `at`: quick to start, dying away over `long`. The
    /// overtones make it a bell (`bright` how much of them).
    fn bell(&mut self, at: f32, hz: f32, long: f32, loud: f32, bright: f32) {
        let from = (at * RATE as f32) as usize;
        let n = ((long * RATE as f32) as usize).min(self.0.len().saturating_sub(from));
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            let fade = (1.0 - i as f32 / n as f32).min(1.0);
            let gain = (t / 0.003).min(1.0) * (-4.5 * t / long).exp() * fade;
            let w = std::f32::consts::TAU * hz * t;
            self.0[from + i] += loud * gain * (w.sin() + bright * (0.5 * (2.0 * w).sin() * (-3.0 * t / long).exp() + 0.3 * (2.76 * w).sin() * (-9.0 * t / long).exp()));
        }
    }

    /// Noise, softened (`dull` 0..1), dying away: a card, a click.
    fn noise(&mut self, at: f32, long: f32, loud: f32, dull: f32) {
        let from = (at * RATE as f32) as usize;
        let n = ((long * RATE as f32) as usize).min(self.0.len().saturating_sub(from));
        let (mut seed, mut last) = (0x2545_f491u32 ^ from as u32, 0.0);
        for i in 0..n {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let v = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            last = last * dull + v * (1.0 - dull);
            let k = i as f32 / n as f32;
            self.0[from + i] += loud * last * (k * 25.0).min(1.0) * (1.0 - k).powi(3);
        }
    }

    /// A tone sliding from one pitch to another.
    fn slide(&mut self, at: f32, hz: (f32, f32), long: f32, loud: f32) {
        let from = (at * RATE as f32) as usize;
        let n = ((long * RATE as f32) as usize).min(self.0.len().saturating_sub(from));
        let mut phase = 0.0f32;
        for i in 0..n {
            let k = i as f32 / n as f32;
            phase += std::f32::consts::TAU * (hz.0 + (hz.1 - hz.0) * k) / RATE as f32;
            self.0[from + i] += loud * phase.sin() * (k * 30.0).min(1.0) * (1.0 - k).powi(2);
        }
    }
}

/// Notes by their number (69 is A at 440).
fn note(n: i32) -> f32 {
    440.0 * 2f32.powf((n - 69) as f32 / 12.0)
}

fn tune(w: &mut Wave, at: f32, every: f32, notes: &[i32], long: f32, loud: f32) {
    for (i, n) in notes.iter().enumerate() {
        w.bell(at + i as f32 * every, note(*n), long, loud, 0.6);
    }
}

fn make(s: Sound) -> Vec<f32> {
    let mut w;
    match s {
        Sound::Move => {
            w = Wave::new(0.05);
            w.bell(0.0, 1250.0, 0.05, 0.10, 0.2);
        }
        Sound::Pick => {
            w = Wave::new(0.14);
            w.bell(0.0, 880.0, 0.1, 0.14, 0.3);
            w.bell(0.045, 1320.0, 0.09, 0.14, 0.3);
        }
        Sound::No => {
            w = Wave::new(0.22);
            w.slide(0.0, (230.0, 170.0), 0.2, 0.22);
        }
        Sound::Chips => {
            // Chips stacked: four clicks with a ring to each.
            w = Wave::new(0.42);
            for (i, hz) in [2350.0, 2700.0, 2500.0, 3050.0].into_iter().enumerate() {
                let at = i as f32 * 0.065;
                w.noise(at, 0.02, 0.28, 0.2);
                w.bell(at, hz, 0.14, 0.11, 0.8);
            }
        }
        Sound::Tick => {
            w = Wave::new(0.03);
            w.noise(0.0, 0.018, 0.16, 0.55);
            w.bell(0.0, 720.0, 0.025, 0.05, 0.0);
        }
        Sound::Stop => {
            w = Wave::new(0.16);
            w.noise(0.0, 0.05, 0.4, 0.7);
            w.slide(0.0, (190.0, 85.0), 0.13, 0.5);
        }
        Sound::Card => {
            w = Wave::new(0.1);
            w.noise(0.0, 0.085, 0.5, 0.45);
            w.noise(0.055, 0.03, 0.25, 0.75);
        }
        Sound::Even => {
            w = Wave::new(0.3);
            tune(&mut w, 0.0, 0.09, &[76, 79], 0.2, 0.15);
        }
        Sound::Win => {
            w = Wave::new(0.95);
            tune(&mut w, 0.0, 0.09, &[72, 76, 79, 84], 0.5, 0.17);
        }
        Sound::Big => {
            w = Wave::new(2.2);
            tune(&mut w, 0.0, 0.085, &[72, 76, 79, 84, 79, 84, 88, 91], 0.55, 0.16);
            for n in [72, 79, 84, 88] {
                w.bell(0.78, note(n), 1.35, 0.11, 0.5);
            }
        }
        Sound::Jackpot => {
            w = Wave::new(5.2);
            for r in 0..4 {
                let up = [0, 2, 4, 7][r as usize];
                tune(&mut w, r as f32 * 0.72, 0.09, &[72 + up, 76 + up, 79 + up, 84 + up, 79 + up, 84 + up, 88 + up], 0.5, 0.15);
            }
            for i in 0..46 {
                // The old bell on top of the machine.
                w.bell(0.3 + i as f32 * 0.075, 1975.0, 0.12, 0.05, 1.0);
            }
            for n in [67, 76, 79, 84, 91] {
                w.bell(2.95, note(n), 2.2, 0.12, 0.5);
            }
        }
        Sound::Lose => {
            w = Wave::new(0.5);
            w.bell(0.0, note(60), 0.28, 0.16, 0.2);
            w.bell(0.15, note(55), 0.35, 0.16, 0.2);
        }
        Sound::Unlock => {
            w = Wave::new(2.0);
            w.slide(0.0, (220.0, 880.0), 0.45, 0.14);
            for (i, n) in [69, 73, 76, 81].into_iter().enumerate() {
                w.bell(0.4 + i as f32 * 0.05, note(n), 1.4, 0.13, 0.5);
            }
        }
        Sound::Post => {
            w = Wave::new(1.3);
            tune(&mut w, 0.0, 0.11, &[67, 72, 76, 79, 79, 79, 76, 79], 0.3, 0.16);
        }
        Sound::Off => {
            w = Wave::new(0.9);
            for i in 0..7 {
                w.bell(i as f32 * 0.07, 1480.0, 0.3, 0.09, 1.0);
            }
        }
        Sound::Hoof => {
            // Three beats close together: a gallop.
            w = Wave::new(0.2);
            for (i, loud) in [0.2, 0.26, 0.32].into_iter().enumerate() {
                let at = i as f32 * 0.045;
                w.noise(at, 0.03, loud, 0.85);
                w.slide(at, (150.0, 70.0), 0.055, loud);
            }
        }
        Sound::Crowd => {
            // A stand full of people, up and away again.
            w = Wave::new(4.2);
            for i in 0..40 {
                let at = i as f32 * 0.09;
                let loud = 0.10 * (std::f32::consts::PI * (i as f32 + 1.0) / 42.0).sin();
                w.noise(at, 0.55, loud * 3.0, 0.78);
            }
        }
    }
    w.0
}

const VOICES: usize = 14;

pub struct Mixer {
    made: Vec<Vec<f32>>,
    /// The sound (its place in [`ALL`]) and how much of it has been heard.
    playing: Vec<(usize, usize)>,
}

impl Mixer {
    pub fn new() -> Mixer {
        Mixer { made: ALL.iter().map(|s| make(*s)).collect(), playing: Vec::new() }
    }

    pub fn play(&mut self, s: Sound) {
        let Some(i) = ALL.iter().position(|x| *x == s) else { return };
        if self.playing.len() >= VOICES {
            self.playing.remove(0);
        }
        self.playing.push((i, 0));
    }

    pub fn quiet(&self) -> bool {
        self.playing.is_empty()
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn hush(&mut self) {
        self.playing.clear();
    }

    /// The next samples, one channel.
    pub fn fill(&mut self, out: &mut [i16]) {
        for v in out.iter_mut() {
            let mut sum = 0.0;
            for (s, at) in &mut self.playing {
                if let Some(x) = self.made[*s].get(*at) {
                    sum += x;
                }
                *at += 1;
            }
            // Many at once bend instead of cracking.
            *v = (f32::tanh(sum) * 26_000.0) as i16;
        }
        let made = &self.made;
        self.playing.retain(|(s, at)| *at < made[*s].len());
    }
}

#[cfg(windows)]
pub mod speaker {
    //! The mixer on the PC's sound output, beside the game's own.

    use super::{Mixer, RATE, Sound};
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
    use std::time::Duration;
    use windows_sys::Win32::Media::Audio::*;

    /// Five parts of 20 ms are kept ahead.
    const PART: usize = RATE as usize / 50;
    const PARTS: usize = 5;
    const HEAD: u32 = size_of::<WAVEHDR>() as u32;

    struct Out {
        device: HWAVEOUT,
        heads: Box<[WAVEHDR; PARTS]>,
        _bytes: Box<[[i16; PART]; PARTS]>,
    }

    impl Out {
        fn open() -> Option<Out> {
            let format = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
            let mut device: HWAVEOUT = std::ptr::null_mut();
            // SAFETY: plain calls; the buffers and headers are boxed and
            // outlive the device, which Drop closes first.
            unsafe {
                if waveOutOpen(&mut device, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) != 0 {
                    return None;
                }
                let mut bytes = Box::new([[0i16; PART]; PARTS]);
                let mut heads: Box<[WAVEHDR; PARTS]> = Box::new(std::mem::zeroed());
                for (h, b) in heads.iter_mut().zip(bytes.iter_mut()) {
                    h.lpData = b.as_mut_ptr().cast();
                    h.dwBufferLength = (PART * 2) as u32;
                    waveOutPrepareHeader(device, h, HEAD);
                    h.dwFlags |= WHDR_DONE;
                }
                Some(Out { device, heads, _bytes: bytes })
            }
        }

        /// Fills every part that has been heard; true while one is out.
        fn feed(&mut self, mixer: &mut Mixer) -> bool {
            let mut out = false;
            for h in self.heads.iter_mut() {
                // SAFETY: the driver sets the flag when it is done with the
                // part; until then it is not touched.
                unsafe {
                    if (&raw const h.dwFlags).read_volatile() & WHDR_DONE != 0 && !mixer.quiet() {
                        mixer.fill(std::slice::from_raw_parts_mut(h.lpData.cast::<i16>(), PART));
                        h.dwFlags &= !WHDR_DONE;
                        if waveOutWrite(self.device, h, HEAD) != 0 {
                            h.dwFlags |= WHDR_DONE;
                            mixer.hush();
                        }
                    }
                    out |= (&raw const h.dwFlags).read_volatile() & WHDR_DONE == 0;
                }
            }
            out
        }
    }

    impl Drop for Out {
        fn drop(&mut self) {
            // SAFETY: our device; the buffers are freed after this.
            unsafe {
                waveOutReset(self.device);
                for h in self.heads.iter_mut() {
                    waveOutUnprepareHeader(self.device, h, HEAD);
                }
                waveOutClose(self.device);
            }
        }
    }

    fn run(from: &Receiver<Sound>) {
        let mut mixer = Mixer::new();
        while let Ok(first) = from.recv() {
            let Some(mut out) = Out::open() else { continue };
            mixer.play(first);
            let mut idle = 0;
            // Closed after two seconds with nothing to hear.
            while idle < 400 {
                match from.recv_timeout(Duration::from_millis(5)) {
                    Ok(s) => mixer.play(s),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                while let Ok(s) = from.try_recv() {
                    mixer.play(s);
                }
                idle = if out.feed(&mut mixer) || !mixer.quiet() { 0 } else { idle + 1 };
            }
        }
    }

    pub fn start() -> Sender<Sound> {
        let (to, from) = channel();
        let _ = std::thread::Builder::new().name("casino sound".into()).spawn(move || run(&from));
        to
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_heard_ends_and_never_cracks() {
        for s in ALL {
            let w = make(s);
            let top = w.iter().fold(0f32, |a, b| a.max(b.abs()));
            assert!((0.05..0.95).contains(&top), "{s:?} {top}");
            // It starts and ends at nothing, so there is no click.
            assert!(w[0].abs() < 0.03 && w[w.len() - 1].abs() < 0.02, "{s:?} {} {}", w[0], w[w.len() - 1]);
            let mut m = Mixer::new();
            m.play(s);
            let mut out = [0i16; 882];
            for _ in 0..w.len() / 882 + 1 {
                m.fill(&mut out);
            }
            assert!(m.quiet(), "{s:?}");
            m.fill(&mut out);
            assert!(out.iter().all(|v| *v == 0));
        }
    }

    #[test]
    fn too_many_at_once_drop_the_oldest() {
        let mut m = Mixer::new();
        for _ in 0..200 {
            m.play(Sound::Big);
        }
        assert_eq!(m.playing.len(), VOICES);
        let mut out = vec![0i16; 4410];
        m.fill(&mut out);
        assert!(out.iter().all(|v| v.unsigned_abs() <= 26_000));
    }

    /// `CASINO_PICTURES=<folder>`: all of them one after another, to hear.
    #[test]
    fn a_tape_of_them() {
        let Some(to) = std::env::var_os("CASINO_PICTURES") else { return };
        let mut m = Mixer::new();
        let mut tape: Vec<i16> = Vec::new();
        let mut run = |m: &mut Mixer, seconds: f32| {
            let mut out = vec![0i16; (seconds * RATE as f32) as usize];
            m.fill(&mut out);
            tape.extend(out);
        };
        // A bet, a spin with its three stops, a win; cards; a lost hand; the jackpot; the room.
        m.play(Sound::Chips);
        run(&mut m, 0.5);
        for i in 0..26 {
            m.play(Sound::Tick);
            if [11, 18, 25].contains(&i) {
                m.play(Sound::Stop);
            }
            run(&mut m, 0.05 + i as f32 * 0.0015);
        }
        m.play(Sound::Win);
        run(&mut m, 1.5);
        for _ in 0..4 {
            m.play(Sound::Card);
            run(&mut m, 0.33);
        }
        m.play(Sound::Lose);
        run(&mut m, 1.1);
        m.play(Sound::Big);
        run(&mut m, 2.6);
        m.play(Sound::Jackpot);
        run(&mut m, 5.6);
        m.play(Sound::Unlock);
        run(&mut m, 2.2);
        let bytes: Vec<u8> = tape.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + bytes.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes()));
        wav.extend([RATE, RATE * 2].iter().flat_map(|v| v.to_le_bytes()));
        wav.extend([2u16, 16].iter().flat_map(|v| v.to_le_bytes()));
        wav.extend(b"data");
        wav.extend((bytes.len() as u32).to_le_bytes());
        wav.extend(bytes);
        std::fs::write(std::path::Path::new(&to).join("casino-sounds.wav"), wav).unwrap();
    }
}
