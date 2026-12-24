//! Crew: Messages (Mandy and Cal, a thread each) and Merryweather (the
//! list of guards, as before).

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, Network, PREV_PAGE, Page, RIGHT, UP, on_grid, shop, tr};
use larp_gpu::phonescreen::{AppIcon, Bubble, Chat, ChatRow, Side};
use shop::chat::{self, Contact, Sticker, Who};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum At {
    #[default]
    Home,
    List,
    Thread(usize),
}

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    at: At,
    home: usize,
    list: usize,
    reply: usize,
}

pub(super) fn open(a: &mut App) {
    a.crew = Browser { open: true, home: a.crew.home, ..Browser::default() };
}

#[derive(Debug, PartialEq)]
enum Does {
    Nothing,
    Guards,
    Send(usize, u8),
}

impl Browser {
    fn input(&mut self, view: &[Contact], act: u32) -> Does {
        let moves = UP | DOWN | LEFT | RIGHT | PREV_PAGE | NEXT_PAGE;
        let step = |at: usize, n: usize| if act & (UP | LEFT | PREV_PAGE) != 0 { (at + n - 1) % n } else { (at + 1) % n };
        match self.at {
            At::Home => {
                if act & moves != 0 {
                    self.home = on_grid(self.home, 2, act);
                } else if act & BACK != 0 {
                    self.open = false;
                } else if act & CONFIRM != 0 && self.home == 1 {
                    self.open = false;
                    return Does::Guards;
                } else if act & CONFIRM != 0 {
                    self.at = At::List;
                    // The one who wrote last.
                    self.list = view.iter().position(|c| c.unread > 0).unwrap_or(0);
                }
            }
            At::List => {
                if act & BACK != 0 {
                    self.at = At::Home;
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
    /// Merryweather was chosen.
    Guards,
}

pub(super) fn act(a: &mut App, act: u32) -> After {
    if !a.crew.open {
        return After::No;
    }
    let view = chat::view();
    let does = a.crew.input(&view, act);
    chat::show(a.crew.thread());
    match does {
        Does::Guards => return After::Guards,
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

pub(super) fn page(a: &mut App, cash: Option<String>, notice: Option<String>) -> Page {
    draw(&a.crew, &chat::view(), cash, notice)
}

fn draw(b: &Browser, view: &[Contact], cash: Option<String>, notice: Option<String>) -> Page {
    let unread: u32 = view.iter().map(|c| c.unread).sum();
    if b.at == At::Home {
        let wrote = view.iter().find(|c| c.unread > 0).or(view.first());
        let card = if b.home == 0 {
            [tr("Messages"), String::new(), wrote.map_or_else(String::new, |c| format!("{}: {}", c.name, last(c)))]
        } else {
            [tr("Merryweather"), String::new(), tr("Hire a security unit")]
        };
        return Page {
            network: Some(Network {
                title: tr("Crew"),
                cash: cash.unwrap_or_default(),
                apps: vec![(AppIcon::Messages, tr("Messages")), (AppIcon::Merryweather, tr("Merryweather"))],
                chosen: b.home,
                card,
                hints: [tr("A  Open"), tr("B  Back")],
                badges: if unread > 0 { vec![(0, unread)] } else { vec![] },
                notice,
                ..Network::default()
            }),
            ..Page::default()
        };
    }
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
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(&draw(&b, v, None, None), 512, 1024).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("juan-{name}.raw")), raw).unwrap();
        };
        let at = |at, reply| Browser { open: true, at, list: 6, reply, ..Browser::default() };
        show("1", at(At::List, 0), &v);
        v[6].lines = vec![l(Who::Friend, "its juan. you need product you text me. nobody else"), l(Who::Friend, "what you need")];
        show("2", at(At::Thread(6), 6), &v);
        v[6].lines.extend([l(Who::Me, "Crystal"), l(Who::Friend, "i got that. how much you want")]);
        v[6].replies = vec![(40, "Ounce, 28g: $2,128"), (41, "Quarter pound, 113g: $8,158"), (42, "Pound, 453g: $30,985"), (43, "Kilo, 1,000g: $64,600"), (50, "Something else")];
        show("3", at(At::Thread(6), 1), &v);
        v[6].lines.extend([l(Who::Me, "Quarter pound, 113g: $8,158"), l(Who::Friend, "good. its in your stash in 2 minutes"), l(Who::Friend, "anything else")]);
        v[6].replies = drugs();
        show("4", at(At::Thread(6), 0), &v);
    }

    #[test]
    fn a_text_is_sent_from_the_thread_opened() {
        let v = friends();
        let mut b = Browser { open: true, ..Browser::default() };
        assert_eq!(b.input(&v, CONFIRM), Does::Nothing);
        // He is taken to the one who wrote.
        assert_eq!((b.at, b.list), (At::List, 1));
        b.input(&v, CONFIRM);
        assert_eq!(b.thread(), Some(1));
        b.input(&v, DOWN);
        assert_eq!(b.input(&v, CONFIRM), Does::Send(1, 5));
        assert_eq!(b.input(&v, CONFIRM), Does::Send(1, 3));
        let mut busy = v.clone();
        busy[1].typing = true;
        assert_eq!(b.input(&busy, CONFIRM), Does::Nothing);
        for want in [At::List, At::Home] {
            b.input(&v, BACK);
            assert_eq!(b.at, want);
        }
        b.input(&v, RIGHT);
        assert_eq!((b.input(&v, CONFIRM), b.open), (Does::Guards, false));
    }

    #[test]
    fn the_badge_and_the_pages_follow_the_view() {
        let v = friends();
        let mut b = Browser { open: true, ..Browser::default() };
        assert_eq!(draw(&b, &v, None, None).network.unwrap().badges, [(0, 1)]);
        b.at = At::Thread(0);
        let c = draw(&b, &v, None, None).chat.unwrap();
        assert!(c.thread && c.replies.len() == 2);
        // Gone while open: nothing breaks.
        assert!(draw(&b, &[], None, None).chat.is_some());
        assert_eq!(b.input(&[], CONFIRM), Does::Nothing);
    }
}
