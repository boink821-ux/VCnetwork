//! The texts with his friends (crewpage.rs shows them). The script side
//! (shopchat.rs) writes both sides of them and does what he sends.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Me,
    Friend,
    /// "Mandy joined you".
    Note,
}

/// A small picture at the end of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sticker { None, Kiss, Eyes, Heart, Lips, Laugh, Beer }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub who: Who,
    pub text: &'static str,
    pub sticker: Sticker,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contact {
    pub name: &'static str,
    pub photo: Option<PathBuf>,
    pub status: &'static str,
    /// With him, or on the way.
    pub near: bool,
    pub lines: Vec<Line>,
    /// What he can send now: a number of the script's, and its words.
    pub replies: Vec<(u8, &'static str)>,
    pub unread: u32,
    pub typing: bool,
}

pub type View = Vec<Contact>;

static VIEW: Mutex<Option<Arc<View>>> = Mutex::new(None);
static SENT: Mutex<Option<(usize, u8)>> = Mutex::new(None);
static OPEN: Mutex<Option<usize>> = Mutex::new(None);

pub fn publish(next: View) {
    {
        let mut view = VIEW.lock().unwrap_or_else(|e| e.into_inner());
        if view.as_deref() == Some(&next) {
            return;
        }
        *view = Some(Arc::new(next));
    }
    // (Never while VIEW is held.)
    super::super::phoneapp::refresh();
}

pub fn view() -> Arc<View> {
    VIEW.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

pub fn unread() -> u32 {
    view().iter().map(|c| c.unread).sum()
}

/// The thread on the phone's screen.
pub fn show(thread: Option<usize>) {
    *OPEN.lock().unwrap_or_else(|e| e.into_inner()) = thread;
}

pub fn shown() -> Option<usize> {
    if !super::phone_page_open() {
        return None;
    }
    *OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn send(to: usize, reply: u8) {
    *SENT.lock().unwrap_or_else(|e| e.into_inner()) = Some((to, reply));
}

pub fn take_sent() -> Option<(usize, u8)> {
    SENT.lock().unwrap_or_else(|e| e.into_inner()).take()
}
