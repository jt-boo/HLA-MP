//! Story cues (HM-51): scenes, sounds, music, speech lines, fades, moving
//! parts and teleports the host's story starts, played in every game.
//!
//! The rules (`docs/systems/shared-world.md`, "Story cues"; the maps' wiring and
//! what the game showed are in `docs/research/chapter.md`, "Story cues"):
//!
//! - **The host's game starts them.** A client's game doesn't run the
//!   story (rule 4); its addon renames its own cue entities, so its own
//!   logic can't start one, and plays the host's.
//! - **STATE, not events.** The host's cue on an entity is part of that
//!   entity's state ([`crate::world::EntState::cue`]): how many cues the
//!   host started on it (`n`), the last one's input and parameter, when the
//!   host's game reported it (its clock) and the wiring's delay before it
//!   takes effect. A game plays a cue only when `n` is newer than the last
//!   it played, so a doubled message plays nothing and a lost one is made
//!   up by the next state (the newest cue plays, once).
//! - **News plays at once.** A cue that reaches a game while it plays (not
//!   one it catches up on when it joins) is played straight away, after the
//!   wiring's delay: it was reported a network trip ago. This needs no
//!   agreement on clocks.
//! - **A late joiner doesn't replay old cues.** What a joining game catches
//!   up on is aged by the host's clock as the game sees it: a cue that has
//!   already played out ([`Kind::Once`]: a line, a sound, a scene) is skipped
//!   unless its delay is still to come or it is under [`LATE_MS`] old (an
//!   age that can't be told counts as old); music is played (from its
//!   start: the game can't seek a sound) while it is younger than
//!   [`MUSIC_KEEP_MS`]; what leaves something set ([`Kind::State`]: a moving
//!   part's last input, a teleport turned on or off, a sound stopped) is
//!   always applied.

/// A cue more than this old (ms, by the host's clock) is not played.
pub const LATE_MS: u32 = 2_000;
/// Music younger than this (ms) is still played for a late joiner.
pub const MUSIC_KEEP_MS: u32 = 180_000;

/// What a cue leaves behind, which decides whether a late game plays it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It plays out and is over: a scene, a sound, a speech line, a fade.
    Once,
    /// Music: it keeps playing for a while.
    Music,
    /// It sets something that stays (a mover's position, a teleport on or
    /// off, a sound stopped): the newest is always applied.
    State,
}

impl Kind {
    fn text(self) -> &'static str {
        match self {
            Kind::Once => "once",
            Kind::Music => "music",
            Kind::State => "state",
        }
    }

    /// The addon's `k=` word.
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "once" => Some(Kind::Once),
            "music" => Some(Kind::Music),
            "state" => Some(Kind::State),
            _ => None,
        }
    }
}

/// The host's newest cue on one entity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cue {
    /// How many cues the host's game started on this entity.
    pub n: u32,
    /// The input (`Start`, `StartSound`, `SpeakConcept`, `Close`...).
    pub input: String,
    /// Its parameter as the addon writes it (percent-encoded), `-` for none.
    pub param: String,
    /// When the host's game reported it, in the host's clock (ms): when
    /// the output that sends it fired.
    pub at: u32,
    /// The wiring's delay from then until it takes effect (ms).
    pub d: u32,
    pub kind: Kind,
}

fn word_ok(s: &str) -> bool {
    !s.is_empty() && !s.contains([',', ' ', '\n', '\r', '\t'])
}

impl Cue {
    /// `n,input,param,at,d,kind`.
    pub fn text(&self) -> String {
        format!(
            "{},{},{},{},{},{}",
            self.n,
            self.input,
            self.param,
            self.at,
            self.d,
            self.kind.text()
        )
    }

    pub fn parse(s: &str) -> Option<Cue> {
        let mut it = s.split(',');
        let n = it.next()?.parse().ok()?;
        let input = it.next()?.to_string();
        let param = it.next()?.to_string();
        let at = it.next()?.parse().ok()?;
        let d = it.next()?.parse().ok()?;
        let kind = Kind::parse(it.next()?)?;
        if it.next().is_some() || !word_ok(&input) || !word_ok(&param) {
            return None;
        }
        Some(Cue {
            n,
            input,
            param,
            at,
            d,
            kind,
        })
    }

    /// The next cue on an entity whose last one was `old`.
    pub fn next(old: Option<&Cue>, input: &str, param: &str, at: u32, d: u32, kind: Kind) -> Cue {
        Cue {
            n: old.map_or(1, |c| c.n.wrapping_add(1)),
            input: input.to_string(),
            param: if param.is_empty() {
                "-".into()
            } else {
                param.to_string()
            },
            at,
            d,
            kind,
        }
    }
}

/// What a game does with the host's cue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Already played (or older than one played): nothing.
    Done,
    /// Play it after this many ms (0: now).
    Play { delay_ms: u32 },
    /// Too old to play; counted as played.
    Skip { age_ms: u32 },
}

/// Whether to play `cue` in a game that last played cue number `played`
/// on this entity (none yet: `None`). `joining` is true for what a game
/// catches up on when it joins (the host's states written at once); then
/// `host_now` is the host's clock as this game sees it (ms), `None` when it
/// can't tell yet.
pub fn decide(played: Option<u32>, cue: &Cue, host_now: Option<f64>, joining: bool) -> Decision {
    if let Some(p) = played {
        // Wrapping, like versions: newer only by less than half the range.
        let d = cue.n.wrapping_sub(p);
        if d == 0 || d > u32::MAX / 2 {
            return Decision::Done;
        }
    }
    if !joining {
        return Decision::Play { delay_ms: cue.d };
    }
    // How long ago the host reported it; a clock behind the report (it
    // hasn't seen a fresh sample yet) can't tell.
    let age = host_now
        .map(|now| now - cue.at as f64)
        .filter(|a| *a >= 0.0);
    let left = |age: f64| (cue.d as f64 - age).max(0.0) as u32;
    match (cue.kind, age) {
        (Kind::State, a) => Decision::Play {
            delay_ms: a.map_or(cue.d, left),
        },
        (Kind::Music, Some(a)) if a <= (MUSIC_KEEP_MS + cue.d) as f64 => {
            Decision::Play { delay_ms: left(a) }
        }
        (Kind::Music, None) => Decision::Play { delay_ms: cue.d },
        (Kind::Once, Some(a)) if a <= (LATE_MS + cue.d) as f64 => {
            Decision::Play { delay_ms: left(a) }
        }
        (_, a) => Decision::Skip {
            age_ms: a.map_or(u32::MAX, |a| a.min(u32::MAX as f64) as u32),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(n: u32, at: u32, d: u32, kind: Kind) -> Cue {
        Cue {
            n,
            input: "StartSound".into(),
            param: "-".into(),
            at,
            d,
            kind,
        }
    }

    #[test]
    fn text_round_trips_and_bad_text_is_refused() {
        let c = Cue {
            n: 4,
            input: "SpeakConcept".into(),
            param: "speech%3Abarnacle_warning".into(),
            at: 123_456,
            d: 10,
            kind: Kind::Once,
        };
        assert_eq!(
            c.text(),
            "4,SpeakConcept,speech%3Abarnacle_warning,123456,10,once"
        );
        assert_eq!(Cue::parse(&c.text()), Some(c));
        for bad in [
            "",
            "x,Start,-,1,0,once",
            "1,Start,-,1,once",
            "1,Start,-,1,0,loud",
            "1,,-,1,0,once",
            "1,Start,,1,0,once",
            "1,Start,-,1,-5,once",
            "1,Start,-,1,0,once,extra",
        ] {
            assert_eq!(Cue::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn next_counts_up_from_the_last() {
        let a = Cue::next(None, "Start", "", 10, 0, Kind::Once);
        assert_eq!((a.n, a.param.as_str()), (1, "-"));
        let b = Cue::next(Some(&a), "Cancel", "", 20, 0, Kind::State);
        assert_eq!((b.n, b.input.as_str(), b.kind), (2, "Cancel", Kind::State));
    }

    #[test]
    fn a_cue_plays_once_and_a_doubled_one_never() {
        let c = cue(1, 1_000, 0, Kind::Once);
        assert_eq!(
            decide(None, &c, Some(1_050.0), false),
            Decision::Play { delay_ms: 0 }
        );
        // The same state again (a duplicate, a snapshot, a repeat).
        assert_eq!(decide(Some(1), &c, Some(1_060.0), false), Decision::Done);
        // An older one arriving late.
        assert_eq!(decide(Some(2), &c, Some(1_060.0), false), Decision::Done);
    }

    #[test]
    fn a_lost_cue_is_made_up_by_the_next_state() {
        // Cue 2 was lost; cue 3 comes: it plays, once.
        let c = cue(3, 5_000, 0, Kind::Once);
        assert_eq!(
            decide(Some(1), &c, None, false),
            Decision::Play { delay_ms: 0 }
        );
        assert_eq!(decide(Some(3), &c, None, false), Decision::Done);
    }

    #[test]
    fn news_keeps_the_wired_delay_whatever_the_clock() {
        // The output fired with a 5.5 s delay; this game's idea of the
        // host's clock (12 s behind, or none) doesn't matter.
        let c = cue(1, 20_000, 5_500, Kind::Once);
        for now in [None, Some(8_000.0), Some(20_100.0)] {
            assert_eq!(
                decide(None, &c, now, false),
                Decision::Play { delay_ms: 5_500 }
            );
        }
    }

    #[test]
    fn a_late_joiner_skips_old_lines_but_keeps_music_and_state() {
        let now = Some(100_000.0);
        assert_eq!(
            decide(None, &cue(1, 90_000, 0, Kind::Once), now, true),
            Decision::Skip { age_ms: 10_000 }
        );
        assert_eq!(
            decide(None, &cue(1, 99_000, 0, Kind::Once), now, true),
            Decision::Play { delay_ms: 0 }
        );
        // A wired delay still to come: the rest of it.
        assert_eq!(
            decide(None, &cue(1, 95_000, 10_000, Kind::Once), now, true),
            Decision::Play { delay_ms: 5_000 }
        );
        assert_eq!(
            decide(None, &cue(1, 10_000, 0, Kind::Music), now, true),
            Decision::Play { delay_ms: 0 }
        );
        assert_eq!(
            decide(None, &cue(1, 1, 0, Kind::Music), Some(400_000.0), true),
            Decision::Skip { age_ms: 399_999 }
        );
        assert_eq!(
            decide(None, &cue(9, 1, 0, Kind::State), now, true),
            Decision::Play { delay_ms: 0 }
        );
    }

    #[test]
    fn a_joiner_whose_clock_cant_tell_skips_lines_and_keeps_state() {
        // No sample yet, or a clock still behind the report (it has only
        // seen old samples): the age can't be told.
        for now in [None, Some(500.0)] {
            assert!(matches!(
                decide(None, &cue(1, 5_000, 0, Kind::Once), now, true),
                Decision::Skip { .. }
            ));
            assert_eq!(
                decide(None, &cue(1, 5_000, 1_000, Kind::State), now, true),
                Decision::Play { delay_ms: 1_000 }
            );
            assert_eq!(
                decide(None, &cue(1, 5_000, 0, Kind::Music), now, true),
                Decision::Play { delay_ms: 0 }
            );
        }
    }

    #[test]
    fn counts_wrap_like_versions() {
        let c = cue(2, 0, 0, Kind::State);
        assert_eq!(
            decide(Some(u32::MAX), &c, Some(0.0), false),
            Decision::Play { delay_ms: 0 }
        );
    }
}
