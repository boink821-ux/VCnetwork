//! The casino on the phone, as a mod of its own. It has its own
//! file, icon, games and pages. The phone itself (its home grid, screen and
//! buttons) and the money belong to PandaMart, which this mod finds in the
//! game and asks through its table of functions. Without it, it does nothing.

#![cfg_attr(not(windows), allow(dead_code))]

mod app;
mod blackjack;
mod draw;
mod horses;
mod rng;
mod slots;
mod sound;
#[cfg(windows)]
mod host;
#[cfg(windows)]
#[path = "../../../crates/larp-gpu/src/phonescreen/text.rs"]
mod text;
#[cfg(not(windows))]
#[path = "../../../crates/phonemod-gpu/src/phonescreen/text.rs"]
mod text;
