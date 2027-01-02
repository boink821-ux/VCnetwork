//! "Your rank" in the Underworld: his respect, all the ranks and what each
//! brings (the owner, 2027-01-01: "where is the rank menu", "put it the rank
//! explanation in the underworld tab").

use super::{App, BACK, Page, shop, tr, tr_args};
use larp_gpu::phonescreen::{Rank, Ranks};
use shop::alleylist::{self, RANKS, rank_of};

pub(super) const NAME: &str = "Your rank";

/// What he is called now; None: he has the ranks off.
pub(super) fn name() -> Option<&'static str> {
    Some(alleylist::view().respect.0).filter(|n| !n.is_empty())
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    let open = a.ranks;
    if open && act & BACK != 0 {
        a.ranks = false;
    }
    open
}

pub(super) fn page() -> Page {
    Page { ranks: Some(draw(alleylist::view().respect.1)), ..Page::default() }
}

fn draw(percent: u32) -> Ranks {
    let at = rank_of(percent);
    Ranks {
        title: tr(NAME),
        name: tr(RANKS[at].1),
        percent,
        said: tr_args("Respect {0}%", &[&percent.to_string()]),
        next: RANKS.get(at + 1).map_or_else(|| tr("Nobody is above you"), |r| tr_args("{0}% more to {1}", &[&(r.0 - percent).to_string(), &tr(r.1)])),
        at,
        all: RANKS.iter().map(|r| Rank { name: tr(r.1), from: format!("{}%", r.0), brings: tr(r.2) }).collect(),
        how: [
            ("Goes up", "Drug sales, Brian's runs, contracts, big jobs, robbers you put down."),
            ("Goes down", "Die with your bag on and you lose a tenth of it."),
            ("Higher up", "Buyers pay more, and want any size from Soldier on. Fewer robbers, more undercover cops."),
        ].map(|(a, b)| [tr(a), tr(b)]),
        hints: [String::new(), tr("B  Back")],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_how_far_the_next_one_is() {
        assert_eq!([0, 67, 90, 100].map(|p| draw(p).next), ["10% more to Runner", "3% more to Shot Caller", "Nobody is above you", "Nobody is above you"]);
        assert_eq!((draw(67).name.as_str(), draw(67).at), ("Supplier", 4));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn rank_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let p = Page { ranks: Some(draw(67)), ..Page::default() };
        let save = |name: &str, p: &Page, w, h| std::fs::write(out.join(name), larp_gpu::phonescreen::draw(p, w, h).iter().flatten().copied().collect::<Vec<u8>>()).unwrap();
        save("ranks.raw", &p, 512, 1024);
        let desk = larp_gpu::phonescreen::Desk { apps: vec![(larp_gpu::phonescreen::AppIcon::Underworld, "Underworld".into())], open: Some(0), ..Default::default() };
        save("desk-ranks.raw", &Page { desk: Some(desk), ..p }, 1920, 1080);
    }
}
