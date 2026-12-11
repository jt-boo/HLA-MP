//! Every player gets all the resin anyone finds (HM-43).
//!
//! Resin is the money each player spends on their own gun upgrades. An
//! item is still shared like any other (whoever stores it removes it for
//! everyone), but what it was worth goes to every player:
//!
//! - the game whose player stored it asks the host to count it
//!   ([`crate::Action::Resin`]); the host counts each item once
//!   ([`crate::World::count_resin`]) and tells everyone the campaign's
//!   total ([`crate::Resin`], versioned, carried across level changes and
//!   sent to a late joiner);
//! - each game keeps a [`Ledger`] of how much of that total it has already
//!   given its own player (its own finds count as given) and gives the
//!   difference whenever the host's total is higher (`hlvr_addresources`,
//!   through the addon, which confirms it). The ledger is saved
//!   with that game's own files, so a level change, crash or restart never
//!   gives the same resin twice, and a player joining mid-campaign (nothing
//!   given yet) gets everything found so far.
//!
//! Spending stays each player's own: the ledger counts what was given, not
//! what the player has.

use crate::world::Resin;

/// How resin is shared, as the host sets it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Every player gets all the resin anyone finds (the default).
    #[default]
    Everyone,
    /// Whoever stores an item keeps it; nobody else gets anything (the way
    /// it was before HM-43).
    First,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "everyone" | "all" | "shared" => Some(Mode::Everyone),
            "first" | "own" => Some(Mode::First),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Everyone => "everyone",
            Mode::First => "first",
        }
    }
}

/// The most one resin item may be worth in a request. A small one is worth
/// 1 and a large one a few; this only stops a broken or hostile request
/// from adding thousands.
pub const MAX_ITEM: u16 = 20;

/// Whether `class` is a resin item.
pub fn is_resin(class: &str) -> bool {
    class.starts_with("item_hlvr_crafting_currency")
}

/// One game's record of the campaign's resin it has already given its own
/// player (HM-43).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    pub campaign: u64,
    pub credited: u32,
}

impl Ledger {
    /// A ledger for `campaign` with nothing given yet.
    pub fn new(campaign: u64) -> Ledger {
        Ledger {
            campaign,
            credited: 0,
        }
    }

    /// Our player has `amount` more of the campaign's resin: they stored an
    /// item themselves (their game counted it already), or their game
    /// confirmed it gave them what [`Ledger::due`] said.
    pub fn add(&mut self, amount: u32) {
        self.credited = self.credited.saturating_add(amount);
    }

    /// How much of the host's total our player still has to be given. A
    /// total from another campaign starts the ledger again (a new host:
    /// nothing given of its total yet). Nothing is marked given until
    /// [`Ledger::add`], so a give the game never confirmed is given again.
    pub fn due(&mut self, r: &Resin) -> u32 {
        if r.campaign != self.campaign {
            *self = Ledger::new(r.campaign);
        }
        r.total.saturating_sub(self.credited)
    }

    /// The ledger as a small text file.
    pub fn to_text(&self) -> String {
        format!(
            "hlamp-resin 1\ncampaign {:016x}\ncredited {}\n",
            self.campaign, self.credited
        )
    }

    /// Reads [`Ledger::to_text`]'s file; `None` when it isn't one.
    pub fn from_text(text: &str) -> Option<Ledger> {
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        if lines.next()? != "hlamp-resin 1" {
            return None;
        }
        let (mut campaign, mut credited) = (None, None);
        for l in lines {
            match l.split_once(' ') {
                Some(("campaign", v)) => campaign = u64::from_str_radix(v.trim(), 16).ok(),
                Some(("credited", v)) => credited = v.trim().parse().ok(),
                _ => {}
            }
        }
        Some(Ledger {
            campaign: campaign?,
            credited: credited?,
        })
    }
}

/// The name of the ledger's file in a game's own save folder
/// (`save/hlamp_<slot>`, HM-34).
pub const LEDGER_FILE: &str = "hlamp_resin.txt";

#[cfg(test)]
mod tests {
    use super::*;

    fn r(campaign: u64, ver: u32, total: u32) -> Resin {
        Resin {
            campaign,
            ver,
            total,
        }
    }

    #[test]
    fn a_game_is_given_only_what_it_has_not_had() {
        let mut l = Ledger::new(7);
        assert_eq!(l.due(&r(7, 2, 5)), 5);
        assert_eq!(l.due(&r(7, 2, 5)), 5, "not given until the game says so");
        l.add(5);
        assert_eq!(l.due(&r(7, 2, 5)), 0, "the same total again gives nothing");
        // Our player stores 3 themselves: the host's total follows.
        l.add(3);
        assert_eq!(l.due(&r(7, 3, 8)), 0);
        assert_eq!(l.due(&r(7, 4, 9)), 1);
        l.add(1);
        assert_eq!(l.credited, 9);
    }

    #[test]
    fn a_late_joiner_gets_everything_found_so_far() {
        let mut l = Ledger::default();
        assert_eq!(l.due(&r(42, 4, 12)), 12);
    }

    #[test]
    fn another_campaign_starts_again() {
        let mut l = Ledger::new(1);
        l.add(30);
        assert_eq!(l.due(&r(2, 2, 4)), 4);
        assert_eq!(l.campaign, 2);
    }

    #[test]
    fn a_total_lower_than_what_we_had_gives_nothing() {
        // Our own find counted here before the host's total had it.
        let mut l = Ledger::new(3);
        l.add(5);
        assert_eq!(l.due(&r(3, 1, 0)), 0);
        assert_eq!(l.credited, 5);
    }

    #[test]
    fn the_ledger_survives_its_file() {
        let l = Ledger {
            campaign: 0xdead_beef_0000_0001,
            credited: 17,
        };
        assert_eq!(Ledger::from_text(&l.to_text()), Some(l));
        assert_eq!(Ledger::from_text("something else"), None);
        assert_eq!(
            Ledger::from_text("hlamp-resin 1\ncampaign zz\ncredited 1\n"),
            None
        );
    }

    #[test]
    fn modes_read_and_name() {
        assert_eq!(Mode::parse("everyone"), Some(Mode::Everyone));
        assert_eq!(Mode::parse(" First "), Some(Mode::First));
        assert_eq!(Mode::parse("nobody"), None);
        assert_eq!(Mode::default().name(), "everyone");
    }

    #[test]
    fn resin_classes() {
        assert!(is_resin("item_hlvr_crafting_currency_small"));
        assert!(is_resin("item_hlvr_crafting_currency_large"));
        assert!(!is_resin("item_hlvr_clip_energygun"));
    }
}
