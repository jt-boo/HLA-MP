//! Level changes, checkpoints and respawn (HM-34): reading the game's own
//! console lines and the addon commands that move or bring back our player.
//! The decisions are in `docs/projects/P-1.md` ("Level changes, checkpoints
//! and respawn"); [`crate::app`] does them.
//!
//! - **The host leads level changes.** When the host's game prints
//!   `Changelevel <map> <landmark>` the host tells everyone at once
//!   (`LevelChange`), with where its player stood (`Transitioning -- setpos
//!   ...`). Once the host's game has loaded the new map (the session's
//!   `Map`; two games on one PC share the save folder a level change goes
//!   through), a client whose game is in the old map moves its player there and
//!   changes level the same way (`hlamp_follow`: its own trigger there, which
//!   takes the `ChangeLevel` input even while disabled), so its game carries
//!   its player (health, ammo, inventory) across the way the host's does. A client's own level
//!   change triggers are off (rule 4): its player waits there for the host.
//! - **The host's autosaves are the checkpoints.** On `ExecuteSave( autosave
//!   )` the host asks its addon where its player stands (`hlamp_spot`) and
//!   that place goes to everyone; every other player is moved there.
//! - **Nobody dies.** Every game runs with `buddha 1`, so health stops at 1;
//!   the addon says `DOWN`, and the app brings that player back with full
//!   health at the checkpoint or next to another player. No game loads a
//!   save, so nobody else's world changes.

use hlamp_net::Transform;

/// How high the eyes are above the feet without VR (the `POSE` head of a
/// player without a headset is its eyes).
pub const EYE_HEIGHT: f32 = 64.0;

/// How far above the floor a player is put, so it drops onto it rather than
/// into it.
pub const LIFT: f32 = 4.0;

/// How long after the host's game has loaded the new map (the session's
/// `Map`) a client's game starts following its level change. Two games on
/// one PC share the files a level change goes through (`save/*.hl?`):
/// changing level at the same moment, the host's player arrived with the
/// client's health; so the client goes once the host's player is in (HM-34
/// runs).
pub const FOLLOW_AFTER: std::time::Duration = std::time::Duration::from_secs(1);

/// What every game runs once the addon is up: cheats (for `buddha`), and
/// health that stops at 1 instead of a death that would load a save.
pub const NO_DEATH: &str = "sv_cheats 1;buddha 1";

/// The game's own save right after a level change writes the new map's
/// state where another game on the same PC loads it when it changes level
/// there, which crashed that game in HM-34's runs. So clients never make it,
/// and the host turns it off while its game changes level and back on a
/// few seconds after arriving ([`ARRIVAL_SAVE_BACK`]); the host's app makes
/// that checkpoint itself. `sv_autosave 0` also stops the map's
/// `logic_autosave`s, so the host keeps it on otherwise.
pub const NO_ARRIVAL_SAVE: &str = "sv_autosave 0";
pub const ARRIVAL_SAVE: &str = "sv_autosave 1";
pub const ARRIVAL_SAVE_BACK: std::time::Duration = std::time::Duration::from_secs(4);

/// The save folder each game uses while in a session, under the game's
/// `save` folder, by slot (the host is 0): HLA-MP's level changes and
/// checkpoints never touch the player's own saves, and two games on one PC
/// never share the save a level change goes through.
pub fn save_folder_command(slot: u8) -> String {
    format!("save_set_subdirectory hlamp_{slot}")
}

/// The game's line at the start of a level change: `Changelevel <map>
/// <landmark>` gives (map, landmark). The later `Changelevel (<map>)` and
/// the engine's `... Changelevel (<map>), 4 )` are not it.
pub fn parse_changelevel(line: &str) -> Option<(String, String)> {
    let rest = line.trim().strip_prefix("Changelevel ")?;
    let mut words = rest.split_whitespace();
    let map = words.next()?;
    if map.starts_with('(') {
        return None;
    }
    let landmark = words.next().unwrap_or("");
    Some((map.to_string(), landmark.to_string()))
}

/// The game's line just before a level change, saying where the player
/// stands: `Transitioning -- setpos X Y Z;setang P Y R`.
pub fn parse_transitioning(line: &str) -> Option<Transform> {
    let rest = line.trim().strip_prefix("Transitioning -- setpos ")?;
    let (pos, ang) = match rest.split_once(";setang ") {
        Some((p, a)) => (p, Some(a)),
        None => (rest, None),
    };
    let nums = |s: &str| -> Option<[f32; 3]> {
        let v: Vec<f32> = s
            .split_whitespace()
            .map(|w| w.trim_end_matches(';').parse().ok())
            .collect::<Option<Vec<f32>>>()?;
        (v.len() >= 3).then(|| [v[0], v[1], v[2]])
    };
    Some(Transform {
        pos: nums(pos)?,
        ang: ang.and_then(nums).unwrap_or([0.0; 3]),
    })
}

/// The game's line when it has made an autosave (a checkpoint). The save
/// of the map being left on a level change is `ExecuteSave( <map> )`, and
/// a quick save is `quick`: neither is a checkpoint.
pub fn is_autosave(line: &str) -> bool {
    line.contains("ExecuteSave( autosave )")
}

/// Where a player's feet are, from the head of its `POSE` (eyes without
/// VR), lifted a little.
pub fn feet_of_head(head: &Transform) -> Transform {
    Transform {
        pos: [head.pos[0], head.pos[1], head.pos[2] - EYE_HEIGHT + LIFT],
        ang: [0.0, head.ang[1], 0.0],
    }
}

/// `hlamp_tp`: moves our player's feet to `at`, facing its yaw. `why` is
/// echoed in the addon's answer (a single word).
pub fn tp_command(at: &Transform, why: &str) -> String {
    format!(
        "hlamp_tp {:.2} {:.2} {:.2} {:.2} {why}",
        at.pos[0], at.pos[1], at.pos[2], at.ang[1]
    )
}

/// `hlamp_respawn`: full health, and moved to `at` when given.
pub fn respawn_command(at: Option<&Transform>) -> String {
    match at {
        Some(t) => format!(
            "hlamp_respawn {:.2} {:.2} {:.2} {:.2}",
            t.pos[0], t.pos[1], t.pos[2], t.ang[1]
        ),
        None => "hlamp_respawn".to_string(),
    }
}

/// A client following the host's level change (`hlamp_follow`): our player
/// goes where the host's stood, then our game changes level the same way
/// (its own trigger there, or the console's `changelevel`), so the landmark
/// carries it to the same place in the new map, with what it holds.
pub fn follow_command(at: &Transform, map: &str, landmark: &str) -> String {
    let landmark = if landmark.is_empty() { "-" } else { landmark };
    format!(
        "hlamp_follow {:.2} {:.2} {:.2} {:.2} {map} {landmark}",
        at.pos[0], at.pos[1], at.pos[2], at.ang[1]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changelevel_lines() {
        assert_eq!(
            parse_changelevel("Changelevel a2_pistol @tunnels_intro_landmark"),
            Some(("a2_pistol".into(), "@tunnels_intro_landmark".into()))
        );
        assert_eq!(
            parse_changelevel("Changelevel a2_hideout @tunnels_landmark\n"),
            Some(("a2_hideout".into(), "@tunnels_landmark".into()))
        );
        assert_eq!(parse_changelevel("Changelevel (a2_pistol)"), None);
        assert_eq!(
            parse_changelevel("CHostStateMgr::QueueNewRequest( Changelevel (a2_pistol), 4 )"),
            None
        );
        assert_eq!(
            parse_changelevel("SV:  CNetworkServerService::StartChangeLevel( @x )"),
            None
        );
        assert_eq!(
            parse_changelevel("Changelevel a1_intro_world"),
            Some(("a1_intro_world".into(), String::new()))
        );
    }

    #[test]
    fn transitioning_line() {
        let t = parse_transitioning(
            "Transitioning -- setpos -3420.000000 3150.000000 20.000000;setang 0.000000 90.500000 0.000000",
        )
        .unwrap();
        assert_eq!(t.pos, [-3420.0, 3150.0, 20.0]);
        assert_eq!(t.ang, [0.0, 90.5, 0.0]);
        let t = parse_transitioning("Transitioning -- setpos 1 2 3").unwrap();
        assert_eq!(t.ang, [0.0; 3]);
        assert!(parse_transitioning("Transitioning -- setpos x y").is_none());
        assert!(parse_transitioning("setpos 1 2 3").is_none());
    }

    #[test]
    fn autosave_lines() {
        assert!(is_autosave("ExecuteSave( autosave ) took 18.431609 msec"));
        assert!(!is_autosave(
            "ExecuteSave( a2_quarantine_entrance ) took 20.7 msec"
        ));
        assert!(!is_autosave("Saving game to save\\autosave.sav..."));
    }

    #[test]
    fn commands() {
        let at = Transform {
            pos: [1.0, -2.5, 300.0],
            ang: [10.0, 45.0, 5.0],
        };
        assert_eq!(tp_command(&at, "cp"), "hlamp_tp 1.00 -2.50 300.00 45.00 cp");
        assert_eq!(respawn_command(None), "hlamp_respawn");
        assert_eq!(save_folder_command(2), "save_set_subdirectory hlamp_2");
        assert_eq!(
            respawn_command(Some(&at)),
            "hlamp_respawn 1.00 -2.50 300.00 45.00"
        );
        assert_eq!(
            follow_command(&at, "a2_pistol", "@tunnels_intro_landmark"),
            "hlamp_follow 1.00 -2.50 300.00 45.00 a2_pistol @tunnels_intro_landmark"
        );
        assert_eq!(
            follow_command(&at, "a1_intro_world", ""),
            "hlamp_follow 1.00 -2.50 300.00 45.00 a1_intro_world -"
        );
        let f = feet_of_head(&Transform {
            pos: [0.0, 0.0, 100.0],
            ang: [20.0, 90.0, 0.0],
        });
        assert_eq!(f.pos, [0.0, 0.0, 40.0]);
        assert_eq!(f.ang, [0.0, 90.0, 0.0]);
    }
}
