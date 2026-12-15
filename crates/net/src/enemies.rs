//! Enemies (HM-32): the host's AI, copies in every other game.
//!
//! The rules (`docs/systems/shared-world.md`, "Enemies"; the measurements are in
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
//!   itself. HM-53: a shot at the client's puppet (which is solid, with the
//!   copy bone merged onto it) is an `Action::Shot` instead: the part hit
//!   (`group`), the point relative to it and the shot's direction, so the
//!   host applies it at the same place of its own enemy, scaled by the
//!   game's skill values for that part.
//! - **The host's enemies and the other players:** the host's addon sends an
//!   enemy after another player's avatar when that avatar is the nearest
//!   player, and a hit on it goes to that player's game only
//!   (`Message::Hurt`), which owns its player's health.

/// What an enemy is doing, as sent in [`crate::world::Moving::anim`]. The
/// addon picks one from the host enemy's animgraph parameters and speed,
/// and a client's addon plays the puppet's matching animation (a table per
/// kind; the `A_*` codes in `hlamp_npcs.lua`; `flag_numbers_match_lua` in
/// hlamp-check keeps the numbers equal).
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

/// The part of an enemy a shot hit ([`crate::world::Shot::group`]),
/// numbered as the game numbers its hitgroups (`HITGROUP_*` in
/// `server.dll`). A client tells the head from the rest by where the shot
/// met its puppet (HM-53); the host scales the damage per kind with the
/// game's own skill values (`sk_zombie_dmg_head`, `sk_npc_head`, ...).
pub mod group {
    /// Anywhere (a kind without parts, such as a headcrab).
    pub const GENERIC: u8 = 0;
    /// The head.
    pub const HEAD: u8 = 1;
    /// The chest: the rest of the body.
    pub const CHEST: u8 = 2;

    /// The word the addon writes (`WHIT grp=`), and `hlamp_wdo ... shot`
    /// takes.
    pub fn name(g: u8) -> &'static str {
        match g {
            HEAD => "head",
            CHEST => "chest",
            _ => "generic",
        }
    }

    /// The part for a word; `None` for anything else.
    pub fn parse(s: &str) -> Option<u8> {
        match s {
            "head" => Some(HEAD),
            "chest" => Some(CHEST),
            "generic" => Some(GENERIC),
            _ => None,
        }
    }
}

/// A shot's numbers as the addon writes them (`WHIT ... at=<x,y,z>
/// dir=<x,y,z>`): `at` in units relative to the part hit, in the enemy's
/// axes; `dir` a unit vector. Returns them as [`crate::world::Shot`] keeps
/// them (quarter units, thousandths), or `None` if they don't read.
pub fn shot_numbers(at: &str, dir: &str) -> Option<([i16; 3], [i16; 3])> {
    fn three(s: &str, scale: f32, max: f32) -> Option<[i16; 3]> {
        let v: Vec<f32> = s
            .split(',')
            .map(|p| p.trim().parse::<f32>().ok().filter(|x| x.is_finite()))
            .collect::<Option<_>>()?;
        if v.len() != 3 {
            return None;
        }
        let q = |x: f32| (x.clamp(-max, max) * scale).round() as i16;
        Some([q(v[0]), q(v[1]), q(v[2])])
    }
    let a = three(at, 4.0, 8000.0)?;
    let d = three(dir, 1000.0, 1.0)?;
    Some((a, d))
}

/// The text form of a shot's point and direction for `hlamp_wdo ... shot`:
/// units and a unit vector again.
pub fn shot_text(s: &crate::world::Shot) -> (String, String) {
    let at = s.at.map(|v| v as f32 / 4.0);
    let dir = s.dir.map(|v| v as f32 / 1000.0);
    (
        format!("{},{},{}", at[0], at[1], at[2]),
        format!("{},{},{}", dir[0], dir[1], dir[2]),
    )
}

/// Classes shared as enemies: the host's AI, a puppet in every other game.
/// Chapter 2 has zombies and headcrabs (and barnacles, which stay with their
/// own AI in each game: each grabs only its own game's player); chapter 3
/// adds manhacks (HM-95) and Combine soldiers (HM-96: the grunt's kind; every
/// `npc_combine_s` is shared). HM-97: chapter 1's citizens
/// (`npc_vr_citizen_male`, `_female`) are shared the same way though they
/// don't fight (a passive kind: never sent after a player): a client's own
/// citizens walked their own scripted sequences and one was removed there by
/// its sequence's end while the host's still stood. HM-120: so are the
/// scripted props and stand-ins (`npc_furniture`: scanners, scene cops, the
/// strider, dropships, pigeons, bikes; `generic_actor`: Olga, the van's
/// scanner): no AI, but their scripted sequences ran in each game by
/// themselves and removed some there early; a script can't play a sequence
/// on one (probe s82), so a puppet plays the host's. The addon's `KINDS` has
/// a puppet kind for each.
const ENEMIES: &[&str] = &[
    "npc_zombie",
    "npc_headcrab",
    "npc_manhack",
    "npc_combine_s",
    "npc_vr_citizen",
    "npc_furniture",
    "generic_actor",
];

/// Whether entities of `class` are shared as enemies (HM-32): the host's
/// AI, a puppet in every other game (citizens too, HM-97).
pub fn is_enemy(class: &str) -> bool {
    ENEMIES.iter().any(|p| class.starts_with(p))
}

/// Whether `class` is a scene kind (HM-120: `npc_furniture`,
/// `generic_actor`): its puppet plays the host's sequences and a client's
/// copy is moved with the puppet, never bone merged onto it (merging one
/// closed the game, probe s83). HM-330: a2_pistol's pipe headcrab is one
/// (`npc_headcrab_pipe_spawn_prop`, an `npc_furniture`).
pub fn is_scene(class: &str) -> bool {
    class.starts_with("npc_furniture") || class.starts_with("generic_actor")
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
/// clothing model (HM-97: by its name alone when it is in the entity's
/// model's folder, as all of them are, without `.vmdl`, and with
/// `.rrggbb` after it when it is tinted, so a citizen's four fit).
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

/// A scripted animation an enemy plays in the host's game (HM-55): a map's
/// `scripted_sequence` holds it in a pose (its idle, before the action) or
/// plays its action (an entry, then the action, once or looping, then an
/// idle after it). Every other game's puppet plays the same named
/// animations from the same moment, instead of the codes in [`anim`]
/// (`docs/research/enemies.md`, "Scripted animations (HM-55)").
///
/// Its text form, as the entity's state carries it
/// ([`crate::world::EntState::script`]):
/// `<phase>,<loop>,<started>,<yaw>,<x>,<y>,<z>,<a>,<b>,<c>` where `phase` is
/// `idle` (`a` the idle; `b`, `c` are `-`) or `act` (`a` the entry, `b` the
/// action, `c` the idle after it; `-` for none), `loop` is 1 when the action
/// loops, `started` when the phase began on the host's clock (ms, as motion
/// ticks; in the addon's `WSCRIPT` report: how many ms ago), `yaw` in whole
/// degrees and `x,y,z` in whole units where the host's enemy stood when it
/// began. Names are animation names (letters, digits, `_ . -`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    pub act: bool,
    pub looped: bool,
    pub started: u32,
    pub yaw: i32,
    pub at: [i32; 3],
    pub anims: [String; 3],
}

/// How far apart (ms) two reports of the same script's start may be and
/// still be the same start (the addon reports a script's age in its game's
/// time, read a frame apart).
pub const SCRIPT_SAME_MS: u32 = 250;

fn anim_name(s: &str) -> Option<String> {
    if s == "-" {
        return Some(String::new());
    }
    (!s.is_empty()
        && s.len() <= 80
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')))
    .then(|| s.to_string())
}

impl Script {
    /// Reads the text form; `None` when it isn't one (never passed on).
    pub fn parse(s: &str) -> Option<Script> {
        let p: Vec<&str> = s.split(',').collect();
        if p.len() != 10 || s.len() > LOOK_MAX {
            return None;
        }
        let act = match p[0] {
            "act" => true,
            "idle" => false,
            _ => return None,
        };
        let looped = match p[1] {
            "1" => true,
            "0" => false,
            _ => return None,
        };
        let anims = [anim_name(p[7])?, anim_name(p[8])?, anim_name(p[9])?];
        if anims[0].is_empty() && anims[1].is_empty() {
            return None; // nothing to play
        }
        Some(Script {
            act,
            looped,
            started: p[2].parse().ok()?,
            yaw: p[3].parse().ok()?,
            at: [p[4].parse().ok()?, p[5].parse().ok()?, p[6].parse().ok()?],
            anims,
        })
    }

    /// The text form.
    pub fn text(&self) -> String {
        let n = |s: &String| {
            if s.is_empty() {
                "-".to_string()
            } else {
                s.clone()
            }
        };
        format!(
            "{},{},{},{},{},{},{},{},{},{}",
            if self.act { "act" } else { "idle" },
            self.looped as u8,
            self.started,
            self.yaw,
            self.at[0],
            self.at[1],
            self.at[2],
            n(&self.anims[0]),
            n(&self.anims[1]),
            n(&self.anims[2])
        )
    }

    /// The same script as `other`: nothing a client would show
    /// differently. An action must have begun within [`SCRIPT_SAME_MS`] of
    /// the other's; an idle loops, so when it began doesn't matter (the
    /// addon times it in game time, which a check may speed up).
    pub fn same_as(&self, other: &Script) -> bool {
        let gap = self.started.wrapping_sub(other.started);
        self.act == other.act
            && self.looped == other.looped
            && self.anims == other.anims
            && (!self.act || gap <= SCRIPT_SAME_MS || gap.wrapping_neg() <= SCRIPT_SAME_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_read_and_write() {
        let t = "act,1,123456,270,-737,1069,385,zombie_act_busy_wall_lean_facing,zombie_act_busy_train_window_wander_02,-";
        let s = Script::parse(t).unwrap();
        assert!(s.act && s.looped);
        assert_eq!(s.started, 123456);
        assert_eq!(s.at, [-737, 1069, 385]);
        assert_eq!(s.anims[2], "");
        assert_eq!(s.text(), t);
        let idle = Script::parse("idle,0,0,90,1,2,3,zombie_act_busy_chair_idle_02,-,-").unwrap();
        assert!(!idle.act);
        assert_eq!(idle.anims[0], "zombie_act_busy_chair_idle_02");
    }

    #[test]
    fn act_busy_scripts_read_and_write() {
        // HM-60: an act-busy loop has no entry; a new pick of the loop
        // from the same start is a different script; the exit plays once.
        let t = "act,1,5000,0,1032,1216,0,-,zombie_act_busy_pounding_head_02,-";
        let s = Script::parse(t).unwrap();
        assert!(s.act && s.looped);
        assert_eq!(s.anims[0], "");
        assert_eq!(s.anims[1], "zombie_act_busy_pounding_head_02");
        assert_eq!(s.text(), t);
        let mut other = s.clone();
        other.anims[1] = "zombie_act_busy_pounding_hitting_01".into();
        assert!(!s.same_as(&other));
        let exit =
            Script::parse("act,0,9000,0,1032,1216,0,zombie_act_busy_pounding_exit,-,-").unwrap();
        assert!(exit.act && !exit.looped);
        assert_eq!(exit.anims[0], "zombie_act_busy_pounding_exit");
    }

    #[test]
    fn bad_scripts_are_dropped() {
        for bad in [
            "",
            "act,1,0,0,0,0,0,a,b",
            "run,1,0,0,0,0,0,a,b,c",
            "act,2,0,0,0,0,0,a,b,c",
            "act,1,x,0,0,0,0,a,b,c",
            "act,1,0,0,0,0,0,a;quit,b,c",
            "act,1,0,0,0,0,0,a b,b,c",
            "act,1,0,0,0,0,0,-,-,c",
        ] {
            assert_eq!(Script::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_script_reported_again_is_the_same() {
        let a = Script::parse("act,0,1000,0,0,0,0,a,b,-").unwrap();
        let mut b = a.clone();
        b.started = 1200;
        assert!(a.same_as(&b) && b.same_as(&a));
        b.started = 1300;
        assert!(!a.same_as(&b));
        b.started = 1000;
        b.act = false;
        assert!(!a.same_as(&b));
        let mut c = b.clone();
        c.started = 90_000;
        assert!(b.same_as(&c), "an idle is the same whenever it began");
    }

    #[test]
    fn looks_read_and_write() {
        let text = "1790905671,6478392321118212,100,255,255,255,models/creatures/zombie_classic/zombie_jacket.vmdl";
        let l = Look::parse(text).unwrap();
        assert_eq!(l.hash, 1790905671);
        assert_eq!(l.mask, 6478392321118212);
        assert_eq!(l.scale, 100);
        assert_eq!(l.color, [255, 255, 255]);
        assert_eq!(
            l.kids,
            vec!["models/creatures/zombie_classic/zombie_jacket.vmdl"]
        );
        assert_eq!(l.text(), text);
        // No clothing.
        let bare = Look::parse("0,18446744073709551615,100,1,2,3").unwrap();
        assert!(bare.kids.is_empty());
        assert_eq!(bare.text(), "0,18446744073709551615,100,1,2,3");
        // HM-97: a citizen's four clothing models, by name in its model's
        // folder, the tinted jacket with its colour, fit and read back as
        // sent.
        let cit = "1977497166,18446744073709551615,100,255,255,255,\
            citizens_male_upper_jacket_open.617e91,citizens_male_lower_standard,\
            citizens_male_shoes_standard,citizen_male_comb_baseballcap_curls";
        assert!(cit.len() <= LOOK_MAX);
        let l = Look::parse(cit).unwrap();
        assert_eq!(l.kids.len(), 4);
        assert_eq!(l.kids[0], "citizens_male_upper_jacket_open.617e91");
        assert_eq!(l.text(), cit);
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
        assert!(is_enemy("npc_manhack"));
        assert!(is_enemy("npc_combine_s"));
        assert!(is_enemy("npc_vr_citizen_male"));
        assert!(is_enemy("npc_vr_citizen_female"));
        assert!(is_enemy("npc_furniture"));
        assert!(is_scene("npc_furniture"));
        assert!(is_scene("generic_actor"));
        assert!(!is_scene("npc_headcrab"));
        assert!(!is_scene("npc_zombie"));
        assert!(is_enemy("generic_actor"));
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

    /// HM-53: a shot's part and numbers read from the addon's text, kept
    /// in quarter units and thousandths, and written back.
    #[test]
    fn shot_numbers_round_trip() {
        assert_eq!(group::parse(group::name(group::HEAD)), Some(group::HEAD));
        assert_eq!(group::parse(group::name(group::CHEST)), Some(group::CHEST));
        assert_eq!(group::parse("generic"), Some(group::GENERIC));
        assert_eq!(group::parse("leg"), None);
        let (at, dir) = shot_numbers("-3.25,0.5,2", "0.6,-0.8,0").unwrap();
        assert_eq!(at, [-13, 2, 8]);
        assert_eq!(dir, [600, -800, 0]);
        let s = crate::world::Shot {
            dmg: 8,
            group: group::HEAD,
            at,
            dir,
        };
        assert_eq!(
            shot_text(&s),
            ("-3.25,0.5,2".to_string(), "0.6,-0.8,0".to_string())
        );
        // Out of range is clamped; junk is refused.
        assert_eq!(
            shot_numbers("99999,0,0", "2,0,0").unwrap(),
            ([32000, 0, 0], [1000, 0, 0])
        );
        assert!(shot_numbers("1,2", "0,0,1").is_none());
        assert!(shot_numbers("1,2,x", "0,0,1").is_none());
        assert!(shot_numbers("1,2,3", "nan,0,1").is_none());
    }
}
