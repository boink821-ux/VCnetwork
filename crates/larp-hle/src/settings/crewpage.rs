//! Messages: everybody he texts, a thread each.

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, UP, shop, tr};
use larp_gpu::phonescreen::{AppIcon, Bubble, Chat, ChatRow, Side};
use shop::chat::{self, Contact, Sticker, Who};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum At {
    #[default]
    List,
    Thread(usize),
}

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    at: At,
    list: usize,
    reply: usize,
}

pub(super) fn open(a: &mut App) {
    // (At the one who wrote.)
    let list = chat::view().iter().position(|c| c.unread > 0).unwrap_or(0);
    a.crew = Browser { open: true, list, ..Browser::default() };
}

/// In this one's thread.
pub(super) fn open_at(a: &mut App, i: usize) {
    a.crew = Browser { open: true, at: At::Thread(i), list: i, ..Browser::default() };
    chat::show(Some(i));
}

#[derive(Debug, PartialEq)]
enum Does {
    Nothing,
    Send(usize, u8),
}

impl Browser {
    fn input(&mut self, view: &[Contact], act: u32) -> Does {
        let moves = UP | DOWN | LEFT | RIGHT | PREV_PAGE | NEXT_PAGE;
        let step = |at: usize, n: usize| if act & (UP | LEFT | PREV_PAGE) != 0 { (at + n - 1) % n } else { (at + 1) % n };
        match self.at {
            At::List => {
                if act & BACK != 0 {
                    self.open = false;
                } else if act & moves != 0 && !view.is_empty() {
                    self.list = step(self.list, view.len());
                } else if act & CONFIRM != 0 && self.list < view.len() {
                    (self.at, self.reply) = (At::Thread(self.list), 0);
                }
            }
            At::Thread(i) => {
                let Some(c) = view.get(i) else {
                    self.at = At::List;
                    return Does::Nothing;
                };
                if act & BACK != 0 {
                    self.at = At::List;
                } else if act & moves != 0 && !c.replies.is_empty() {
                    self.reply = step(self.reply.min(c.replies.len() - 1), c.replies.len());
                } else if act & CONFIRM != 0 && !c.typing && let Some(r) = c.replies.get(self.reply) {
                    self.reply = 0;
                    return Does::Send(i, r.0);
                }
            }
        }
        Does::Nothing
    }

    fn thread(&self) -> Option<usize> {
        match self.at {
            At::Thread(i) if self.open => Some(i),
            _ => None,
        }
    }
}

pub(super) enum After {
    No,
    Done,
}

pub(super) fn act(a: &mut App, act: u32) -> After {
    if !a.crew.open {
        return After::No;
    }
    let view = chat::view();
    let does = a.crew.input(&view, act);
    chat::show(a.crew.thread());
    match does {
        Does::Send(to, reply) => {
            chat::send(to, reply);
            tracing::info!("phone shop: text {reply} to {}", view[to].name);
        }
        Does::Nothing => {}
    }
    After::Done
}

fn icon(s: Sticker) -> Option<AppIcon> {
    Some(match s {
        Sticker::None => return None,
        Sticker::Kiss => AppIcon::EmKiss,
        Sticker::Eyes => AppIcon::EmEyes,
        Sticker::Heart => AppIcon::EmHeart,
        Sticker::Lips => AppIcon::EmLips,
        Sticker::Laugh => AppIcon::EmLaugh,
        Sticker::Beer => AppIcon::EmBeer,
    })
}

fn last(c: &Contact) -> String {
    c.lines.iter().rev().find(|l| l.who != Who::Note).map_or_else(String::new, |l| tr(l.text))
}

pub(super) fn page(a: &mut App) -> Page {
    draw(&a.crew, &chat::view())
}

fn draw(b: &Browser, view: &[Contact]) -> Page {
    let list = || view.iter().map(|c| ChatRow { name: c.name.into(), photo: c.photo.clone(), status: tr(c.status), near: c.near, last: if c.typing { tr("typing...") } else { last(c) }, unread: c.unread }).collect();
    let chat = match b.at {
        At::Thread(i) if i < view.len() => {
            let c = &view[i];
            let mut bubbles: Vec<Bubble> = c.lines.iter().map(|l| Bubble { side: match l.who { Who::Me => Side::Mine, Who::Friend => Side::Theirs, Who::Note => Side::Note }, text: tr(l.text), sticker: icon(l.sticker) }).collect();
            if c.typing {
                bubbles.push(Bubble { side: Side::Theirs, text: "...".into(), sticker: None });
            }
            Chat { rows: list(), chosen: i, thread: true, bubbles, replies: c.replies.iter().map(|r| tr(r.1)).collect(), reply: b.reply.min(c.replies.len().saturating_sub(1)), hints: [tr("A  Send"), tr("B  Back")] }
        }
        _ => Chat { rows: list(), chosen: b.list.min(view.len().saturating_sub(1)), hints: [tr("A  Open chat"), tr("B  Back")], ..Chat::default() },
    };
    Page { chat: Some(chat), ..Page::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn friends() -> Vec<Contact> {
        let c = |name, unread| Contact { name, photo: None, status: "Available", near: false, lines: vec![], replies: vec![(3, "Come hang out"), (5, "Nothing")], unread, typing: false };
        vec![c("Mandy", 0), c("Cal", 1)]
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`, `LARP_CHAT_PHOTOS=<folder>`: Juan's texts.
    #[cfg(target_os = "linux")]
    #[test]
    fn juan_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let dir = std::env::var_os("LARP_CHAT_PHOTOS").map(std::path::PathBuf::from).unwrap_or_default();
        let l = |who, text| chat::Line { who, text, sticker: Sticker::None };
        let c = |name, file: &str, status, last, replies, unread| Contact { name, photo: Some(dir.join(format!("{file}.png"))), status, near: false, lines: vec![l(Who::Friend, last)], replies, unread, typing: false };
        let drugs = || ["Weed", "Purple Dank", "Shrooms", "Pills", "Acid", "Molly", "Crystal", "Cocaine"].iter().enumerate().map(|(i, &n)| (i as u8, n)).collect::<Vec<_>>();
        let mut v = vec![c("Pete", "pete", "Flies at night", "smooth. just like 82", vec![], 0), c("Mandy", "42470004", "Available", "always busy missing you", vec![], 0), c("Cal", "42470005", "Available", "bro i found a lizard", vec![], 0), c("Dunk", "dunk", "Available", "yo", vec![], 0), c("Vicki", "vicki", "Available", "kid is asleep. talk quiet", vec![], 0), c("Lucia", "lucia", "Mad at you", "dont text me", vec![], 0), c("Juan Gomez", "juan", "Cartel contact", "113g of crystal is there. check your stash", drugs(), 1)];
        let show = |name: &str, b: Browser, v: &[Contact]| {
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(&draw(&b, v), 512, 1024).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("juan-{name}.raw")), raw).unwrap();
        };
        let at = |at, reply| Browser { open: true, at, list: 6, reply, ..Browser::default() };
        show("1", at(At::List, 0), &v);
        v[6].lines = vec![l(Who::Friend, "its juan. you need supplies you text me. nobody else"), l(Who::Friend, "what you need")];
        show("2", at(At::Thread(6), 6), &v);
        v[6].lines.extend([l(Who::Me, "Crystal"), l(Who::Friend, "i got that. how much you want")]);
        v[6].replies = vec![(40, "Ounce, 28g: $2,128"), (41, "Quarter pound, 113g: $8,158"), (42, "Pound, 453g: $30,985"), (43, "Kilo, 1,000g: $64,600"), (50, "Something else")];
        show("3", at(At::Thread(6), 1), &v);
        v[6].lines.extend([l(Who::Me, "Quarter pound, 113g: $8,158"), l(Who::Friend, "good. its in your stash in 2 minutes"), l(Who::Friend, "anything else")]);
        v[6].replies = drugs();
        show("4", at(At::Thread(6), 0), &v);
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`, `LARP_CHAT_PHOTOS=<folder>`: Lucia's texts.
    #[cfg(target_os = "linux")]
    #[test]
    fn lucia_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let dir = std::env::var_os("LARP_CHAT_PHOTOS").map(std::path::PathBuf::from).unwrap_or_default();
        let l = |who, text| chat::Line { who, text, sticker: Sticker::None };
        let c = |name, file: &str, status, last| Contact { name, photo: Some(dir.join(format!("{file}.png"))).filter(|p| p.is_file()), status, near: false, lines: vec![l(Who::Friend, last)], replies: vec![], unread: 0, typing: false };
        let mut v = vec![c("Brian", "brian", "Has work for you", "you got a boat?"), c("Mandy", "mandy", "Available", "always busy missing you"), c("Cal", "cal", "Available", "bro i found a lizard"), c("Dunk", "dunk", "Available", "yo"), c("Vicki", "vicki", "Available", "kid is asleep. talk quiet"), c("DWNPLY", "dwnply", "Available", "new shoes drop friday"), c("Juan Gomez", "juan", "Cartel contact", "anything else"), c("Lucia", "lucia", "Available", "")];
        let show = |name: &str, at, v: &[Contact]| {
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(&draw(&Browser { open: true, at, list: 7, reply: 0 }, v), 512, 1024).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("lucia-{name}.raw")), raw).unwrap();
        };
        v[7].lines.clear();
        v[7].replies = vec![(0, "Break up with Lucia")];
        show("1", At::List, &v);
        show("2", At::Thread(7), &v);
        v[7].replies.clear();
        v[7].lines = vec![l(Who::Me, "Dang Lu you gained a lot of weight eating honeybuns in prison, I dont think i can do this anymore take care of Little Tomato for me."), l(Who::Friend, "WTF ARE YOU SERIOUS!!!!!!"), l(Who::Note, "You blocked Lucia")];
        v[7].status = "Blocked";
        show("3", At::Thread(7), &v);
        show("4", At::List, &v);
        // (Nine: more than fit at once.)
        v.push(c("Raymond", "tyrone", "Selling at La Casita", "cash goes on the counter. come get it when you want"));
        v[8].unread = 3;
        let all = "Morning. Your businesses made $92,350, it's in your bank. Vice Dock $12,400, The Rusty Anchor $9,800, Dynamix Fitness $8,000, The Vault $7,900, Riverbank Waterside Bar $7,400, Paradise Garage $6,900, Electric Boulevard $6,200, Empowered Electronics $5,900, 24/7 Bayside $5,300, Thorpe Adventures $4,600, Liquor Store NW 1st $4,400, PeeWee's Belville $4,250, Salon Belle $3,800, VC Network $3,000.";
        v.push(c("Accountant", "accountant", "Keeps your books", all));
        v[9].lines.insert(0, l(Who::Friend, "Morning. Thorpe Adventures made $4,600. It's in your bank."));
        show("books", At::Thread(9), &v);
        v[9].lines.truncate(1);
        show("books1", At::Thread(9), &v);
        for list in [0, 8] {
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(&draw(&Browser { open: true, list, ..Browser::default() }, &v), 512, 1024).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("lucia-nine{list}.raw")), raw).unwrap();
        }
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`, `LARP_CHAT_PHOTOS=<folder>`: the list and Brian's thread.
    #[cfg(target_os = "linux")]
    #[test]
    fn message_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let dir = std::env::var_os("LARP_CHAT_PHOTOS").map(std::path::PathBuf::from).unwrap_or_default();
        let l = |who, text| chat::Line { who, text, sticker: Sticker::None };
        let c = |name, file: &str, status, last, unread| Contact { name, photo: Some(dir.join(format!("{file}.png"))).filter(|p| p.is_file()), status, near: false, lines: vec![l(Who::Friend, last)], replies: vec![], unread, typing: false };
        let mut v = vec![c("Brian", "brian", "Has work for you", "got the plane gassed up. you got a boat?", 1), c("Mandy", "42470004", "Available", "always busy missing you", 0), c("Cal", "42470005", "Available", "theyre robbing the lab in key lento bro hurry", 1), c("Dunk", "dunk", "Available", "yo", 0), c("Vicki", "vicki", "Available", "kid is asleep. talk quiet", 0), c("DWNPLY", "dwnply", "Available", "new shoes drop friday. i got you a pair", 1), c("Juan Gomez", "juan", "Cartel contact", "anything else", 0)];
        let show = |name: &str, p: &Page| {
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(p, 512, 1024).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("messages-{name}.raw")), raw).unwrap();
        };
        show("list", &draw(&Browser { open: true, list: 0, ..Browser::default() }, &v));
        v[0].lines = vec![l(Who::Me, "Rent me the lab, $5,000 a day"), l(Who::Note, "You're renting the Acid Lab"), l(Who::Friend, "its yours. dont burn it down"), l(Who::Friend, "got the plane gassed up. you got a boat?")];
        v[0].replies = vec![(1, "Depends. What's the job?"), (3, "Not tonight"), (33, "Do I owe you?"), (30, "I'm done with the lab")];
        show("brian", &draw(&Browser { open: true, at: At::Thread(0), list: 0, reply: 0 }, &v));
        show("home", &Page { network: Some(larp_gpu::phonescreen::Network { cash: "$8,458".into(), apps: super::super::NET.iter().map(|x| (x.0, x.1.into())).collect(), chosen: super::super::CREW, bar: Some(("Save and quit".into(), false)), card: ["Messages".into(), String::new(), super::super::NET[super::super::CREW].2.into()], hints: ["A  Open".into(), "B  Close".into()], badges: vec![(super::super::CREW, 2)], ..Default::default() }), ..Page::default() });
    }

    #[test]
    fn a_text_is_sent_from_the_thread_opened() {
        let v = friends();
        let mut b = Browser { open: true, list: 1, ..Browser::default() };
        b.input(&v, CONFIRM);
        assert_eq!(b.thread(), Some(1));
        b.input(&v, DOWN);
        assert_eq!(b.input(&v, CONFIRM), Does::Send(1, 5));
        assert_eq!(b.input(&v, CONFIRM), Does::Send(1, 3));
        let mut busy = v.clone();
        busy[1].typing = true;
        assert_eq!(b.input(&busy, CONFIRM), Does::Nothing);
        b.input(&v, BACK);
        assert_eq!((b.at, b.open), (At::List, true));
        b.input(&v, BACK);
        assert!(!b.open);
    }

    #[test]
    fn the_pages_follow_the_view() {
        let v = friends();
        let mut b = Browser { open: true, ..Browser::default() };
        b.at = At::Thread(0);
        let c = draw(&b, &v).chat.unwrap();
        assert!(c.thread && c.replies.len() == 2);
        // Gone while open: nothing breaks.
        assert!(draw(&b, &[]).chat.is_some());
        assert_eq!(b.input(&[], CONFIRM), Does::Nothing);
    }
}
