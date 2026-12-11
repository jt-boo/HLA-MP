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

/// How an enemy looks (HM-52). Half-Life: Alyx picks each enemy's look when
/// it spawns, separately in every game: which body parts (mesh groups) it
/// shows, its material group, and clothing the model attaches by itself (a
/// zombie's jacket). The host's addon reads these from its enemy and every
/// other game sets them on its puppet and copy
/// (`docs/research/enemies.md`, "Looks").
///
/// Its text form, as the addon reports it (`WLOOK`), the entity's state
/// carries it ([`crate::world::EntState::look`]) and `hlamp_wlook` takes it:
/// `<hash>,<mask>,<scale>,<r>,<g>,<b>[,<model>...]`, where `hash` is the
/// material group (`GetMaterialGroupHash`), `mask` the mesh group mask
/// (`GetMaterialGroupMask`, the body parts), `scale` the model scale in
/// hundredths, `r,g,b` the render colour, and each `model` one attached
/// clothing model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub hash: u32,
    pub mask: u64,
    pub scale: u32,
    pub color: [u8; 3],
    pub kids: Vec<String>,
}

/// The longest look text the state carries (its strings are at most 255
/// bytes); clothing models that don't fit are left out.
pub const LOOK_MAX: usize = 255;

impl Look {
    /// Reads a look's text form; `None` when it isn't one (a bad line from
    /// a game is dropped, never passed on to another game's console).
    pub fn parse(s: &str) -> Option<Look> {
        let mut parts = s.split(',');
        let hash = parts.next()?.parse().ok()?;
        let mask = parts.next()?.parse().ok()?;
        let scale = parts.next()?.parse().ok()?;
        let color = [
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
        ];
        let mut kids = Vec::new();
        for k in parts {
            if k.is_empty()
                || !k
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '/' | '.' | '-'))
            {
                return None;
            }
            kids.push(k.to_string());
        }
        Some(Look {
            hash,
            mask,
            scale,
            color,
            kids,
        })
    }

    /// The text form, at most [`LOOK_MAX`] bytes: clothing models that would
    /// go past it are left out.
    pub fn text(&self) -> String {
        let mut s = format!(
            "{},{},{},{},{},{}",
            self.hash, self.mask, self.scale, self.color[0], self.color[1], self.color[2]
        );
        for k in &self.kids {
            if s.len() + 1 + k.len() > LOOK_MAX {
                break;
            }
            s.push(',');
            s.push_str(k);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_read_and_write() {
        let text = "1790905671,6478392321118212,100,255,255,255,models/creatures/zombie_classic/zombie_jacket.vmdl";
        let l = Look::parse(text).unwrap();
        assert_eq!(l.hash, 1790905671);
        assert_eq!(l.mask, 6478392321118212);
        assert_eq!(l.scale, 100);
        assert_eq!(l.color, [255, 255, 255]);
        assert_eq!(l.kids, vec!["models/creatures/zombie_classic/zombie_jacket.vmdl"]);
        assert_eq!(l.text(), text);
        // No clothing.
        let bare = Look::parse("0,18446744073709551615,100,1,2,3").unwrap();
        assert!(bare.kids.is_empty());
        assert_eq!(bare.text(), "0,18446744073709551615,100,1,2,3");
    }

    #[test]
    fn bad_looks_are_dropped() {
        for bad in [
            "",
            "1,2,3",
            "x,2,100,255,255,255",
            "1,2,100,255,255,256",
            "1,2,100,255,255,255,",
            "1,2,100,255,255,255,models/a.vmdl;quit",
            "1,2,100,255,255,255,models/a b.vmdl",
            "1,2,100,255,255,255,\"x\"",
        ] {
            assert_eq!(Look::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn long_looks_leave_out_clothing() {
        let kid = format!("models/{}.vmdl", "k".repeat(100));
        let l = Look {
            hash: 1,
            mask: 2,
            scale: 100,
            color: [255, 255, 255],
            kids: vec![kid.clone(), kid.clone(), kid],
        };
        let t = l.text();
        assert!(t.len() <= LOOK_MAX);
        assert_eq!(Look::parse(&t).unwrap().kids.len(), 2);
    }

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
