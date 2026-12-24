//! Chapter 1 Forever, a mod of its own beside VC Network. On a Chapter 1 save it
//! answers yes when a script asks whether a later chapter's flag is set, and
//! gives the save what the story would: tags, phone apps, the BuckMe account.
//! What it gives is saved with the game.

#![cfg_attr(not(windows), allow(dead_code))]

mod flags;
mod later;
#[cfg(windows)]
mod bank;
#[cfg(windows)]
mod host;
#[cfg(windows)]
mod phone;
#[cfg(windows)]
#[path = "../../../crates/phonemod-hle/src/title.rs"]
#[allow(dead_code)]
mod title;
