//! Level changes, checkpoints and respawn (HM-34): reading the game's own
//! console lines and the addon commands that move or bring back our player.
//! How it works is in `docs/systems/levels.md` (the reasoning in
//! `docs/projects/P-1-history.md`, "Level changes, checkpoints and respawn");
//! [`crate::app`] does it.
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
//! - **Everyone arrives together (HM-46).** A client's game starts its level
//!   change as soon as it hears of the host's, unless another game on the
//!   same PC is changing level (they share files then, see [`ChangeLock`]).
//!   Once the host's game has loaded and listed the new map it is held
//!   frozen ([`FREEZE`]) until every player's game has loaded it too
//!   ([`LevelHold`]), or [`HOLD_LIMIT`] passes; a client's game that loads
//!   first is held the same way. Then everyone is let go at once.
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

/// How long after its game has arrived in the new map an app keeps the
/// [`ChangeLock`], so another game on the same PC starts its level change
/// only once this one's player is in. Two games on one PC share the files
/// a level change goes through (`save/*.hl?`): changing level at the same
/// moment, the host's player arrived with the client's health (HM-34 runs).
pub const FOLLOW_AFTER: std::time::Duration = std::time::Duration::from_secs(1);

/// How a game is held still while others load (HM-46): game time stops,
/// so enemies, physics, scripts and the map's logic all wait, while the
/// game keeps drawing frames and answering its console. `host_timescale`
/// is a cheat (every game in a session runs `sv_cheats 1`). Measured in
/// quiet games: the game takes `host_timescale 0` as 0.001, so a held game
/// runs one frame (1/90 s) about every 11 s: 0.02 s of game time in an
/// 18 s hold, the addon's think twice; console commands and the addon's
/// own commands still answer at once. KCOM froze its games with it while
/// waiting for players, in VR. The game's own pause (`setpause`) stops
/// game time too, but it is the pause the player sees and it names the
/// player who paused in the console; see `docs/systems/levels.md` (HM-46:
/// everyone arrives together).
pub const FREEZE: &str = "sv_cheats 1;host_timescale 0";

/// Lets a held game go, back at its usual speed (1 in play; a check may
/// run games faster).
pub fn unfreeze_command(scale: f32) -> String {
    format!("host_timescale {scale}")
}

/// How long a level change waits for players still loading, by default
/// (`--hold-limit`). Whoever hasn't loaded by then joins as a late joiner
/// does, and the others go on.
pub const HOLD_LIMIT: std::time::Duration = std::time::Duration::from_secs(90);

/// A client's game held after a level change goes on by itself this long
/// past the hold limit if the host's word never comes.
pub const HOLD_SPARE: std::time::Duration = std::time::Duration::from_secs(30);

/// The host's wait after a level change (HM-46): its game is held until
/// every player expected has loaded the new map generation, or the time
/// limit passes. A player who leaves no longer counts. Pure state, so the
/// rules are tested without games.
#[derive(Clone, Debug)]
pub struct LevelHold {
    started: std::time::Instant,
    limit: std::time::Duration,
    waiting: std::collections::BTreeSet<u8>,
}

impl LevelHold {
    /// Starts holding at `now` for the players `expected` (the clients
    /// whose games take part), of whom `loaded` already have the new map
    /// (a client whose game loaded before the host's was listed). None when
    /// nobody is left to wait for.
    pub fn start(
        now: std::time::Instant,
        limit: std::time::Duration,
        expected: impl IntoIterator<Item = u8>,
        loaded: &std::collections::BTreeSet<u8>,
    ) -> Option<LevelHold> {
        let waiting: std::collections::BTreeSet<u8> = expected
            .into_iter()
            .filter(|s| !loaded.contains(s))
            .collect();
        (!waiting.is_empty()).then_some(LevelHold {
            started: now,
            limit,
            waiting,
        })
    }

    /// `slot`'s game has loaded. True when that changed who is waited for.
    pub fn loaded(&mut self, slot: u8) -> bool {
        self.waiting.remove(&slot)
    }

    /// `slot` left the session while loading: it no longer counts.
    pub fn left(&mut self, slot: u8) -> bool {
        self.waiting.remove(&slot)
    }

    /// Who is still loading, by slot.
    pub fn waiting(&self) -> Vec<u8> {
        self.waiting.iter().copied().collect()
    }

    /// How long the hold has lasted.
    pub fn held_for(&self, now: std::time::Instant) -> std::time::Duration {
        now.saturating_duration_since(self.started)
    }

    /// Whether everyone may go now: all loaded, or the time limit passed.
    /// Then it gives who was still loading (to join as late joiners).
    pub fn done(&self, now: std::time::Instant) -> Option<Vec<u8>> {
        if self.waiting.is_empty() {
            Some(Vec::new())
        } else if self.held_for(now) >= self.limit {
            Some(self.waiting())
        } else {
            None
        }
    }
}

/// Where the games on one PC take turns changing level (HM-46): next to
/// the game's saves, since what they share is the game's `save` folder.
pub fn change_lock_path(game_dir: &std::path::Path) -> std::path::PathBuf {
    game_dir
        .join("game")
        .join("hlvr")
        .join("save")
        .join("hlamp_levelchange.lock")
}

/// Games on one PC take turns changing level (HM-46). A level change goes
/// through files every game on a PC shares (`save/*.hl?`, whatever save
/// folder is set): two games changing level at once mixed up their
/// players' health in HM-34's runs. So each app holds this lock from its
/// game's level change until a second after it has arrived; another app on
/// the same PC waits for it, while games on other PCs never see it and
/// change level at once. A lock file left by an app that died is taken
/// over once it is [`ChangeLock::STALE`] old.
#[derive(Debug)]
pub struct ChangeLock {
    path: std::path::PathBuf,
    held: bool,
}

impl ChangeLock {
    /// A lock file older than this was left behind (a level change takes
    /// well under it).
    pub const STALE: std::time::Duration = std::time::Duration::from_secs(120);

    pub fn new(path: std::path::PathBuf) -> ChangeLock {
        ChangeLock { path, held: false }
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    /// Takes the lock if it is free (or already ours). False while another
    /// app holds it. A folder that can't be written takes no lock at all,
    /// so the level change goes on.
    pub fn try_take(&mut self) -> bool {
        if self.held {
            return true;
        }
        match self.create() {
            Ok(()) => {
                self.held = true;
                true
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let stale = std::fs::metadata(&self.path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age >= Self::STALE);
                if stale {
                    let _ = std::fs::remove_file(&self.path);
                    if self.create().is_ok() {
                        self.held = true;
                        return true;
                    }
                }
                false
            }
            Err(_) => true,
        }
    }

    fn create(&self) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&self.path)?;
        use std::io::Write;
        let _ = writeln!(
            f,
            "HLA-MP level change in progress (process {})",
            std::process::id()
        );
        Ok(())
    }

    /// Lets the next game on this PC change level.
    pub fn release(&mut self) {
        if self.held {
            self.held = false;
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

impl Drop for ChangeLock {
    fn drop(&mut self) {
        self.release();
    }
}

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
/// A console `changelevel` prints `Changelevel to <map>`: that is
/// [`parse_console_changelevel`], never the map "to" (HM-363).
pub fn parse_changelevel(line: &str) -> Option<(String, String)> {
    let rest = line.trim().strip_prefix("Changelevel ")?;
    let mut words = rest.split_whitespace();
    let map = words.next()?;
    if map.starts_with('(') || map == "to" {
        return None;
    }
    let landmark = words.next().unwrap_or("");
    Some((map.to_string(), landmark.to_string()))
}

/// HM-363: a `changelevel <map>` typed in the game's console (or sent
/// through the command port) prints `Changelevel to <map>`. No trigger and
/// no landmark go with it, so a client can't follow it the way it follows a
/// level change: the host's app treats it as a new map for the session.
pub fn parse_console_changelevel(line: &str) -> Option<&str> {
    let map = line.trim().strip_prefix("Changelevel to ")?.trim();
    (!map.is_empty() && !map.contains(char::is_whitespace)).then_some(map)
}

/// HM-363: the game's line when it starts loading a map from scratch (a
/// console `map`, the app's own `addon_play`, the main menu's `startup`):
/// `CHostStateMgr::QueueNewRequest( Loading (<map>), <n> )` gives the map.
/// A level change is `Transition ...` instead, and the menu `Idle ...`.
pub fn parse_map_loading(line: &str) -> Option<&str> {
    let rest = line
        .trim()
        .strip_prefix("CHostStateMgr::QueueNewRequest( Loading (")?;
    let map = rest.split_once(')')?.0.trim();
    (!map.is_empty() && !map.contains(char::is_whitespace)).then_some(map)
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

/// HM-354: how far from the map's centre, on any axis, a place can be and
/// still be in the map. Source 2's world ends at 16384 units; a player past
/// that (a desktop host that flew out, at about -23829, 19637, -11343) is
/// out of the map, and nobody can stand next to it.
pub const MAP_LIMIT: f32 = 16384.0;

/// HM-354: is `at` inside the map (every axis within [`MAP_LIMIT`], and a
/// real number)? Whether there is a floor under it only the game knows:
/// `hlamp_respawn` checks that and falls back to our player's last safe
/// place.
pub fn in_map(at: &Transform) -> bool {
    at.pos.iter().all(|v| v.is_finite() && v.abs() <= MAP_LIMIT)
}

/// HM-354: where our player comes back after going down, with words for
/// the log. The checkpoint first; else next to another player whose feet
/// are in the map (the host, slot 0, first); else no place, and the addon
/// keeps our player where it is, or takes it to its last safe place when
/// there is no floor there.
pub fn respawn_place<'a>(
    checkpoint: Option<(Transform, &str)>,
    players: impl IntoIterator<Item = (u8, &'a Transform)>,
) -> (Option<Transform>, String) {
    if let Some((at, name)) = checkpoint {
        if in_map(&at) {
            return (Some(at), format!("at the checkpoint {name}"));
        }
    }
    let mut others: Vec<(u8, Transform)> = players
        .into_iter()
        .map(|(s, head)| (s, feet_of_head(head)))
        .filter(|(_, feet)| in_map(feet))
        .collect();
    others.sort_by_key(|(s, _)| *s);
    match others.into_iter().next() {
        Some((slot, at)) => (Some(at), format!("next to slot {slot}")),
        None => (
            None,
            "where it is, or its last safe place (nobody else in the map to go to)".to_string(),
        ),
    }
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

/// HM-90: the landmark the game makes up when map logic loads a map with
/// a `map` command (a `point_clientcommand`, as at the end of
/// `a1_intro_world`): `Changelevel a1_intro_world_2
/// a1_intro_world_to_a1_intro_world_2`, `<from>_to_<to>`. No map has it
/// ("Can't find landmark"): the player arrives at the new map's start, with
/// what stood near it carried over. A console `changelevel` given it is
/// refused ("malformed map options"), and the console's `map`, or a
/// `point_clientcommand` the script makes, loads the map from scratch
/// without the addon ("Script not found"; HM-90 runs). So a client sends
/// the same `map` command through the map's own `point_clientcommand`
/// ([`map_command`]).
pub fn is_map_command_landmark(from: &str, to: &str, landmark: &str) -> bool {
    !from.is_empty() && landmark == format!("{from}_to_{to}")
}

/// HM-90: a client following map logic's `map` command sends it too,
/// through the map's own `point_clientcommand` (`hlamp_mapcmd`).
pub fn map_command(map: &str) -> String {
    format!("hlamp_mapcmd {map}")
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
        // HM-363: a console `changelevel` (the 2026-12-16 session's line).
        assert_eq!(parse_changelevel("Changelevel to a1_intro_world"), None);
        assert_eq!(
            parse_console_changelevel("Changelevel to a1_intro_world"),
            Some("a1_intro_world")
        );
        assert_eq!(parse_console_changelevel("Changelevel to "), None);
        assert_eq!(
            parse_console_changelevel("Changelevel a2_pistol @tunnels_intro_landmark"),
            None
        );
    }

    #[test]
    fn reads_a_map_load() {
        assert_eq!(
            parse_map_loading("CHostStateMgr::QueueNewRequest( Loading (a2_pistol), 5 )"),
            Some("a2_pistol")
        );
        assert_eq!(
            parse_map_loading("CHostStateMgr::QueueNewRequest( Loading (startup), 2 )"),
            Some("startup")
        );
        assert_eq!(
            parse_map_loading(
                "CHostStateMgr::QueueNewRequest( Transition Return (a1_intro_world [returning to :a1_intro_world]), 4 )"
            ),
            None
        );
        assert_eq!(
            parse_map_loading("CHostStateMgr::QueueNewRequest( Idle (mainmenu), 1 )"),
            None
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

    fn set(slots: &[u8]) -> std::collections::BTreeSet<u8> {
        slots.iter().copied().collect()
    }

    #[test]
    fn a_level_change_holds_until_everyone_has_loaded() {
        let t0 = std::time::Instant::now();
        let mut h = LevelHold::start(t0, HOLD_LIMIT, [1, 2], &set(&[])).unwrap();
        assert_eq!(h.waiting(), vec![1, 2]);
        assert_eq!(h.done(t0 + std::time::Duration::from_secs(30)), None);
        assert!(h.loaded(2));
        assert!(!h.loaded(2), "a repeat changes nothing");
        assert_eq!(h.waiting(), vec![1]);
        assert_eq!(h.done(t0 + std::time::Duration::from_secs(31)), None);
        assert!(h.loaded(1));
        assert_eq!(
            h.done(t0 + std::time::Duration::from_secs(32)),
            Some(vec![])
        );
    }

    #[test]
    fn the_time_limit_lets_the_others_go() {
        let t0 = std::time::Instant::now();
        let limit = std::time::Duration::from_secs(90);
        let mut h = LevelHold::start(t0, limit, [1, 2, 3], &set(&[])).unwrap();
        h.loaded(1);
        assert_eq!(h.done(t0 + std::time::Duration::from_secs(89)), None);
        // 2 and 3 never loaded: they join as late joiners do.
        assert_eq!(h.done(t0 + limit), Some(vec![2, 3]));
    }

    #[test]
    fn a_player_who_leaves_while_loading_no_longer_counts() {
        let t0 = std::time::Instant::now();
        let mut h = LevelHold::start(t0, HOLD_LIMIT, [1, 2], &set(&[])).unwrap();
        h.loaded(1);
        assert!(h.left(2));
        assert_eq!(h.done(t0), Some(vec![]));
        // Leaving after loading changes nothing.
        let mut h = LevelHold::start(t0, HOLD_LIMIT, [1, 2], &set(&[])).unwrap();
        h.loaded(1);
        assert!(!h.left(1));
        assert_eq!(h.waiting(), vec![2]);
    }

    #[test]
    fn a_client_ready_before_the_host_is_not_waited_for() {
        let t0 = std::time::Instant::now();
        // Slot 1's game loaded before the host's was listed.
        let h = LevelHold::start(t0, HOLD_LIMIT, [1, 2], &set(&[1])).unwrap();
        assert_eq!(h.waiting(), vec![2]);
        // Everyone was in first: no hold at all.
        assert!(LevelHold::start(t0, HOLD_LIMIT, [1, 2], &set(&[1, 2])).is_none());
        assert!(LevelHold::start(t0, HOLD_LIMIT, [], &set(&[])).is_none());
    }

    #[test]
    fn games_on_one_pc_take_turns_changing_level() {
        let dir = std::env::temp_dir().join(format!(
            "hlamp-lock-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("save").join("hlamp_levelchange.lock");
        let mut host = ChangeLock::new(path.clone());
        let mut client = ChangeLock::new(path.clone());
        assert!(host.try_take());
        assert!(host.try_take(), "taking it again is fine");
        assert!(!client.try_take(), "the other game waits");
        host.release();
        assert!(client.try_take());
        assert!(!host.try_take());
        drop(client);
        assert!(host.try_take(), "dropping the lock lets it go");
        host.release();
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_lock_sits_next_to_the_games_saves() {
        let p = change_lock_path(std::path::Path::new("Half-Life Alyx"));
        assert!(p.ends_with("game/hlvr/save/hlamp_levelchange.lock"));
    }

    fn head(x: f32, y: f32, z: f32) -> Transform {
        Transform {
            pos: [x, y, z],
            ang: [0.0, 90.0, 0.0],
        }
    }

    /// HM-354: the 2026-12-16 VR session: the host had flown out of the map
    /// (about -23829, 19637, -11343) and the client came back next to it.
    #[test]
    fn a_respawn_never_goes_next_to_a_player_out_of_the_map() {
        let out = head(-23829.0, 19637.0, -11343.0);
        assert!(!in_map(&out));
        assert!(in_map(&head(-16384.0, 16384.0, 0.0)));
        assert!(!in_map(&head(f32::NAN, 0.0, 0.0)));

        // Only the host, out of the map: no place; the addon decides
        // (where it is, or its last safe place).
        let (at, said) = respawn_place(None, [(0u8, &out)]);
        assert_eq!(at, None);
        assert!(said.contains("last safe place"), "{said}");

        // The host out, another player in: next to that one.
        let other = head(100.0, 200.0, 364.0);
        let (at, said) = respawn_place(None, [(0u8, &out), (2u8, &other)]);
        assert_eq!(at, Some(feet_of_head(&other)));
        assert_eq!(said, "next to slot 2");

        // The host in the map comes first.
        let host = head(5.0, 6.0, 64.0);
        let (at, said) = respawn_place(None, [(2u8, &other), (0u8, &host)]);
        assert_eq!(at, Some(feet_of_head(&host)));
        assert_eq!(said, "next to slot 0");

        // The checkpoint comes before anyone.
        let cp = head(835.0, 413.75, 336.0);
        let (at, said) = respawn_place(Some((cp.clone(), "autosave")), [(0u8, &host)]);
        assert_eq!(at, Some(cp));
        assert_eq!(said, "at the checkpoint autosave");

        // A checkpoint out of the map is passed over too.
        let (at, _) = respawn_place(Some((out.clone(), "bad")), [(0u8, &host)]);
        assert_eq!(at, Some(feet_of_head(&host)));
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
        assert_eq!(unfreeze_command(1.0), "host_timescale 1");
        assert_eq!(unfreeze_command(4.0), "host_timescale 4");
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
        assert!(is_map_command_landmark(
            "a1_intro_world",
            "a1_intro_world_2",
            "a1_intro_world_to_a1_intro_world_2"
        ));
        assert!(!is_map_command_landmark(
            "a1_intro_world_2",
            "a2_quarantine_entrance",
            "@landmark_traincar"
        ));
        assert!(!is_map_command_landmark("", "b", "_to_b"));
        assert_eq!(
            map_command("a1_intro_world_2"),
            "hlamp_mapcmd a1_intro_world_2"
        );
        let f = feet_of_head(&Transform {
            pos: [0.0, 0.0, 100.0],
            ang: [20.0, 90.0, 0.0],
        });
        assert_eq!(f.pos, [0.0, 0.0, 40.0]);
        assert_eq!(f.ang, [0.0, 90.0, 0.0]);
    }
}
