//! Enemies (HM-32): the host's AI, copies in every other game.
//!
//! The rules (`docs/projects/P-1.md`, "Enemies"; the measurements are in
//! `docs/research/enemies.md`, "As built (HM-32)"):
//!
//! - **Enemies think only in the host's game.** A client's game keeps its
//!   own copy of each enemy asleep and hidden (the thing its player's shots
//!   hit) and draws it with a puppet that follows the host's samples.
//! - **MOTION:** where each enemy is and what it is doing ([`anim`]) goes
//!   unreliable in the same batches as moving props, 20 a second while it
//!   moves or changes and at least once a second while it doesn't. The
//!   animation is state, repeated in every sample, so a lost sample never
//!   leaves a puppet stuck in an attack or a flinch.
//! - **STATE:** health and death go reliable as the entity's state (health,
//!   and the removed flag once it died), with a version like everything
//!   else, so a client that missed the moment (or joins late) still has it.
//! - **Damage a client deals** is a request with the amount its game saw
//!   (`Action::Damage`); only the host's new health changes anything. The
//!   client's copy is kept far above the host's health, so it never dies by
//!   itself.
//! - **The host's enemies and the other players:** the host's addon sends an
//!   enemy after another player's avatar when that avatar is the nearest
//!   player, and a hit on it goes to that player's game only
//!   (`Message::Hurt`), which owns its player's health.

/// What an enemy is doing, as sent in [`crate::world::Moving::anim`]. The
/// addon picks one from the host enemy's animgraph parameters and speed,
/// and a client's addon plays the puppet's matching animation (a table per
/// kind; `ANIMS` in `hlamp_main.lua`; a test keeps the numbers equal).
pub mod anim {
    /// Standing.
    pub const IDLE: u16 = 0;
    /// Walking (a zombie's stumble).
    pub const WALK: u16 = 1;
    /// Running or sprinting.
    pub const RUN: u16 = 2;
    /// A melee attack (a zombie's swing).
    pub const ATTACK: u16 = 3;
    /// The other attack (a zombie's swat, a headcrab's leap).
    pub const ATTACK2: u16 = 4;
    /// Hit and flinching.
    pub const FLINCH: u16 = 5;
    /// Raging or showing a threat.
    pub const THREAT: u16 = 6;
    /// One past the last known code; a client shows anything else as idle.
    pub const COUNT: u16 = 7;
}

/// Classes shared as enemies: the host's AI, a puppet in every other game.
/// Chapter 2 has zombies and headcrabs (and barnacles, which stay with their
/// own AI in each game: each grabs only its own game's player).
const ENEMIES: &[&str] = &["npc_zombie", "npc_headcrab"];

/// Whether entities of `class` are shared as enemies (HM-32).
pub fn is_enemy(class: &str) -> bool {
    ENEMIES.iter().any(|p| class.starts_with(p))
}

/// A code from the network, as a client shows it: unknown codes (a newer
/// host) are idle.
pub fn shown_anim(code: u16) -> u16 {
    if code < anim::COUNT {
        code
    } else {
        anim::IDLE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enemy_classes() {
        assert!(is_enemy("npc_zombie"));
        assert!(is_enemy("npc_headcrab"));
        assert!(is_enemy("npc_headcrab_fast"));
        assert!(!is_enemy("npc_barnacle"));
        assert!(!is_enemy("npc_bullseye"));
        assert!(!is_enemy("prop_physics"));
    }

    #[test]
    fn unknown_codes_show_as_idle() {
        assert_eq!(shown_anim(anim::ATTACK), anim::ATTACK);
        assert_eq!(shown_anim(anim::COUNT), anim::IDLE);
        assert_eq!(shown_anim(u16::MAX), anim::IDLE);
    }
}
