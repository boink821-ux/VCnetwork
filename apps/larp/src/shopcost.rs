//! What the mod's work costs the game, for the log: once a minute the
//! milliseconds a second spent in each part. (Players of the first PandaMart
//! wrote of lost frames; nothing in the log could tell where: 2026-12-23.)

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct Part {
    name: &'static str,
    runs: u64,
    spent: Duration,
    worst: Duration,
}

static PARTS: Mutex<(Vec<Part>, Option<Instant>)> = Mutex::new((Vec::new(), None));

fn add(name: &'static str, took: Duration, weight: u32) {
    // (Never waited for: a run lost to the log costs nothing.)
    let Ok(mut g) = PARTS.try_lock() else { return };
    g.1.get_or_insert_with(Instant::now);
    let i = g.0.iter().position(|p| p.name == name).unwrap_or_else(|| {
        g.0.push(Part { name, runs: 0, spent: Duration::ZERO, worst: Duration::ZERO });
        g.0.len() - 1
    });
    let p = &mut g.0[i];
    p.runs += u64::from(weight);
    p.spent += took * weight;
    p.worst = p.worst.max(took);
}

/// Times one part until dropped.
pub(crate) struct Span(&'static str, Instant);

pub(crate) fn span(name: &'static str) -> Span {
    Span(name, Instant::now())
}

impl Drop for Span {
    fn drop(&mut self) {
        add(self.0, self.1.elapsed(), 1);
    }
}

/// The shop's work runs several times a frame: a long pause between two runs is
/// a frame that hung ("it lag spiked a minute ago", 2026-12-23), and a long run
/// is one the mod itself held up. Each is told with the moment it happened.
struct Beats {
    ended: Option<Instant>,
    /// Hangs since the last report, and the longest.
    count: u32,
    worst: Duration,
    told: Option<Instant>,
}

static BEATS: Mutex<Beats> = Mutex::new(Beats { ended: None, count: 0, worst: Duration::ZERO, told: None });
const HANG: Duration = Duration::from_millis(80);
/// Longer than this is a pause or a load, no hang.
const PAUSED: Duration = Duration::from_secs(4);
const OURS: Duration = Duration::from_millis(15);

fn hung(gap: Duration) -> bool {
    gap >= HANG && gap < PAUSED
}

pub(crate) struct Beat(Instant);

pub(crate) fn beat() -> Beat {
    let now = Instant::now();
    if let Ok(mut b) = BEATS.try_lock()
        && let Some(gap) = b.ended.map(|t| now.saturating_duration_since(t)).filter(|g| hung(*g))
    {
        b.count += 1;
        b.worst = b.worst.max(gap);
        // (The gap ends here: told once for it.)
        b.ended = Some(now);
        if b.told.is_none_or(|t| now >= t + Duration::from_secs(1)) {
            b.told = Some(now);
            drop(b);
            tracing::info!("cost: the game hung for {} ms outside the mod's scripts", gap.as_millis());
        }
    }
    Beat(now)
}

impl Drop for Beat {
    fn drop(&mut self) {
        let (now, took) = (Instant::now(), self.0.elapsed());
        if let Ok(mut b) = BEATS.try_lock() {
            b.ended = Some(now);
        }
        if took >= OURS {
            tracing::info!("cost: the mod's scripts held the game up for {} ms", took.as_millis());
        }
    }
}

/// The steps of one run of the shop's work, each until the next begins: one
/// run in `EVERY` is looked at, the others cost nothing.
const EVERY: u32 = 16;
static RUNS: AtomicU32 = AtomicU32::new(0);
thread_local! {
    static STEP: std::cell::Cell<Option<(&'static str, Instant)>> = const { std::cell::Cell::new(None) };
}

pub(crate) struct Steps(bool);

pub(crate) fn steps() -> Steps {
    let looked = RUNS.fetch_add(1, Ordering::Relaxed) % EVERY == 0 && STEP.get().is_none();
    if looked {
        STEP.set(Some(("start", Instant::now())));
    }
    Steps(looked)
}

pub(crate) fn step(name: &'static str) {
    if let Some((was, since)) = STEP.get() {
        let now = Instant::now();
        add(was, now - since, EVERY);
        STEP.set(Some((name, now)));
    }
}

impl Drop for Steps {
    fn drop(&mut self) {
        if self.0 && let Some((was, since)) = STEP.take() {
            add(was, since.elapsed(), EVERY);
        }
    }
}

fn line(parts: &[Part], over: Duration) -> String {
    let s = over.as_secs_f64().max(0.001);
    let mut parts = parts.to_vec();
    parts.sort_by_key(|p| std::cmp::Reverse(p.spent));
    parts
        .iter()
        .take(10)
        .map(|p| format!("{} {:.2} ms/s ({:.0}/s, longest {:.2} ms)", p.name, p.spent.as_secs_f64() * 1000.0 / s, p.runs as f64 / s, p.worst.as_secs_f64() * 1000.0))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The time since the last report, told and forgotten.
pub(crate) fn report() {
    let (parts, since) = {
        let mut g = PARTS.lock().unwrap_or_else(|e| e.into_inner());
        (std::mem::take(&mut g.0), g.1.take())
    };
    if let Some(since) = since {
        tracing::info!("cost: {}", line(&parts, since.elapsed()));
    }
    let (count, worst) = {
        let mut b = BEATS.lock().unwrap_or_else(|e| e.into_inner());
        (std::mem::take(&mut b.count), std::mem::take(&mut b.worst))
    };
    if count > 0 {
        tracing::info!("cost: {count} hangs of the game, the longest {} ms", worst.as_millis());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hang_is_no_frame_and_no_pause() {
        let ms = Duration::from_millis;
        assert_eq!([16, 50, 80, 400, 4_000, 60_000].map(|t| hung(ms(t))), [false, false, true, true, false, false]);
    }

    #[test]
    fn the_dearest_part_comes_first() {
        let p = |name, ms| Part { name, runs: 120, spent: Duration::from_millis(ms), worst: Duration::from_millis(1) };
        let l = line(&[p("small", 30), p("big", 600)], Duration::from_secs(60));
        assert!(l.starts_with("big 10.00 ms/s (2/s, longest 1.00 ms); small 0.50 ms/s"), "{l}");
    }
}
