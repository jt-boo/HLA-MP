//! The two-game check (HM-18): two real copies of the game on one PC, each
//! with its own `hlamp` app, one hosting and one joining over the local
//! transport. Each game must draw the other player where that player is.
//!
//! Without a headset the players can't move by themselves, so the check
//! moves them with `setpos` over each game's console. The addon reports a
//! player without VR as its eyes (`POSE` lines, no hands), so after a move,
//! once both players stand still, the other game's dump must show that
//! player's avatar head where its own game's `POSE` line says the eyes are
//! (the HM-15 tolerances: [`check::POS_TOLERANCE`], [`check::ANG_TOLERANCE`]).
//!
//! Steps:
//! 1. the host app gets the addon running in the map in the first game;
//!    [`Options::join_after`] later the caller's `start_client` starts the
//!    second game (closing the first one's instance lock) and its app,
//!    which joins the session (one map load at a time);
//! 2. the client app gets the addon running in the host's map;
//! 3. each game draws the other player, at the place that player is;
//! 4. [`Options::moves`] times, both players are moved (`setpos`) and each
//!    game's avatar of the other must follow;
//! 5. with [`Options::bots`] bots joined (2 by default), both games draw 3
//!    others: the bots following their patterns, the other player where it
//!    stands; the players move once more;
//! 6. the bots leave (each game draws 1 other again), then the client leaves
//!    (the host game draws none).
//!
//! With [`Options::world`] (HM-29), after step 3 both games must have listed
//! and matched the map's shared entities; then an entity is removed in the
//! host's game and must be removed in the client's, with nothing coming back
//! to the host (no request, no second change).
//!
//! With [`Options::doors`] (HM-30), after that: a button pressed by the
//! client's player is pressed once in the host's game and counted once in
//! both; a button pressed in both games at the same moment is one press; a
//! door the client's player opens (`ent_fire`) is opened by the host's game
//! and ends the same in both, without the client's door being opened twice;
//! the client's player put into a trigger (`setpos`) fires the host's; and
//! every door and button ends the same in both games.
//!
//! With [`Options::props`] (HM-31), after that: the client's player picks a
//! prop up and throws it (`hlamp_wgrab`, `hlamp_wthrow`: no hands without
//! VR): the host's world must give it to the client and take it back at its
//! rest, and both games must end with it exactly there; a prop knocked in
//! the host's game (`hlamp_wpush`) the same; both games pick up one prop at
//! the same moment: one owns it, the other's game drops it and follows,
//! and it ends the same in both; 20 props knocked at once in the host's game
//! all end at exactly the same rests in both; a breakable the client's
//! player breaks breaks in the host's game.
//!
//! With [`Options::enemies`] (HM-32; a map with floor around the player's
//! start, such as `a2_pistol`), after that: every enemy of the host's game
//! has a puppet in the client's game where the host's enemy stands; a zombie
//! the host's game makes goes after the client's avatar (the nearest
//! player), and the client's puppet follows it within a few units with the
//! host's animation; its hit reaches the client's player; five quick hits
//! by the client's player kill it once in the host's game, never in the
//! client's by itself, and both games show a ragdoll.
//!
//! With [`Options::levels`] (HM-34; with [`Options::world`], on
//! `a2_quarantine_entrance`), after that: the client's player is hurt a
//! little so the two players' health differ; the host's player put into the
//! level change (`setpos`) takes both games to `a2_pistol`, each player
//! keeping its own health, the client's player arriving where the host's
//! did, and each game draws the other there; an autosave in the host's game
//! (`ent_fire @autosave Save`) moves the client's player to where the host's
//! stands; the client's player killed by console (`hlamp_whurt 500`) comes
//! back with full health at that checkpoint, while neither game loads a map
//! and the client's doors and props stay as they were.
//!
//! With [`Options::late`] (HM-35; on `a2_pistol`), before the second game
//! starts the host's game plays alone: its player walks into a
//! `trigger_once`, a door is opened, the crank wheel is solved, a prop is
//! knocked to a new rest, a breakable is broken, an enemy is killed and a
//! zombie made. Once the second game has joined, every shared entity must
//! be the same in both games (`hlamp_winfo`: there or gone, a door's state
//! and place, presses, a puzzle's state, a prop's place, the flags the
//! client has from the host), every living enemy drawn by a puppet where
//! the host's stands and the dead ones gone, and the roller door the wheel
//! opens at the same height.
//!
//! With [`Options::desync`] (HM-40; with [`Options::world`], on a map with
//! doors and props such as `a2_quarantine_entrance`): a prop is knocked to a
//! rest in the host's game; then in the client's game, behind the sync's
//! back (`hlamp_wdesync`: nothing reported, no put-back of the addon's own),
//! a shut door is opened, that prop moved 40 units, another prop removed and
//! a headcrab made. Within [`DESYNC_WITHIN`] the desync repair must have put
//! each back (the door shut, the prop at the host's rest, the lost prop made
//! again) and removed the headcrab, and the client's app must count them.
//!
//! The game takes one console client at a time and the app is it, so the
//! check reads each game through its app ([`App::tap_console`]).

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hlamp_app::{App, ConsoleStats, ConsoleTap, GameState, WorldStats};
use hlamp_check::check::{self, Failure, AVATAR_FAIL_ON};
use hlamp_check::protocol::{self, Avatar, LocalPose};
use hlamp_net::local::{LocalClient, LocalHost};
use hlamp_net::world::flags;
use hlamp_net::{Conditions, Transport, World};

use crate::bot::Bot;
use crate::route::{self, Action, Route, Who};
use crate::scenario::{best_match, FOLLOW_TOLERANCE, FOLLOW_WINDOW};

/// How soon the desync repair must have put a client's game back (HM-40):
/// a digest every 2 s, the look, the reply and the repair.
pub const DESYNC_WITHIN: Duration = Duration::from_secs(5);

/// How many shut doors the desync check tries before giving up (HM-71):
/// some shut doors never open on Open (a2_pistol's), so it passes over
/// those.
const DESYNC_DOOR_TRIES: usize = 12;

/// How long the desync check waits for a door it opened to start (HM-71).
const DESYNC_DOOR_START: Duration = Duration::from_millis(2500);

/// How high the eyes are above the player's origin, which `setpos` sets.
/// A move puts the origin this far below the eyes plus [`LIFT`], so the
/// player drops onto the floor instead of into it.
pub const EYE_HEIGHT: f32 = 64.0;
pub const LIFT: f32 = 4.0;

/// A player counts as standing still once its `POSE` has not changed (by
/// more than [`check::part_error`] 0.05 units / 0.2 degrees) for this long.
pub const STILL_FOR: Duration = Duration::from_millis(500);

/// How many times a dump is taken again because the other player moved
/// meanwhile (in watch mode the tester's mouse can turn a player).
pub const MOVED_TRIES: usize = 5;

/// How the check runs.
#[derive(Clone, Debug)]
pub struct Options {
    /// The map the host loads with the addon (the client follows).
    pub map: String,
    /// Moves of both players before the bots join.
    pub moves: usize,
    /// How far (game units) each move takes a player: the host along x, the
    /// client along y, back and forth.
    pub step: f32,
    /// Bots that join the host's session after the moves (0: none).
    pub bots: usize,
    /// Until both apps have the addon running in the map (game starts
    /// included).
    pub load: Duration,
    /// For each answer: a dump, avatars appearing, players standing still.
    pub reply: Duration,
    /// How long the host's addon runs before the second game starts, and
    /// both addons before avatars are checked (HM-22: models still loading
    /// in the first moments after the addon starts).
    pub join_after: Duration,
    /// The command that moves a player, followed by ` X Y Z`. `setpos` is
    /// a cheat: without `sv_cheats 1` the game ignores it without a word.
    pub setpos: String,
    /// Network conditions for the bots' end of each connection (the apps'
    /// ends are set where their transports are made): `--net bad`.
    pub net: Conditions,
    /// Also check the shared world (`--world`).
    pub world: bool,
    /// Also check doors, buttons and triggers (`--doors`, HM-30; a map with
    /// all three, such as `a2_hideout`).
    pub doors: bool,
    /// Also check physics props (`--props`, HM-31; a map with many, such as
    /// `a2_quarantine_entrance`).
    pub props: bool,
    /// Also check enemies (`--enemies`, HM-32; `a2_pistol`).
    pub enemies: bool,
    /// Also check the armored, poison and fast headcrabs (`--crabs`, HM-94;
    /// with `--world`, on `a2_headcrabs_tunnel`): see [`Rig::check_crabs`].
    pub crabs: bool,
    /// Also check manhacks (`--manhacks`, HM-95; with `--world`, on
    /// `a2_drainage`): see [`Rig::check_manhacks`].
    pub manhacks: bool,
    /// Also check Combine grunts (`--grunts`, HM-96; with `--world`, on
    /// `a2_train_yard`): see [`Rig::check_grunts`].
    pub grunts: bool,
    /// Also check thrown objects on enemies (`--thrown`, HM-56; with
    /// `--world`, on `a2_pistol`): see [`Rig::check_thrown`].
    pub thrown: bool,
    /// Also measure a client's attacks against the host's, side by side
    /// (`--hits`, HM-336; with `--world`, on `a2_train_yard`): see
    /// [`Rig::check_hits`].
    pub hits: bool,
    /// Only these kinds' classes in `--hits` (`--hits-only`, HM-336);
    /// empty: every kind of [`HIT_KINDS`].
    pub hits_only: Vec<String>,
    /// Also check the glass-smasher zombie (`--glass`, HM-69; with
    /// `--world`, on `a2_hideout`): see [`Rig::check_glass`].
    pub glass: bool,
    /// Also check windows the client's player breaks (`--panes`, HM-70;
    /// with `--world`, on `a2_pistol`): see [`Rig::check_panes`].
    pub panes: bool,
    /// Also check the act-busy zombie (`--busy`, HM-60; with `--world`,
    /// on `a2_hideout`): see [`Rig::check_busy`].
    pub busy: bool,
    /// Also check a prop held by its constraints swinging (`--tied`,
    /// HM-74; with `--world`, on `a2_pistol`): see [`Rig::check_tied`].
    pub tied: bool,
    /// Measure props a puppet walks through (`--shove 1|0|auto`, HM-62;
    /// with `--world`, on `a2_pistol`), with the client's puppets'
    /// collision set so: see [`Rig::check_shove`].
    pub shove: Option<String>,
    /// With `--enemies` (HM-52, `--shots DIR`): after the enemies step,
    /// each game's player is put in front of up to three of the host's
    /// living enemies and each game takes a picture (`jpeg_screenshot`),
    /// saved in the second folder as `<id>-host.jpg` and `<id>-client.jpg`,
    /// for comparing side by side. The first folder is the game's `game`
    /// folder, searched for the pictures by name. Watch mode only (a hidden game draws nothing).
    /// Pictures can show personal things: keep them out of the repo.
    pub shots: Option<(std::path::PathBuf, std::path::PathBuf)>,
    /// Also check the map's puzzles, solved in this game (`--puzzles
    /// client|host`, HM-33).
    pub puzzles: Option<Solver>,
    /// Also check level changes, checkpoints and respawn (`--levels`,
    /// HM-34; with `--world`, on `a2_quarantine_entrance`).
    pub levels: bool,
    /// HM-46, with `--levels`: the client's game starts following the
    /// host's level change this much later (`--slow-client SECS`), so it
    /// loads well after the host's: the host's game must stay held still
    /// (game time and a test enemy standing) until the client's has loaded,
    /// and both must be let go within a second of each other.
    pub slow_client: Option<Duration>,
    /// Join late (`--late`, HM-35; on `a2_pistol`): before the second game
    /// starts, the host's game fires a trigger, opens a door, solves the
    /// crank wheel, knocks a prop to a new rest, breaks a breakable, kills
    /// an enemy and makes a zombie; once the second game has joined, every
    /// shared entity must be the same in both games.
    pub late: bool,
    /// Check resin (`--resin`, HM-43; with [`Options::world`]): each
    /// player's find raises both players' resin by the same amount, once,
    /// and the item is gone in both games; with [`Options::late`] the
    /// host's player stores three before the second game starts, and the
    /// joiner's player must be given all three.
    pub resin: bool,
    /// HM-91 (`--weapons client|host`, with [`Options::world`], on a map
    /// with a found weapon: `a1_intro_world_2`, `a2_headcrabs_tunnel`):
    /// that game's player picks it up; it must be gone in both games, both
    /// players given it, and the host's game must run its pickup outputs
    /// once.
    pub weapons: Option<Solver>,
    /// Start the second game early (HM-57): right after the host's, so it
    /// waits at its main menu until its app joins and loads the host's map,
    /// as a friend's game often does in real play. On by default since
    /// HM-213 (it boots while the host loads, about 9 s sooner);
    /// `--after-load` turns it off, and [`Options::late`] always starts the
    /// second game after the host has played alone.
    pub early: bool,
    /// Check the desync repair (`--desync`, HM-40; with [`Options::world`],
    /// on a map with doors and props): see [`DESYNC_WITHIN`].
    pub desync: bool,
    /// Drive both games and the bots through a chapter from a route
    /// (`hlamp-bot chapter`, HM-36), comparing the shared worlds after every
    /// step. Needs [`Options::world`]; the run starts in the route's map.
    pub chapter: Option<Route>,
    /// HM-85: where the chapter run writes what it saw, step by step
    /// (`hlamp-bot runs` makes a results file of it).
    pub record: Option<crate::runs::Sink>,
    /// HM-215: the known differences of [`Options::chapter`]'s route (from
    /// `known.txt` next to it): each difference is labelled known or new,
    /// and only new ones fail the run.
    pub known: Vec<crate::known::Known>,
    /// HM-54: the game time scale for the parts where only game time
    /// passes ([`FAST`] by default, `--fast N`; 1 with `--real-time`).
    pub fast: f32,
    /// HM-263: the chapter run records every visible entity's track in
    /// both games during each step and compares them (`crate::tracks`);
    /// off with `--no-tracks`.
    pub tracks: bool,
    /// HM-263: what is meant to differ in the track compare
    /// (`expected.txt` next to the route).
    pub expected: Vec<crate::tracks::Expected>,
}

/// HM-54: how much faster than real time the games run in the parts of a
/// check where only game time passes (`host_timescale`). The highest of 2,
/// 4 and 8 with which every check still passes with the same results
/// (docs/research/testing-without-vr.md, "Faster runs").
pub const FAST: f32 = 4.0;

/// HM-263: the whole-world recorder's samples a second of game time in a
/// chapter step (the recorder's own default, HM-260's choice: a 10 s
/// flyby or ride needs no more).
pub const TRACK_HZ: u32 = 5;

/// HM-263: how long a chapter step waits for both games' `TRKSTOP` after
/// stopping the recorder; a game that doesn't answer is compared up to its
/// last line.
pub const TRACK_STOP_WAIT: Duration = Duration::from_secs(3);

/// HM-214: the timing table's phase for the host's game booting, from the
/// start of the check until it reached its main menu and the host app began
/// loading the map in it.
pub const STARTING: &str = "start the host's game";

/// Whose game solves the puzzles in the puzzles step (HM-33).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Solver {
    Client,
    Host,
}

/// How a puzzle's result shows on an entity (HM-33), read by name in both
/// games at the end of the puzzles step.
#[derive(Clone, Copy, Debug)]
enum Effect {
    /// Its model plays an animation whose name has this in it.
    Plays(&'static str),
    /// It is gone (a wall taken away).
    Gone,
    /// It moved from where it was before the puzzles (a roller door, the
    /// eye door).
    Moves,
}

/// What chapter 2's puzzles open (docs/research/puzzles-and-physics.md).
const PUZZLE_EFFECTS: &[(&str, Effect)] = &[
    ("27788_combine_locker", Effect::Plays("open")),
    ("powered_combine_door", Effect::Plays("open")),
    ("block_quarantine_tunnel", Effect::Gone),
    ("4464_139_verticaldoor_movelinear", Effect::Moves),
    ("4910_139_verticaldoor_movelinear", Effect::Moves),
    ("eye_door_move_linear", Effect::Moves),
];

/// HM-91: maps whose found weapon the map's logic makes later, with the
/// point_template the weapons check fires in the host's game to make it.
const WEAPON_SPAWNS: &[(&str, &str)] = &[("a1_intro_world_2", "pistol_template")];

/// HM-91: whether a listed class is a weapon found lying in the world (the
/// addon's `S.WEAPON`): the pistol, the shotgun and the SMG.
fn is_found_weapon(class: &str) -> bool {
    matches!(
        class,
        "item_hlvr_weapon_energygun" | "item_hlvr_weapon_shotgun" | "item_hlvr_weapon_rapidfire"
    )
}

/// HM-91: one found weapon as `hlamp_wweapons` tells it.
#[derive(Clone, Debug, PartialEq)]
struct FoundWeapon {
    id: u32,
    /// The weapon it gives (energygun, shotgun, rapidfire).
    weapon: String,
    /// How this game's player got it: `own` (picked it up), `client` (the
    /// host, when a client's player did), `host` (a client, from the
    /// host's state), `-` (not yet).
    given: String,
    /// How many times this game ran its pickup outputs.
    picks: u32,
}

/// Reads `WWEAPONS list=<id:weapon:given:picks,...>` (`-` for none).
fn parse_weapons(list: &str) -> Vec<FoundWeapon> {
    list.split(',')
        .filter_map(|part| {
            let mut f = part.split(':');
            let id = f.next()?.parse().ok()?;
            let weapon = f.next()?.to_string();
            let given = f.next()?.to_string();
            let picks = f.next()?.parse().ok()?;
            Some(FoundWeapon {
                id,
                weapon,
                given,
                picks,
            })
        })
        .collect()
}

/// The winch panel's two right buttons (`a2_hideout`): pressing both solves it.
const WINCH_SOLUTION: &[&str] = &["8271_winch_buttons_c", "8271_winch_buttons_o"];

/// Whether the second game starts right after the host's (HM-57, the
/// default since HM-213) rather than once the host's game runs the addon in
/// its map: not with `--after-load`, and never for a late join, whose host
/// plays alone before the second game starts.
pub fn starts_early(opts: &Options) -> bool {
    opts.early && !opts.late
}

impl Default for Options {
    fn default() -> Options {
        Options {
            map: "a1_intro_world".into(),
            moves: 3,
            step: 32.0,
            bots: 2,
            load: Duration::from_secs(300),
            reply: Duration::from_secs(15),
            join_after: Duration::from_secs(2),
            setpos: "sv_cheats 1;setpos".into(),
            net: Conditions::none(),
            world: false,
            doors: false,
            props: false,
            enemies: false,
            crabs: false,
            manhacks: false,
            grunts: false,
            thrown: false,
            hits: false,
            hits_only: Vec::new(),
            glass: false,
            panes: false,
            busy: false,
            tied: false,
            shove: None,
            shots: None,
            puzzles: None,
            levels: false,
            slow_client: None,
            late: false,
            resin: false,
            weapons: None,
            early: true,
            desync: false,
            chapter: None,
            record: None,
            known: Vec::new(),
            fast: FAST,
            tracks: true,
            expected: Vec::new(),
        }
    }
}

/// What the check saw.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// Moves of both players (with bots or not).
    pub moves: usize,
    /// The shortest distance a move took a player.
    pub shortest_move: f32,
    /// The largest distance of a player's avatar (in the other game) from
    /// where that player stood.
    pub worst_player: f32,
    /// Bots that joined, and the largest distance of a bot's avatar (in
    /// either game) from its pattern.
    pub bots: usize,
    pub worst_bot: f32,
    /// Lines from the games saying they dropped commands (fails the check).
    pub dropped: u64,
    /// What the world step saw (with [`Options::world`]).
    pub world: Option<String>,
    /// HM-215: the tickets of the known differences a chapter run saw.
    /// Non-empty only when it passed with nothing but known differences:
    /// `PASS except known differences HM-a, HM-b`.
    pub known: Vec<String>,
}

impl Report {
    pub fn describe(&self) -> String {
        let mut s = if self.moves == 0 {
            format!(
                "two games: each drew the other player within {:.2} units",
                self.worst_player
            )
        } else {
            format!(
                "two games: each drew the other player within {:.2} units after {} moves \
                 (each at least {:.0} units)",
                self.worst_player, self.moves, self.shortest_move
            )
        };
        if self.bots > 0 {
            s.push_str(&format!(
                "; with {} bots both drew {} others, bots within {:.2} units of their patterns",
                self.bots,
                self.bots + 1,
                self.worst_bot
            ));
        }
        if let Some(w) = &self.world {
            s.push_str(&format!("; {w}"));
        }
        s.push_str(&format!("; {} commands dropped", self.dropped));
        s
    }
}

/// What the check needs from an app, whichever side of the session it is.
pub trait Side {
    fn step(&mut self, wait: Duration);
    fn command(&mut self, cmd: &str);
    fn state(&self) -> &GameState;
    fn avatars(&self) -> &BTreeMap<u8, String>;
    fn slot(&self) -> Option<u8>;
    fn stats(&self) -> ConsoleStats;
    fn tap_console(&mut self, tap: ConsoleTap);
    fn shutdown(&mut self);
    fn world_stats(&self) -> WorldStats;
    fn world(&self) -> &World;
    /// HM-46: whether the game is held still after a level change, and
    /// when it was last held and let go.
    fn is_held(&self) -> bool {
        false
    }
    fn last_hold(&self) -> (Option<Instant>, Option<Instant>) {
        (None, None)
    }
    /// HM-76: a prop's trail in this game and the playback time now.
    fn prop_trail(&self, _id: u32) -> Option<hlamp_net::props::Trail> {
        None
    }
    fn playback_now(&self) -> Option<f64> {
        None
    }
}

impl<T: Transport> Side for App<T> {
    fn step(&mut self, wait: Duration) {
        App::step(self, wait)
    }
    fn command(&mut self, cmd: &str) {
        App::command(self, cmd)
    }
    fn state(&self) -> &GameState {
        App::state(self)
    }
    fn avatars(&self) -> &BTreeMap<u8, String> {
        App::avatars(self)
    }
    fn slot(&self) -> Option<u8> {
        App::slot(self)
    }
    fn stats(&self) -> ConsoleStats {
        App::stats(self)
    }
    fn tap_console(&mut self, tap: ConsoleTap) {
        App::tap_console(self, tap)
    }
    fn shutdown(&mut self) {
        App::shutdown(self)
    }
    fn world_stats(&self) -> WorldStats {
        App::world_stats(self).clone()
    }
    fn is_held(&self) -> bool {
        App::is_held(self)
    }
    fn last_hold(&self) -> (Option<Instant>, Option<Instant>) {
        App::last_hold(self)
    }
    fn world(&self) -> &World {
        App::world(self)
    }
    fn prop_trail(&self, id: u32) -> Option<hlamp_net::props::Trail> {
        App::prop_trail(self, id).cloned()
    }
    fn playback_now(&self) -> Option<f64> {
        App::playback_now(self)
    }
}

/// A prop the props step may use (HM-31): id, place, health if any.
type Candidate = (u32, [f32; 3], Option<i32>);

/// What one game has for an enemy (`hlamp_wnpcinfo`, HM-32).
#[derive(Clone, Debug)]
struct NpcInfo {
    /// The addon tracks it as an enemy.
    npc: bool,
    /// Its entity (the host's enemy, or a client's sleeping copy) exists.
    valid: bool,
    hp: Option<i32>,
    at: Option<hlamp_net::Transform>,
    /// Host: the code it last sent; client: the code its puppet plays.
    anim: Option<u16>,
    /// Client: the puppet exists, where it is and what it plays.
    pup: bool,
    pupat: Option<hlamp_net::Transform>,
    seq: String,
    /// Its ragdoll is in this game.
    rag: bool,
    /// How it looks in this game (HM-52, `hlamp_net::enemies::Look` text;
    /// `-` when unknown): the host's enemy, or the client's puppet; and on
    /// a client, its hidden copy and its ragdoll.
    look: String,
    copylook: String,
    raglook: String,
    /// Host: hits it landed on other players; how it chases (for failure
    /// messages: the slot, and how often it was sent and where).
    hits: u32,
    /// HM-53: shots by part (generic, head, chest): host, applied to its
    /// enemy; client, placed on its puppet. The last one as `part:amount`
    /// (host: the amount after scaling; client: the weapon's), and on a
    /// client whether the copy is bone merged onto the puppet.
    shots: [u32; 3],
    lastshot: String,
    /// HM-56: thrown objects: client, hits noticed on its puppet and the
    /// last as `speed:damage`; host, plain damage requests applied and the
    /// last amount (`n/last`).
    thrown: (u32, String),
    /// Client: the biggest change of velocity a followed prop had striking
    /// the puppet, and props followed now (failure messages).
    tdbg: String,
    /// Host (HM-342): its enemy's last hits, `time:health after:attacker`.
    hurts: String,
    merged: bool,
    /// Client: the puppet's damage outputs, and shots that met something
    /// else when placed (for failure messages).
    #[allow(dead_code)]
    pdbg: String,
    /// Once it died: milliseconds from the client game's last shot at it
    /// to its ragdoll, timed by that game.
    deathms: Option<u128>,
    /// HM-95: pieces of its kind this game has (props and ragdolls with a
    /// model of its kind's pieces), for kinds that break.
    pieces: Option<u32>,
    /// HM-96: gunfire (host: shots the addon had it fire at other players'
    /// avatars; client: its gun's sounds the puppet made).
    fired: u32,
    /// HM-113: grenades (host: `thrown,blasts,blast hits,last grenade id`
    /// for this enemy; client: `explosions shown,blasts that hurt its
    /// player,last blast as id:dmg:before>after`).
    nades: String,
    #[allow(dead_code)]
    chase: String,
    #[allow(dead_code)]
    sends: String,
    /// HM-55: host, the scripted animation it sent (the
    /// `hlamp_net::enemies::Script` text, `started` as an age); client, the
    /// animation its puppet plays for the host's script; `-` for none.
    script: String,
    /// Client: how many ms after the host's enemy began its action the
    /// puppet began it.
    slag: Option<u32>,
    /// Where its eyes are (host: its enemy's; client: the puppet's).
    eyes: Option<[f32; 3]>,
    /// Client: the host's script it keeps (`-`, `idle` or `act`) and how
    /// many it was given (for failure messages).
    #[allow(dead_code)]
    swant: String,
}

/// HM-113: one grenade the host's grunt threw ([`Rig::grunt_nade`]).
#[derive(Debug)]
struct NadeRun {
    id: u32,
    /// Seconds from the throw command to the grenade shared.
    thrown_s: f32,
    /// How far it went from its first sample to its rest.
    flew: f32,
    /// The client's copy from the host's path: on average, at worst, and
    /// how many samples; how far apart they rested, and where the host's.
    mean: f32,
    worst: f32,
    samples: usize,
    /// How far behind the host's grenade the client's copy was at worst
    /// (ms): the age of the host's place nearest each client sample.
    lag: u128,
    rest: f32,
    rest_at: [f32; 3],
    /// How far apart it exploded in the two games.
    boom: f32,
    /// Seconds from the throw command to the host's grenade gone.
    fuse_s: f32,
    #[allow(dead_code)]
    lost_ms: u128,
    /// `nades` before and after (host's for the grunt, client's).
    host: (String, String),
    client: (String, String),
    /// HM-322: made to throw (`hlamp_wnpcthrow`), not thrown by its own AI.
    forced: bool,
}

/// HM-94: where the crabs step puts things in `a2_headcrabs_tunnel` (the
/// corridor south of the player's start; probes s59 and s62 found its floor
/// and a line along it a headcrab walks, y 1752: nearer the middle, rails
/// and rubble stop one): the host's player, the headcrab the host's game
/// makes, and the client's player, nearer to it.
const CRAB_HOST: [f32; 3] = [1925.0, 1705.0, -136.0];
const CRAB_AT: [f32; 3] = [2250.0, 1752.0, -127.0];
const CRAB_CLIENT: [f32; 3] = [2425.0, 1735.0, -139.0];
/// HM-94: where the client's player waits for a headcrab that doesn't walk:
/// within its reach (96 units).
const CRAB_CLIENT_NEAR: [f32; 3] = [2320.0, 1752.0, -135.0];
/// HM-94: the headcrab kinds the crabs step makes: the class, whether it
/// walks in one game (the fast headcrab doesn't: given a goal, it sets
/// `b_walking` and stays where it is, probe s63), and the animations its
/// puppet may play (the addon's KINDS; the names are its model's own, read
/// from the model files: a name a model lacks leaves another sequence
/// playing): walk, run, idle, attack, flinch, threat.
const CRABS: &[(&str, bool, &[&str])] = &[
    // HM-323: the classic too, so all four kinds' own leaps are checked.
    (
        "npc_headcrab",
        true,
        &[
            "headcrab_classic_walk",
            "headcrab_classic_run",
            "headcrab_classic_idle",
            "headcrab_classic_jumpattack",
            "headcrab_classic_flinch_03",
            "headcrab_classic_threatdisplay",
        ],
    ),
    (
        "npc_headcrab_armored",
        true,
        &[
            "headcrab_classic_walk",
            "headcrab_classic_run",
            "headcrab_classic_idle",
            "headcrab_classic_jumpattack",
            "headcrab_classic_flinch_03",
            "headcrab_classic_threatdisplay",
        ],
    ),
    (
        "npc_headcrab_black",
        true,
        &[
            "walk_n",
            "headcrabblack_scurry",
            "headcrabblack_idle",
            "headcrabblack_jumpattack",
            "headcrabblack_flinch_small",
            "headcrabblack_threatdisplay",
        ],
    ),
    (
        "npc_headcrab_fast",
        false,
        &[
            "headcrab_walk",
            "headcrab_run",
            "headcrab_idle",
            "headcrab_jumpattack",
            "headcrab_impact_onspot",
            "headcrab_rearup",
        ],
    ),
];
/// HM-331: a headcrab that doesn't walk (the fast one) and whose leap
/// missed stands where it landed for good, about 80 to 100 units past the
/// player, as it does against the host's own player there (probe s188): after
/// this long idle with no hit since its last leap it is removed and made
/// again, up to `CRAB_TRIES` times in all. Only its own leaps count.
/// HM-332: a walking one too: one that missed can land on a ledge beside the
/// client's player (2425,1774,-112) and stand there, as by the host's own
/// player (probe s192).
const CRAB_IDLE: Duration = Duration::from_secs(8);
const CRAB_TRIES: u32 = 5;
/// HM-333: the "ledge" beside the client's spot is a pipe along the
/// corridor's wall (probe s193): its crown at about y 1768, z -101, from x
/// about 2372 to 2452, with a gap behind it to the wall (y 1782) where a
/// headcrab that leapt there sits (origin about 2425,1774,-112). From the
/// client's spot (y 1735) the crown hides it; from y 1745 to 1750 a ray from
/// the eyes reaches its middle. So step 4 shoots it from `CRAB_PIPE_SHOOT_Y`,
/// x clamped to `CRAB_PIPE_X`.
const CRAB_PIPE_X: (f32, f32) = (2380.0, 2440.0);
const CRAB_PIPE_SHOOT_Y: f32 = 1746.0;

/// HM-333: whether a headcrab at `at` is up behind (or on) that pipe: past
/// the floor's edge in y and well above the corridor's floor (z -139).
fn behind_pipe(at: &[f32; 3]) -> bool {
    (2360.0..2465.0).contains(&at[0]) && at[1] > 1758.0 && at[2] > CRAB_CLIENT[2] + 15.0
}
/// HM-94: how near the client's puppet of a headcrab keeps to the host's
/// path (units): on average, and at worst (a headcrab leaps).
const CRAB_MEAN: f32 = 12.0;
const CRAB_WORST: f32 = 48.0;
/// HM-323: seconds each headcrab is watched after its first hit on the
/// client (its leaps counted), and at most in all.
const CRAB_WATCH: u64 = 10;
const CRAB_WATCH_MAX: u64 = 40;
/// HM-323: what a client's player takes from a headcrab's own leap on its
/// stand-in, the single-player values at the default skill
/// (`sk_headcrab_melee_dmg`; the poison headcrab's
/// `sk_headcrab_poison_accumulate_dmg_amt`; docs/projects/P-8.md, "Its hits").
const CRAB_LEAP: i32 = 10;
const CRAB_BITE: i32 = 25;
/// HM-95: where the manhacks step puts things in `a2_drainage` (the low
/// floor, z 114, south-west of the player's start, where the map's first
/// manhack comes; probes s65 and a floor probe): the host's player, the
/// manhack the host's game makes (in the air: one made there hovered and
/// flew to a goal 156 units off, s65), and the client's player, nearer.
const MANHACK_HOST: [f32; 3] = [3500.0, -3800.0, 114.0];
const MANHACK_AT: [f32; 3] = [3800.0, -3480.0, 170.0];
const MANHACK_CLIENT: [f32; 3] = [3700.0, -3600.0, 114.0];
/// HM-95: the only sequence a manhack's puppet plays (the addon's KINDS: of
/// its model's sequences only this one spins the blades on a prop_dynamic,
/// s66 and s68).
const MANHACK_SEQ: &str = "manhack_blade_spin";
/// HM-95: how near the client's puppet of a manhack keeps to the host's
/// path (units): on average, and at worst (it darts and bobs).
const MANHACK_MEAN: f32 = 12.0;
const MANHACK_WORST: f32 = 48.0;
/// HM-323: what a client's player takes from a manhack's own cut on its
/// stand-in (`sk_manhack_melee_dmg` at the default skill; the stand-in reads 1).
const MANHACK_CUT: i32 = 15;
/// HM-96: where the grunts step puts things in `a2_train_yard` (the yard
/// by the soldiers-versus-zombies schedules; probes s72 to s74). For the
/// fight: the host's player near it (where s72's player stood: an enemy far
/// from the host's player, out of its sight, hardly thinks, and a grunt
/// made there never saw a zombie), the client's player at the map's start
/// (farther than the addon's chase range), the grunt and the zombie (where
/// s72's grunt first saw one; it never saw one made at 2200,131). Then the
/// host's player east of the grunt and the client's west of it, nearer,
/// behind the electrical box (s73's pictures), so the grunt must move to
/// see the avatar.
const GRUNT_HOST: [f32; 3] = [1700.0, 131.0, 10.0];
const GRUNT_AWAY: [f32; 3] = [1498.0, -1775.0, 32.0];
const GRUNT_AT: [f32; 3] = [1900.0, 131.0, 10.0];
const GRUNT_ZOMBIE: [f32; 3] = [2250.0, 200.0, 10.0];
const GRUNT_HOST2: [f32; 3] = [2250.0, 200.0, 10.0];
const GRUNT_CLIENT: [f32; 3] = [1720.0, 210.0, 4.0];
/// HM-96: the names a grunt's puppet plays (the addon's KINDS).
const GRUNT_SEQS: [&str; 6] = [
    "idle_rifle_lowered",
    "motion_match_walk_01",
    "sprint_alt_tight_n",
    "combatidle",
    "com_grunt_grenade_throw_all",
    "stumble_n",
];
/// HM-96: how near the client's puppet of a grunt keeps to the host's path
/// (units): on average, and at worst.
const GRUNT_MEAN: f32 = 12.0;
const GRUNT_WORST: f32 = 48.0;
/// HM-113: how far the client's copy of a thrown grenade may be from the
/// host's path (on average, at worst, from when the copy starts playing the
/// host's motion; [`path_errors`]), and how far apart it may explode in the
/// two games (the host sends where it exploded as its last rest).
const NADE_MEAN: f32 = 16.0;
const NADE_WORST: f32 = 64.0;
const NADE_BOOM: f32 = 4.0;
/// HM-113: how far from the client's avatar's feet a grenade the host's
/// grunt threw at it may come to rest (its blast reaches 175).
const NADE_NEAR: f32 = 120.0;
/// HM-322: what a client's player takes from an enemy's own attack on its
/// stand-in, the single-player values at the default skill
/// (`sk_zombie_dmg_one_slash`, the grunt's `sk_npc_dmg_smg1`;
/// docs/projects/P-8.md, "Its hits").
const ZOMBIE_SWIPE: i32 = 20;
const GRUNT_BULLETS: [i32; 2] = [7, 12];
/// HM-322: seconds step 3b of `--grunts` waits for the grunt to throw a
/// grenade of its own before making it throw one (`hlamp_wnpcthrow`).
const NADE_OWN_WAIT: u64 = 25;
/// HM-322: grenades step 3b may take for one whose blast reaches the client.
const NADE_TRIES: usize = 3;
/// Where the enemy step puts things in `a2_pistol` (open floor near the
/// player's start, measured in HM-27's and HM-32's runs): the zombie the
/// host's game makes, and where the client's player waits for it.
const ZOMBIE_AT: [f32; 3] = [450.0, 650.0, 336.0];
const CLIENT_WAITS: [f32; 3] = [600.0, 650.0, 336.0];
/// HM-329: where the client's player waits in step 3, 150 units south of
/// the zombie with a clear line to its eyes (from `CLIENT_WAITS` the line
/// is blocked at eye height, s171), so the addon wakes it for the client's
/// stand-in and its own AI comes.
const CLIENT_SEEN: [f32; 3] = [450.0, 500.0, 336.0];
/// A client's copy of an enemy is kept this far above the host's health.
const HP_PAD: i32 = 100_000;
/// HM-55: an enemy's scripted animation on the client: its puppet begins
/// the host's action at most this late (ms), faces within this many
/// degrees of the host's enemy, and its eyes are this near the host's
/// enemy's (units; waiting in a pose, and on average during an action, as
/// two games asked one after the other can be).
const SCRIPT_LAG_MS: u32 = 200;
const SCRIPT_YAW: f32 = 10.0;
const SCRIPT_IDLE_EYES: f32 = 6.0;
/// An idle whose eyes move more than this (units) in a second moves: each
/// game is at its own point of the loop, so its eyes are held only to
/// [`SCRIPT_MOVING_IDLE_EYES`] (the HM-52 puppet's plain idle was 13.7 off a
/// still one, the busy pose facing away about 25).
const SCRIPT_IDLE_SWAY: f32 = 3.0;
const SCRIPT_MOVING_IDLE_EYES: f32 = 16.0;
const SCRIPT_ACT_EYES: f32 = 12.0;
/// HM-44: the nailed board group by the train in `a2_pistol` the late join
/// tries to knock loose (`<group>_wooden_board`, `_nail_01`, `_nail_02`,
/// `_relay_removed_board`).
const LATE_TIED: &str = "5822";
/// HM-79: how far (units, up) the late join repairs a tied nail of
/// [`LATE_TIED`] to, with no word that the host's came loose.
const FAR_REPAIR: f32 = 40.0;
/// HM-63: the nailed board groups by the train the late join hurts: in the
/// client's game by the world, in the host's game, and by the client's
/// player.
const LATE_RANDOM: (&str, &str, &str) = ("5823", "5824", "5825");
/// HM-63: how far apart (units) a fallen board may rest in the two games.
const RANDOM_FALL_APART: f32 = 16.0;
/// HM-55: the late join's scripted enemy in `a2_pistol`: its sequence (it
/// loops until cancelled) and its name.
const LATE_SCRIPTED: (&str, &str) = (
    "4517_ss_zombie_lean_on_pillar",
    "4517_npc_zombie_leaning_on_wall",
);
/// HM-53: the damage of one of the check's shots: the pistol's
/// (`vr_energygun_dmg` reads 8 in the game).
const SHOT_DMG: i32 = 8;
/// HM-102: a route's `shoot` gives up on an enemy after this many shots
/// that hit it, or this many misses in a row.
const ROUTE_SHOTS: u32 = 40;
const ROUTE_MISSES: u32 = 30;

/// HM-336 (`--hits`, P-8 m3): where things are in `a2_train_yard`'s yard
/// strip (floor about -14 at y 300, HM-335's runs s194 to s202). The twin
/// the host's attacks hit and the twin the client's attacks hit stand 600
/// apart (a grenade reaches 175); the soldier whose bullets are the game's
/// own shot stands 400 in front of the host's twin (s197); the client's
/// player shoots and throws from 300 beyond its twin.
const HITS_HOST_TWIN: [f32; 3] = [1900.0, 300.0, -14.0];
const HITS_CLIENT_TWIN: [f32; 3] = [2500.0, 300.0, -14.0];
const HITS_GUNNER: [f32; 3] = [1500.0, 300.0, -14.0];
const HITS_CLIENT_AT: [f32; 3] = [2800.0, 300.0, -14.0];
/// Enemies are made this far above where they are held (the probes made
/// them at 8); a manhack is held this far above the floor (s195).
const HITS_SPAWN_UP: f32 = 22.0;
const HITS_HOVER: f32 = 40.0;
/// Each frag grenade lies this far from its twin, on the soldier's side,
/// 8 above the floor (s195: a zombie 40 off took 55 to 68).
const HITS_NADE_OFF: f32 = 40.0;
/// How far a frag grenade's blast reaches (`sk_fraggrenade_radius`, s195).
const HITS_NADE_REACH: f32 = 175.0;
/// HM-339: how far apart the two twins' blasts may be, once the host's is
/// moved to the client's distance: HM-335's script-armed grenades fit
/// 75 (1 - d / 175) only within 3 (the game measures to the body, not the
/// origin).
const HITS_NADE_WITHIN: f32 = 3.0;
/// HM-339: a frag grenade's blast at its centre (`sk_npc_dmg_fraggrenade`).
const HITS_NADE_DMG: f32 = 75.0;
/// HM-339: seconds each grenade lies before its pin is pulled, and its
/// fuse then (`ArmGrenade 0.5`, s207). On the game's 6.9 s fuse the flying
/// handle rolled the client's grenade to 2460,288 by a rail, from where a
/// grenade's blast seldom reaches the twin (s208: 1 in 8); settled and
/// gone off soon after the pin, every side reached both twins (s209: 16 in
/// 16).
const HITS_NADE_SETTLE: u32 = 2;
const HITS_NADE_FUSE: f32 = 0.5;
/// How long the grenades are given ([`HITS_NADE_SETTLE`], the fuse, and
/// the client's blast made in the host's game).
const HITS_NADE_WAIT: Duration = Duration::from_secs(5);
/// HM-345: a free twin's (a hovering manhack's) grenades: how many of the
/// host's must reach its twin, and the most laid on a side.
const HITS_NADE_FREE_HOST: usize = 3;
const HITS_NADE_FREE_TRIES: usize = 5;
/// HM-345: how far from a free twin the reference soldier is made (on the
/// floor, facing it), and how often it is made again at the next side
/// while none of its bullets took health (HM-344's runs A and 2: made 400
/// short on the -x side, none in 30 s).
const HITS_GUNNER_FREE_OFF: f32 = 300.0;
const HITS_GUNNER_REMAKE: u64 = 10;
/// The drum's launch speeds, from 120 units off: one where HM-335's
/// table has the small kinds' 10 against the client's 5, one where it has
/// their 100 against the client's 500 (the zombie's 500 both).
const HITS_THROWS: [f32; 2] = [620.0, 1250.0];
/// The drum is let go this far above the twin's middle (set at a
/// headcrab's middle it is half in the floor), in both games.
const HITS_THROW_UP: f32 = 16.0;
/// Times a throw that didn't strike is made again (HM-372: 5, not 3: a
/// throw that met the floor or something else first isn't counted).
const HITS_THROW_TRIES: u32 = 5;
/// HM-343: a hovering twin's throws, missed more often (its middle 35 to
/// 55 off).
const HITS_THROW_TRIES_FREE: u32 = 6;
/// HM-338: the host's drum strikes its twin this many times at each speed.
/// The game's physics damage isn't a function of speed alone (HM-336: the
/// same throw of 1250 took 100 or 500 from a zombie), so the client's drum
/// is the same as the host's when it takes one of the amounts the host's
/// same throw took.
const HITS_HOST_STRIKES: usize = 3;
/// HM-338: a host's drum read faster than this times its throw jumped.
const HITS_JUMP: f32 = 1.5;
/// HM-343: a host's drum whose middle came this near a free twin's (a
/// hovering manhack) in flight met it: met, its middle came 18 to 28 from
/// the manhack's and its flight turned; a miss stayed 60 or more off.
const HITS_STRIKE_NEAR: f32 = 32.0;

/// HM-372: whether a drum's first sudden change (`hlamp_whitflyinfo`'s
/// `first`) was the enemy: only then does a throw count.
fn hits_first_ok(first: &str) -> bool {
    first == "enemy"
}
/// The client's shots at each part.
const HITS_SHOTS: usize = 3;
/// How long the soldier fires at the host's twin at most (s197: 20 s gave
/// a zombie 5 head hits, a soldier 2; HM-336's second run, none in 31 s),
/// and for a kind with a head, waiting for two head hits.
const HITS_GUNNER_SECS: u64 = 30;
const HITS_GUNNER_HEAD_SECS: u64 = 60;
/// HM-336: the kinds of chapters 1 to 3 `--hits` measures: class, name,
/// and whether a shot at its head is its own attack (HM-335: only the
/// zombie's and the soldier's heads are scaled; a headcrab and a manhack
/// are shot at their middle). Barnacles stay each game's own until m4.
const HIT_KINDS: &[(&str, &str, bool)] = &[
    ("npc_zombie", "zombie", true),
    ("npc_combine_s", "Combine soldier", true),
    ("npc_headcrab", "headcrab", false),
    ("npc_headcrab_armored", "armored headcrab", false),
    ("npc_headcrab_black", "poison headcrab", false),
    ("npc_headcrab_fast", "fast headcrab", false),
    ("npc_manhack", "manhack", false),
];

/// HM-336: one side-by-side measure of `--hits`: what the host's attack
/// took from its twin and what the client's same attack took from the
/// other, in the host's game.
#[derive(Clone, Debug, PartialEq)]
struct HitLine {
    kind: &'static str,
    attack: String,
    /// `None`: it couldn't be made (`why` says why).
    host: Option<f32>,
    client: Option<f32>,
    /// How each side was made and what each read.
    how: String,
    why: String,
    /// How far apart the two may be and still be the same (a shot's
    /// reference is a mean of the game's own rounded hits).
    within: f32,
    /// HM-338: the other amounts the host's same attack took (a drum's
    /// further strikes); the client's equal to any of them is the same.
    alt: Vec<f32>,
}

impl HitLine {
    /// `equal`, `differ`, or `not measured`.
    fn verdict(&self) -> &'static str {
        match (self.host, self.client) {
            (Some(h), Some(c)) if (h - c).abs() <= self.within => "equal",
            (Some(_), Some(c)) if self.alt.iter().any(|a| (a - c).abs() <= self.within) => "equal",
            (Some(_), Some(_)) => "differ",
            _ => "not measured",
        }
    }

    fn line(&self) -> String {
        let num = |v: Option<f32>| match v {
            Some(x) if (x - x.round()).abs() < 0.05 => format!("{x:.0}"),
            Some(x) => format!("{x:.1}"),
            None => "-".to_string(),
        };
        let why = if self.why.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.why)
        };
        let mut host = num(self.host);
        for a in &self.alt {
            host.push_str(&format!(" or {}", num(Some(*a))));
        }
        format!(
            "{} {}: host {}, client {}: {}{why}; {}",
            self.kind,
            self.attack,
            host,
            num(self.client),
            self.verdict(),
            self.how
        )
    }
}

/// HM-336: the game's own scale for a shot, from what a held twin took
/// from a Combine soldier's bullets (HM-335: no gun fires without VR, and
/// a script's damage is never scaled by part; a soldier's bullet goes
/// through the game's shot, scaled by the part it meets). Hits of 3 or
/// more are its bullets up to twice the most common amount (its gun's,
/// a body hit; smaller ones are bumps, larger ones its grenades); those
/// above the most common met a scaled part, the head. Returns what the
/// pistol's [`SHOT_DMG`] would take on the body and on the head (`None`
/// where no such bullet came), the gun's amount, and the bullets counted
/// on the body and the head.
fn shot_reference(amounts: &[i32]) -> (Option<f32>, Option<f32>, i32, usize, usize) {
    let mut counts: BTreeMap<i32, usize> = BTreeMap::new();
    for &a in amounts.iter().filter(|a| (3..=40).contains(*a)) {
        *counts.entry(a).or_default() += 1;
    }
    // The most common; on a tie the smaller (the body is hit most).
    let Some(base) = counts
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
        .map(|(a, _)| *a)
    else {
        return (None, None, 0, 0, 0);
    };
    let body = counts.get(&base).copied().unwrap_or(0);
    let heads: Vec<i32> = amounts
        .iter()
        .copied()
        .filter(|a| *a > base && *a <= 2 * base)
        .collect();
    let per = SHOT_DMG as f32 / base as f32;
    let head =
        (!heads.is_empty()).then(|| heads.iter().sum::<i32>() as f32 / heads.len() as f32 * per);
    (Some(SHOT_DMG as f32), head, base, body, heads.len())
}

/// HM-53: how a run of shots at one enemy went.
#[derive(Debug)]
struct KillRun {
    /// Shots it took to die, counting any it had before.
    shots: u32,
    /// The host enemy's health after each shot.
    hp: Vec<i32>,
    /// From the killing shot to the client's game showing the death (its
    /// ragdoll, the puppet gone), as this check saw it.
    /// The client's game's own time from the killing shot to the ragdoll,
    /// and the time the bot saw (with its own questions to both games).
    death_ms: u128,
    seen_ms: u128,
}

/// How far apart (units or degrees) two games may have a prop at rest:
/// both set the same numbers; `hlamp_winfo` prints two decimals (HM-31).
const SAME_REST: f32 = 0.1;

/// How a prop ended after a rest (HM-31): how far apart the two games have
/// it, how far the further one is from the rest, and the rest.
struct Rested {
    same: f32,
    off: f32,
    rest: hlamp_net::Transform,
    /// Each game's distance from the rest and how many times it put it back.
    how: String,
}

impl Rested {
    /// How far (across the floor) it rests from where it stood.
    fn flew(&self, from: &[f32; 3]) -> f32 {
        ((self.rest.pos[0] - from[0]).powi(2) + (self.rest.pos[1] - from[1]).powi(2)).sqrt()
    }
}

/// A prop as `hlamp_winfo` describes it (HM-31).
#[derive(Clone, Debug)]
struct PropInfo {
    valid: bool,
    at: Option<hlamp_net::Transform>,
    mode: String,
    frozen: bool,
    hp: Option<i32>,
    fixes: String,
}

/// What one comparison of the two games' shared worlds found
/// ([`Rig::compare_world`]).
#[derive(Clone, Debug, Default)]
struct Compared {
    /// Shared entities compared (the host's list and its spawns).
    ids: usize,
    /// Each entity that differs, with how.
    bad: Vec<String>,
    /// Gone in the client's game by its own logic (class, name, id): local
    /// drift its app logged, what the desync repair (HM-40) is for.
    drift: Vec<(String, String, u32)>,
    same: usize,
    /// Removed in a client by design ([`CLIENT_REMOVES`]).
    skipped: usize,
    /// Doors and props whose places were compared, and the largest gaps.
    placed: usize,
    worst_prop: f32,
    worst_door: f32,
    /// Enemies living and dead in the host's game, and the largest gap
    /// between a living one and its puppet.
    alive: usize,
    dead: usize,
    worst_npc: f32,
    /// HM-50: of `bad`, the props the host's game hasn't settled yet (they
    /// stand away from their last rest there): moved again just before the
    /// look, so the client still follows them or waits for the new rest.
    settling: usize,
    /// HM-76: props compared at the client's playback time (moving in the
    /// host's game, played back in the client's), and the largest gap.
    followed: usize,
    worst_followed: f32,
}

/// What the host's game did by itself before the second game started
/// (HM-35, [`Options::late`]): the ids it changed, and what was said.
#[derive(Clone, Debug, Default)]
struct LatePlay {
    trigger: Option<u32>,
    door: Option<u32>,
    wheel: Option<u32>,
    pushed: Option<u32>,
    broken: Option<u32>,
    killed: Option<u32>,
    zombie: Option<u32>,
    /// HM-55: the enemy left mid-way through a looping scripted action,
    /// and the host's script for it.
    scripted: Option<(u32, hlamp_net::enemies::Script)>,
    said: Vec<String>,
}

/// Classes a client's game removes at load (rule 4; the addon's
/// `CLIENT_REMOVE`): gone there by design, so not compared.
const CLIENT_REMOVES: &[&str] = &[
    "logic_autosave",
    "logic_distance_autosave",
    "npc_maker",
    "npc_template_maker",
    "point_template",
    "env_entity_maker",
];

/// How far apart (units, degrees) a door, or a prop nobody touched, may be
/// in the two games at the end of the late-join step. Props the host's game
/// moved rest at exactly the host's numbers ([`SAME_REST`]).
const LATE_SAME: f32 = 1.0;
/// The upward speed (units a second) the tied check knocks the lid with
/// (HM-74): enough to swing it open on its hinge.
const TIED_KICK: f32 = 400.0;
/// How far a still enemy's puppet may be from the host's enemy, and a
/// walking one's (played back 100 ms behind).
const LATE_NPC_STILL: f32 = 4.0;
const LATE_NPC_MOVING: f32 = 96.0;

/// The larger of the distance (units) and how far the two orientations
/// are turned apart (degrees, from their axes: near pitch 90 a game may give
/// the same turn as another yaw and roll).
/// An entity as the host's world names it: `class name` (`-` for none).
fn entity_label(world: &World, id: u32) -> String {
    let class = world.class_of(id).unwrap_or("-").to_string();
    let name = world
        .list()
        .iter()
        .find(|l| l.id == id)
        .map(|l| l.name.clone())
        .or_else(|| world.state_of(id).spawn.map(|s| s.name))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "-".into());
    format!("{class} {name}")
}

/// A door's state in `hlamp_winfo` (`closed`, `open+locked`, ...) without
/// the lock (HM-40's check compares open or shut).
fn door_word(d: &str) -> &str {
    d.split('+').next().unwrap_or(d)
}

fn apart(a: &hlamp_net::Transform, b: &hlamp_net::Transform) -> f32 {
    let d = ((a.pos[0] - b.pos[0]).powi(2)
        + (a.pos[1] - b.pos[1]).powi(2)
        + (a.pos[2] - b.pos[2]).powi(2))
    .sqrt();
    let axes = |t: &hlamp_net::Transform| {
        let [p, y, r] = t.ang.map(f32::to_radians);
        let (sp, cp, sy, cy, sr, cr) = (p.sin(), p.cos(), y.sin(), y.cos(), r.sin(), r.cos());
        [
            [cp * cy, cp * sy, -sp],
            [cr * sp * cy + sr * sy, cr * sp * sy - sr * cy, cr * cp],
        ]
    };
    let (xa, xb) = (axes(a), axes(b));
    (0..2).fold(d, |m, k| {
        let dot: f32 = (0..3).map(|i| xa[k][i] * xb[k][i]).sum();
        m.max(dot.clamp(-1.0, 1.0).acos().to_degrees())
    })
}

/// `ids` in groups for `hlamp_winfo`: as many as fit in one console
/// command ([`hlamp_check::world::MAX_COMMAND`] characters, HM-54; it was
/// 16 a command before).
fn info_chunks(ids: &[u32]) -> Vec<&[u32]> {
    let mut out = Vec::new();
    let (mut from, mut len) = (0, 0);
    for (k, id) in ids.iter().enumerate() {
        let n = hlamp_check::world::info_command(*id).len() + 1;
        if k > from && len + n > hlamp_check::world::MAX_COMMAND {
            out.push(&ids[from..k]);
            from = k;
            len = 0;
        }
        len += n;
    }
    if from < ids.len() {
        out.push(&ids[from..]);
    }
    out
}

/// HM-212: how many `hlamp_winfo` commands (each one of [`info_chunks`])
/// are out to a game at once. One at a time made a compare of 1,000
/// entities about 40 round trips through the console and a game frame, one
/// after another. Four commands of about 26 ids are about 100 console
/// commands in one frame, a tenth of the 1,024 the game takes before
/// "Command buffer full" (docs/research/hla-modding.md, "Console
/// throughput").
const WINFO_IN_FLIGHT: usize = 4;

/// The commands of one ask in several games ([`Rig::winfo_in`]): which are
/// sent, which ids each game hasn't answered yet, and since when.
struct Asking<'a> {
    chunks: Vec<&'a [u32]>,
    /// The next chunk to send.
    next: usize,
    /// Sent chunks some game still owes an answer in, and when each went.
    open: Vec<(usize, Instant)>,
    /// Per game, the ids asked and not answered yet.
    left: Vec<BTreeSet<u32>>,
}

impl<'a> Asking<'a> {
    fn new(chunks: Vec<&'a [u32]>, games: usize) -> Self {
        Asking {
            chunks,
            next: 0,
            open: Vec::new(),
            left: vec![BTreeSet::new(); games],
        }
    }

    /// Drops the open chunks every game has answered.
    fn settle(&mut self) {
        let (chunks, left) = (&self.chunks, &self.left);
        self.open.retain(|(c, _)| {
            chunks[*c]
                .iter()
                .any(|id| left.iter().any(|l| l.contains(id)))
        });
    }

    /// The chunks to send now, to every game: as many as keep
    /// [`WINFO_IN_FLIGHT`] out.
    fn send_more(&mut self, now: Instant) -> Vec<&'a [u32]> {
        self.settle();
        let mut out = Vec::new();
        while self.open.len() < WINFO_IN_FLIGHT && self.next < self.chunks.len() {
            let chunk = self.chunks[self.next];
            for l in &mut self.left {
                l.extend(chunk.iter().copied());
            }
            self.open.push((self.next, now));
            self.next += 1;
            out.push(chunk);
        }
        out
    }

    /// Game `game` answered for `id`: true when it was still owed.
    fn answer(&mut self, game: usize, id: u32) -> bool {
        self.left[game].remove(&id)
    }

    /// Every chunk sent and answered in every game.
    fn done(&self) -> bool {
        self.next >= self.chunks.len() && self.left.iter().all(|l| l.is_empty())
    }

    /// A chunk out longer than `timeout` that a game still owes ids of:
    /// that game and the ids it owes.
    fn overdue(&mut self, now: Instant, timeout: Duration) -> Option<(usize, BTreeSet<u32>)> {
        self.settle();
        let (c, _) = self
            .open
            .iter()
            .find(|(_, at)| now.duration_since(*at) >= timeout)?;
        let chunk = self.chunks[*c];
        self.left.iter().enumerate().find_map(|(k, l)| {
            let owed: BTreeSet<u32> = chunk.iter().copied().filter(|id| l.contains(id)).collect();
            (!owed.is_empty()).then_some((k, owed))
        })
    }
}

/// HM-94: how far each of the client's samples of an enemy is from the
/// host's path over the half second before it (the puppet plays 100 ms
/// behind, plus the network; between the host's samples its path is a
/// straight line).
fn follow_errors(host: &[(Instant, [f32; 3])], client: &[(Instant, [f32; 3])]) -> Vec<f32> {
    let dist = |a: &[f32; 3], b: &[f32; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    let window = Duration::from_millis(500);
    let mut errs = Vec::new();
    for (tc, at) in client {
        let recent: Vec<&(Instant, [f32; 3])> = host
            .iter()
            .filter(|(th, _)| *th <= *tc && tc.duration_since(*th) <= window)
            .collect();
        if recent.is_empty() {
            continue;
        }
        let mut e = recent
            .iter()
            .map(|(_, p)| dist(p, at))
            .fold(f32::INFINITY, f32::min);
        for w in recent.windows(2) {
            let (a, b) = (w[0].1, w[1].1);
            let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let len2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
            if len2 > 0.0 {
                let k =
                    (((at[0] - a[0]) * ab[0] + (at[1] - a[1]) * ab[1] + (at[2] - a[2]) * ab[2])
                        / len2)
                        .clamp(0.0, 1.0);
                let q = [a[0] + ab[0] * k, a[1] + ab[1] * k, a[2] + ab[2] * k];
                e = e.min(dist(&q, at));
            }
        }
        errs.push(e);
    }
    errs
}

/// HM-113: how far each of the client's samples of a fast object (a thrown
/// grenade) is from the host's path over the 1.5 s before it, and how far
/// behind it was at worst (ms: the age of the nearest point of that path).
/// A projectile covers [`follow_errors`]' half second in a few hundred
/// units, so a client a little late on a bad network would read as off the
/// path; here lateness is reported apart from the path.
fn path_errors(host: &[(Instant, [f32; 3])], client: &[(Instant, [f32; 3])]) -> (Vec<f32>, u128) {
    let dist = |a: &[f32; 3], b: &[f32; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    let window = Duration::from_millis(1500);
    let mut errs = Vec::new();
    let mut lag = 0u128;
    for (tc, at) in client {
        let recent: Vec<&(Instant, [f32; 3])> = host
            .iter()
            .filter(|(th, _)| *th <= *tc && tc.duration_since(*th) <= window)
            .collect();
        if recent.is_empty() {
            continue;
        }
        let mut best = (f32::INFINITY, Duration::ZERO);
        for p in &recent {
            let d = dist(&p.1, at);
            if d < best.0 {
                best = (d, tc.duration_since(p.0));
            }
        }
        for w in recent.windows(2) {
            let (a, b) = (w[0].1, w[1].1);
            let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let len2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
            if len2 > 0.0 {
                let k =
                    (((at[0] - a[0]) * ab[0] + (at[1] - a[1]) * ab[1] + (at[2] - a[2]) * ab[2])
                        / len2)
                        .clamp(0.0, 1.0);
                let q = [a[0] + ab[0] * k, a[1] + ab[1] * k, a[2] + ab[2] * k];
                let d = dist(&q, at);
                if d < best.0 {
                    let age = tc.duration_since(w[0].0).as_secs_f32()
                        - (w[1].0.duration_since(w[0].0).as_secs_f32() * k);
                    best = (d, Duration::from_secs_f32(age.max(0.0)));
                }
            }
        }
        errs.push(best.0);
        lag = lag.max(best.1.as_millis());
    }
    (errs, lag)
}

fn fail(step: &'static str, reason: impl Into<String>) -> Failure {
    Failure {
        step,
        reason: reason.into(),
    }
}

/// One game and its app.
struct Player<'a> {
    label: &'static str,
    app: &'a mut dyn Side,
    lines: Arc<Mutex<Vec<String>>>,
    /// The newest `POSE` line, and when it last changed.
    pose: Option<LocalPose>,
    changed: Instant,
    /// Tagged lines other than `POSE`, for [`Rig::dump`].
    inbox: Vec<String>,
    /// The game's other lines since the last move, quoted when it fails.
    said: Vec<String>,
    /// Map loads the game finished (`has joined the game`) since the check
    /// began (HM-34: a respawn must load nothing).
    joins: usize,
}

impl<'a> Player<'a> {
    fn new(label: &'static str, app: &'a mut dyn Side) -> Player<'a> {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let tap = lines.clone();
        // HLAMP_PAIR_CONSOLE=<folder>: every console line of each game also
        // goes to <folder>/<label>.log (for finding out why a step failed;
        // the log can show the Steam name, so keep it out of the repo).
        let mut file = std::env::var_os("HLAMP_PAIR_CONSOLE").and_then(|d| {
            std::fs::File::create(
                std::path::Path::new(&d).join(format!("{}.log", label.replace(' ', "_"))),
            )
            .ok()
        });
        let t0 = Instant::now();
        app.tap_console(Box::new(move |l: &str| {
            if let Some(f) = file.as_mut() {
                use std::io::Write;
                let _ = writeln!(f, "[{:8.2}] {}", t0.elapsed().as_secs_f32(), l.trim_end());
            }
            tap.lock().unwrap().push(l.to_string())
        }));
        Player {
            label,
            app,
            lines,
            pose: None,
            changed: Instant::now(),
            inbox: Vec::new(),
            said: Vec::new(),
            joins: 0,
        }
    }

    fn running(&self, map: &str) -> bool {
        *self.app.state() == GameState::Running(map.to_string())
    }
}

struct Rig<'a> {
    players: Vec<Player<'a>>,
    host_addr: SocketAddr,
    bots: Vec<Bot<LocalClient>>,
    progress: &'a mut dyn FnMut(&str),
    alive: &'a mut dyn FnMut() -> bool,
    /// HM-53: what the client's last check shot met.
    last_miss: String,
    /// HM-54: where the run's time goes, by step (and [`Rig::part`]).
    timing: Timing,
    /// HM-54: a finer name for the time spent now (the chapter's walking,
    /// settling, comparing...), "" for the step alone.
    part: &'static str,
    /// HM-54: the game time scale both games run at now (1: real time).
    scale: f32,
    /// HM-76: each game's playback time (host ms) when the last
    /// `hlamp_winfo` for an entity was sent to it: the place it answers is
    /// the last one its app wrote before then.
    asked_at: BTreeMap<(usize, u32), f64>,
    /// HM-51: the games' story cue lines (`WCUE`, `WCUEPLAY`, `WSCENE`,
    /// `WREADY`), in the order they came, for [`Rig::cue_check`].
    cue_log: Vec<CueLine>,
    /// HM-51: how far [`Rig::cue_check`] has gone through the host's cues.
    cue_done: usize,
    /// HM-51: the client's `WCUEPLAY` and `WSCENE` lines already matched.
    cue_used: std::collections::BTreeSet<usize>,
    /// HM-101: the client's game's own moves of props it doesn't own
    /// (`WSTIR`), in the order they came: (id, cause, what it did).
    stir_log: Vec<(u32, String, String)>,
    /// HM-263: each game's whole-world recorder lines (`TRK*`), when they
    /// came and the game time scale then; kept apart from the inbox and
    /// cleared as each chapter step starts.
    track_log: [Vec<(Instant, f32, String)>; 2],
    /// HM-119: how many of the client's stuck lines
    /// ([`WorldStats::stuck_log`]) [`Rig::no_stuck`] has already seen.
    stuck_seen: usize,
}

/// One story cue line of a game (HM-51).
#[derive(Clone, Debug)]
struct CueLine {
    /// 0 the host's game, 1 the client's.
    game: usize,
    at: Instant,
    tag: String,
    id: u32,
    input: String,
    /// When it takes effect after `at` (the wiring's delay), ms.
    d: u32,
    ok: bool,
}

/// HM-119: the client's stuck lines ([`WorldStats::stuck_log`]) not yet
/// counted (`seen` of them were), and `seen` moved past them.
fn stuck_since(log: &[String], seen: &mut usize) -> Vec<String> {
    let new = log.iter().skip(*seen).cloned().collect();
    *seen = (*seen).max(log.len());
    new
}

/// HM-218: how many steps the chapter's FAIL line names before "and N more".
const FAIL_STEPS_NAMED: usize = 8;

/// HM-218: the chapter run's FAIL reason when new differences were found:
/// the counts, and per step (label, new, known) how many, the first
/// [`FAIL_STEPS_NAMED`] steps named. The differences themselves are printed
/// as each step ends and kept in `runs`' results file, so this line stays
/// short instead of repeating the chapter summary and the differences.
fn chapter_fail_reason(
    new: usize,
    known: usize,
    tickets: &[String],
    steps: &[(String, usize, usize)],
) -> String {
    let known = if known == 0 {
        String::new()
    } else {
        format!(", {known} known ({})", tickets.join(", "))
    };
    let mut named: Vec<String> = steps
        .iter()
        .take(FAIL_STEPS_NAMED)
        .map(|(label, n, k)| {
            if *k == 0 {
                format!("{label}: {n} new")
            } else {
                format!("{label}: {n} new, {k} known")
            }
        })
        .collect();
    if steps.len() > FAIL_STEPS_NAMED {
        named.push(format!("and {} more", steps.len() - FAIL_STEPS_NAMED));
    }
    format!(
        "new differences: {new} new{known} in {} step(s) ({}); each is printed above as \"differs (new)\" after its step, with the chapter run's summary",
        steps.len(),
        named.join("; ")
    )
}

/// A chapter step that differed: its label, what differed, the client's own
/// prop moves (HM-101), and for each difference the known-differences entry
/// that covers it (HM-215, matched on the route's name for the step; `None`:
/// new).
struct StepDiffer {
    label: String,
    problems: Vec<String>,
    moves: Vec<String>,
    known: Vec<Option<usize>>,
}

impl StepDiffer {
    fn new(
        label: String,
        name: &str,
        problems: Vec<String>,
        moves: Vec<String>,
        known: &[crate::known::Known],
    ) -> Self {
        let k = crate::known::label(known, name, &problems);
        StepDiffer {
            label,
            problems,
            moves,
            known: k,
        }
    }
}

/// HM-85: what the chapter run has seen so far, into [`Options::record`]
/// (steps done, the steps that differed, repairs and story cues).
fn note_chapter(
    opts: &Options,
    done: usize,
    differ: &[StepDiffer],
    stuck: &[String],
    totals: &crate::runs::Repairs,
    repaired: &BTreeMap<String, (String, u32)>,
    cues: &CueCheck,
) {
    let Some(sink) = &opts.record else { return };
    let Ok(mut r) = sink.lock() else { return };
    r.steps_done = done;
    r.differed = differ
        .iter()
        .map(|s| crate::runs::StepDiff {
            step: s.label.clone(),
            differences: s.problems.clone(),
            labels: s
                .known
                .iter()
                .map(|l| crate::known::label_text(&opts.known, *l))
                .collect(),
            client_moves: s.moves.clone(),
        })
        .collect();
    let labels: Vec<Vec<Option<usize>>> = differ.iter().map(|s| s.known.clone()).collect();
    r.known = crate::known::outcome(&opts.known, &labels).tickets;
    r.stuck = stuck.to_vec();
    r.repairs = crate::runs::Repairs {
        by_name: repaired.iter().map(|(k, (_, n))| (k.clone(), *n)).collect(),
        ..totals.clone()
    };
    r.cues = crate::runs::Cues {
        needed: cues.needed,
        played: cues.played,
        worst_late_ms: cues.worst_ms,
        missed: cues.problems.clone(),
    };
}

impl CueCheck {
    fn add(&mut self, o: &CueCheck) {
        self.needed += o.needed;
        self.played += o.played;
        self.before += o.before;
        self.worst_ms = self.worst_ms.max(o.worst_ms);
        self.scenes[0] += o.scenes[0];
        self.scenes[1] += o.scenes[1];
        self.problems.extend(o.problems.iter().cloned());
    }

    fn line(&self) -> String {
        format!(
            "story cues: {} the host's game started with the client's ready, {} played in the client's ({} missing, latest {} ms after the host's), {} from before the client's game was ready (not replayed), scenes started: host {}, client {}",
            self.needed,
            self.played,
            self.needed - self.played,
            self.worst_ms,
            self.before,
            self.scenes[0],
            self.scenes[1]
        )
    }
}

/// What [`Rig::cue_check`] found since it last looked.
#[derive(Clone, Debug, Default)]
struct CueCheck {
    /// The host's cues the client's game had to play (it was ready).
    needed: usize,
    played: usize,
    /// The host's cues from before the client's game was ready.
    before: usize,
    /// How much later the client's cue took effect than the host's, worst.
    worst_ms: i64,
    /// Scenes each game started (`WSCENE`).
    scenes: [usize; 2],
    problems: Vec<String>,
}

/// Where one part of a run spent its (wall) time (HM-54).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phase {
    pub name: String,
    /// All of it.
    pub total: Duration,
    /// In fixed waits ([`Rig::run`]).
    pub fixed: Duration,
    /// Waiting on a condition with a deadline ([`Rig::until`]).
    pub cond: Duration,
    /// Of `total`, spent with the games sped up.
    pub fast: Duration,
}

/// The run's phases in the order they were first met (HM-54).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timing {
    last: Option<Instant>,
    pub phases: Vec<Phase>,
}

impl Timing {
    fn phase(&mut self, step: &str, part: &str) -> &mut Phase {
        let name = if part.is_empty() {
            step.to_string()
        } else {
            format!("{step}: {part}")
        };
        match self.phases.iter().position(|p| p.name == name) {
            Some(i) => &mut self.phases[i],
            None => {
                self.phases.push(Phase {
                    name,
                    ..Default::default()
                });
                self.phases.last_mut().unwrap()
            }
        }
    }

    /// Puts the time since the last call on `step`/`part`.
    fn tick(&mut self, step: &str, part: &str, fast: bool) {
        let now = Instant::now();
        let dt = self.last.map_or(Duration::ZERO, |l| now - l);
        self.last = Some(now);
        let p = self.phase(step, part);
        p.total += dt;
        if fast {
            p.fast += dt;
        }
    }

    /// The table, one phase a line: total, fixed waits, condition waits
    /// and sped-up time, in seconds.
    pub fn table(&self) -> String {
        let mut s = String::from(
            "timing (s): phase | total | fixed waits | waiting on a condition | sped up",
        );
        let mut sum = Duration::ZERO;
        for p in &self.phases {
            sum += p.total;
            s.push_str(&format!(
                "\n  {} | {:.1} | {:.1} | {:.1} | {:.1}",
                p.name,
                p.total.as_secs_f32(),
                p.fixed.as_secs_f32(),
                p.cond.as_secs_f32(),
                p.fast.as_secs_f32()
            ));
        }
        s.push_str(&format!("\n  all of the check | {:.1}", sum.as_secs_f32()));
        s
    }
}

impl Rig<'_> {
    /// HM-119 (`pair --world`): an entity stuck in the client's game since
    /// the last look (the repair gave up on it, or the game could not make
    /// it again) fails `step`, naming each one.
    fn no_stuck(&mut self, step: &'static str) -> Result<(), Failure> {
        let Some(p) = self.players.get(1) else {
            return Ok(());
        };
        let log = p.app.world_stats().stuck_log;
        let new = stuck_since(&log, &mut self.stuck_seen);
        if new.is_empty() {
            return Ok(());
        }
        Err(fail(
            step,
            format!(
                "{} entities stuck in the client's game: {}",
                new.len(),
                new.join(" | ")
            ),
        ))
    }

    fn say(&mut self, text: &str) {
        (self.progress)(text)
    }

    /// One round: every app and bot, and the games' output. Fails on a Lua
    /// error, a model that isn't loaded, a bot that lost the host, or a game
    /// closing.
    fn once(&mut self, step: &'static str) -> Result<(), Failure> {
        self.timing.tick(step, self.part, self.scale > 1.0);
        let now = Instant::now();
        let mut cue_lines = Vec::new();
        let mut stirs = Vec::new();
        let scale = self.scale;
        for (gi, p) in self.players.iter_mut().enumerate() {
            p.app.step(Duration::from_millis(1));
            let lines = std::mem::take(&mut *p.lines.lock().unwrap());
            for line in lines {
                if line.contains(check::JOINED) {
                    p.joins += 1;
                }
                if AVATAR_FAIL_ON
                    .iter()
                    .filter(|f| !f.starts_with("Command"))
                    .any(|f| line.contains(f))
                {
                    return Err(fail(step, format!("the {} said: {}", p.label, line.trim())));
                }
                if line.trim_start().starts_with("Changelevel ") {
                    // HM-51: the game starts a level change; a cue its
                    // logic fires from here on is cut off with the map.
                    cue_lines.push(CueLine {
                        game: gi,
                        at: now,
                        tag: "CHANGE".into(),
                        id: 0,
                        input: "-".into(),
                        d: 0,
                        ok: true,
                    });
                }
                let Some(t) = protocol::parse(&line) else {
                    if p.said.len() < 20 && !line.trim().is_empty() {
                        p.said.push(line.trim().to_string());
                    }
                    continue;
                };
                if t.is("ERROR") {
                    // A Lua error the addon caught: still a failure.
                    return Err(fail(step, format!("the {} said: {}", p.label, line.trim())));
                }
                if t.tag.starts_with("TRK") {
                    // HM-263: the recorder's lines, many a second, go to
                    // the track log only.
                    if gi < 2 {
                        self.track_log[gi].push((now, scale, line));
                    }
                } else if t.is("POSE") {
                    let lp = LocalPose::from_tagged(&t).map_err(|e| fail(step, e))?;
                    let moved = p.pose.map_or(true, |old| {
                        check::part_error(Some(&old.pose.head), Some(&lp.pose.head))
                            .map_or(true, |(d, a)| d > 0.05 || a > 0.2)
                    });
                    if moved {
                        p.changed = now;
                    }
                    p.pose = Some(lp);
                } else {
                    if ["WCUE", "WCUEPLAY", "WSCENE", "WREADY"]
                        .iter()
                        .any(|k| t.is(k))
                    {
                        cue_lines.push(CueLine {
                            game: gi,
                            at: now,
                            tag: t.tag.clone(),
                            id: t.get("id").and_then(|v| v.parse().ok()).unwrap_or(0),
                            input: t.get("in").unwrap_or("-").to_string(),
                            d: t.get("d").and_then(|v| v.parse().ok()).unwrap_or(0),
                            ok: t.get("ok") != Some("0"),
                        });
                    }
                    if gi == 1 && t.is("WSTIR") {
                        stirs.push((
                            t.get("id").and_then(|v| v.parse().ok()).unwrap_or(0),
                            t.get("by").unwrap_or("-").to_string(),
                            t.get("did").unwrap_or("-").to_string(),
                        ));
                    }
                    p.inbox.push(line);
                }
            }
        }
        self.cue_log.extend(cue_lines);
        self.stir_log.extend(stirs);
        let mut said = Vec::new();
        for b in &mut self.bots {
            said.extend(b.step(Duration::ZERO, now));
            if let Some(why) = b.ended() {
                return Err(fail(step, format!("{}: {why}", b.name())));
            }
        }
        for line in said {
            self.say(&line);
        }
        if !(self.alive)() {
            return Err(fail(step, "a game closed"));
        }
        Ok(())
    }

    /// HM-54: every game runs at `scale` times real time (`host_timescale`,
    /// a cheat; `sv_cheats 1` is on in every game the checks start). Only
    /// for parts where game time alone passes: the app's network timing
    /// (interpolation, digests, the bad network) stays on wall time.
    fn speed(&mut self, scale: f32) {
        let cmd = format!("sv_cheats 1;host_timescale {scale}");
        for p in &mut self.players {
            p.app.command(&cmd);
        }
        self.scale = scale;
    }

    /// Waits `game` of game time: shorter when the games are sped up.
    fn wait_game(&mut self, step: &'static str, game: Duration) -> Result<(), Failure> {
        let wall = game.div_f32(self.scale.max(1.0));
        self.run(step, wall)
    }

    fn run(&mut self, step: &'static str, time: Duration) -> Result<(), Failure> {
        let t0 = Instant::now();
        let until = t0 + time;
        let r = loop {
            if let Err(f) = self.once(step) {
                break Err(f);
            }
            if Instant::now() >= until {
                break Ok(());
            }
        };
        let part = self.part;
        self.timing.phase(step, part).fixed += t0.elapsed();
        r
    }

    fn until(
        &mut self,
        step: &'static str,
        timeout: Duration,
        why: &dyn Fn(&Rig) -> String,
        done: &dyn Fn(&Rig) -> bool,
    ) -> Result<(), Failure> {
        let t0 = Instant::now();
        let until = t0 + timeout;
        let r = loop {
            if done(self) {
                break Ok(());
            }
            if Instant::now() >= until {
                break Err(fail(step, why(self)));
            }
            if let Err(f) = self.once(step) {
                break Err(f);
            }
        };
        let part = self.part;
        self.timing.phase(step, part).cond += t0.elapsed();
        r
    }

    /// The slots each game should draw: every other player.
    fn expected(&self, i: usize) -> Vec<u8> {
        let mut want: Vec<u8> = (0..self.players.len())
            .filter(|j| *j != i)
            .filter_map(|j| self.players[j].app.slot())
            .chain(self.bots.iter().filter_map(|b| b.slot()))
            .collect();
        want.sort_unstable();
        want
    }

    fn drawn(&self, i: usize) -> Vec<u8> {
        self.players[i].app.avatars().keys().copied().collect()
    }

    /// Waits until each app draws exactly the other players.
    fn until_drawn(&mut self, step: &'static str, timeout: Duration) -> Result<(), Failure> {
        self.until(
            step,
            timeout,
            &|r| {
                let parts: Vec<String> = (0..r.players.len())
                    .map(|i| {
                        format!(
                            "the {} draws slots {:?}, expected {:?}",
                            r.players[i].label,
                            r.drawn(i),
                            r.expected(i)
                        )
                    })
                    .collect();
                parts.join("; ")
            },
            &|r| {
                r.players.iter().all(|p| p.app.slot().is_some())
                    && r.bots.iter().all(|b| b.is_playing() && b.slot().is_some())
                    && (0..r.players.len()).all(|i| r.drawn(i) == r.expected(i))
            },
        )
    }

    /// Waits until both players' `POSE` lines have stood still for
    /// [`STILL_FOR`].
    fn until_still(&mut self, step: &'static str, timeout: Duration) -> Result<(), Failure> {
        self.until(
            step,
            timeout,
            &|r| {
                let moving: Vec<&str> = r
                    .players
                    .iter()
                    .filter(|p| p.pose.is_none() || p.changed.elapsed() < STILL_FOR)
                    .map(|p| p.label)
                    .collect();
                format!("the players in {moving:?} did not stand still (or printed no POSE)")
            },
            &|r| {
                r.players
                    .iter()
                    .all(|p| p.pose.is_some() && p.changed.elapsed() >= STILL_FOR)
            },
        )
    }

    /// Sends `hlamp_dump` to game `i` and reads its answer. Returns the
    /// avatars, when it was sent and when the answer was read.
    fn dump(
        &mut self,
        i: usize,
        step: &'static str,
        timeout: Duration,
    ) -> Result<(Vec<Avatar>, Instant, Instant), Failure> {
        self.players[i].inbox.clear();
        let sent = Instant::now();
        self.players[i].app.command("hlamp_dump");
        let until = sent + timeout;
        let mut avatars = Vec::new();
        loop {
            self.once(step)?;
            for line in std::mem::take(&mut self.players[i].inbox) {
                let Some(t) = protocol::parse(&line) else {
                    continue;
                };
                if t.is("AVATAR") {
                    avatars.push(Avatar::from_tagged(&t).map_err(|e| fail(step, e))?);
                } else if t.is("DUMP") {
                    let count: usize = t
                        .get("count")
                        .and_then(|c| c.parse().ok())
                        .unwrap_or(usize::MAX);
                    if count != avatars.len() {
                        return Err(fail(
                            step,
                            format!(
                                "the {} says {count} avatars but {} AVATAR lines came",
                                self.players[i].label,
                                avatars.len()
                            ),
                        ));
                    }
                    return Ok((avatars, sent, Instant::now()));
                }
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!("no answer to hlamp_dump from the {}", self.players[i].label),
                ));
            }
        }
    }

    /// Sends `hlamp_winfo <id>` to game `i` and reads its answer:
    /// (valid, known flags).
    fn winfo(
        &mut self,
        i: usize,
        id: u32,
        step: &'static str,
        timeout: Duration,
    ) -> Result<(bool, u16), Failure> {
        self.players[i].inbox.clear();
        self.players[i]
            .app
            .command(&hlamp_check::world::info_command(id));
        let until = Instant::now() + timeout;
        loop {
            self.once(step)?;
            for line in std::mem::take(&mut self.players[i].inbox) {
                let Some(t) = protocol::parse(&line) else {
                    continue;
                };
                if t.is("ERROR") {
                    return Err(fail(
                        step,
                        format!("the {} said: {}", self.players[i].label, line.trim()),
                    ));
                }
                if t.is("WINFO") && t.get("id") == Some(&id.to_string()) {
                    let valid = t.get("valid") == Some("1");
                    let known = t.get("known").and_then(|k| k.parse().ok()).unwrap_or(0);
                    return Ok((valid, known));
                }
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!(
                        "no answer to hlamp_winfo from the {}",
                        self.players[i].label
                    ),
                ));
            }
        }
    }

    /// Sends `hlamp_winfo <id>` to game `i` and returns its whole answer.
    fn winfo_all(
        &mut self,
        i: usize,
        id: u32,
        step: &'static str,
        timeout: Duration,
    ) -> Result<protocol::Tagged, Failure> {
        self.players[i].inbox.clear();
        self.players[i]
            .app
            .command(&hlamp_check::world::info_command(id));
        let until = Instant::now() + timeout;
        loop {
            self.once(step)?;
            for line in std::mem::take(&mut self.players[i].inbox) {
                let Some(t) = protocol::parse(&line) else {
                    continue;
                };
                if t.is("WINFO") && t.get("id") == Some(&id.to_string()) {
                    return Ok(t);
                }
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!(
                        "no answer to hlamp_winfo from the {}",
                        self.players[i].label
                    ),
                ));
            }
        }
    }

    /// Sends `cmd` to game `i` and waits for its `tag` line (with `id=<id>`
    /// when given).
    fn ask(
        &mut self,
        i: usize,
        cmd: &str,
        tag: &str,
        id: Option<u32>,
        step: &'static str,
        timeout: Duration,
    ) -> Result<protocol::Tagged, Failure> {
        self.players[i].inbox.clear();
        self.players[i].app.command(cmd);
        let until = Instant::now() + timeout;
        loop {
            self.once(step)?;
            for line in std::mem::take(&mut self.players[i].inbox) {
                let Some(t) = protocol::parse(&line) else {
                    continue;
                };
                if t.is(tag) && id.map_or(true, |id| t.get("id") == Some(&id.to_string())) {
                    return Ok(t);
                }
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!("no answer to `{cmd}` from the {}", self.players[i].label),
                ));
            }
        }
    }

    /// HM-52: waits until each living enemy's puppet in the client's game
    /// looks exactly like the host's enemy, and its hidden copy has the same
    /// body parts and material group. Returns how many were compared and how
    /// many of them wear clothing.
    fn looks_match(
        &mut self,
        ids: &[u32],
        step: &'static str,
        opts: &Options,
    ) -> Result<(usize, usize), Failure> {
        let core = |l: &str| l.split(',').take(2).collect::<Vec<_>>().join(",");
        let (mut same, mut clothed) = (0, 0);
        for id in ids {
            let until = Instant::now() + opts.reply;
            loop {
                let h = self.npc_info(0, *id, step, opts)?;
                if !h.valid {
                    break; // already dead in the host's game
                }
                let c = self.npc_info(1, *id, step, opts)?;
                let ok = h.look != "-"
                    && same_look(&c.look, &h.look)
                    && core(&c.copylook) == core(&h.look);
                if ok {
                    same += 1;
                    if h.look.split(',').count() > 6 {
                        clothed += 1;
                    }
                    break;
                }
                if Instant::now() >= until {
                    return Err(fail(
                        step,
                        format!(
                            "enemy {id}: the host's looks like {:?}, the client's puppet like {:?} and its copy like {:?}",
                            h.look, c.look, c.copylook
                        ),
                    ));
                }
                self.run(step, Duration::from_millis(200))?;
            }
        }
        Ok((same, clothed))
    }

    /// What game `i` has for enemy `id` (HM-32).
    fn npc_info(
        &mut self,
        i: usize,
        id: u32,
        step: &'static str,
        opts: &Options,
    ) -> Result<NpcInfo, Failure> {
        let t = self.ask(
            i,
            &format!("hlamp_wnpcinfo {id}"),
            "WNPCINFO",
            Some(id),
            step,
            opts.reply,
        )?;
        let tr = |k: &str| {
            t.get(k)
                .and_then(|a| protocol::parse_transform(a).ok().flatten())
        };
        Ok(NpcInfo {
            npc: t.get("npc") == Some("1"),
            valid: t.get("valid") == Some("1"),
            hp: t.get("hp").and_then(|h| h.parse().ok()),
            at: tr("at"),
            anim: t.get("anim").and_then(|a| a.parse().ok()),
            pup: t.get("pup") == Some("1"),
            pupat: tr("pupat"),
            seq: t.get("seq").unwrap_or("-").to_string(),
            rag: t.get("rag") == Some("1"),
            look: t.get("look").unwrap_or("-").to_string(),
            copylook: t.get("copylook").unwrap_or("-").to_string(),
            raglook: t.get("raglook").unwrap_or("-").to_string(),
            hits: t.get("hits").and_then(|h| h.parse().ok()).unwrap_or(0),
            shots: {
                let v: Vec<u32> = t
                    .get("shots")
                    .unwrap_or("")
                    .split(',')
                    .filter_map(|x| x.parse().ok())
                    .collect();
                [
                    v.first().copied().unwrap_or(0),
                    v.get(1).copied().unwrap_or(0),
                    v.get(2).copied().unwrap_or(0),
                ]
            },
            lastshot: t.get("lastshot").unwrap_or("-").to_string(),
            thrown: {
                let v = t.get("thrown").unwrap_or("0/-");
                let (n, last) = v.split_once('/').unwrap_or((v, "-"));
                (n.parse().unwrap_or(0), last.to_string())
            },
            tdbg: t.get("tdbg").unwrap_or("-").to_string(),
            hurts: t.get("hurts").unwrap_or("-").to_string(),
            merged: t.get("merged") == Some("1"),
            pdbg: t.get("pdbg").unwrap_or("-").to_string(),
            deathms: t.get("deathms").and_then(|v| v.parse().ok()),
            pieces: t.get("pieces").and_then(|v| v.parse().ok()),
            fired: t.get("fired").and_then(|v| v.parse().ok()).unwrap_or(0),
            nades: t.get("nades").unwrap_or("-").to_string(),
            chase: t.get("chase").unwrap_or("-").to_string(),
            script: t.get("script").unwrap_or("-").to_string(),
            slag: t.get("slag").and_then(|v| v.parse().ok()),
            swant: t.get("swant").unwrap_or("-").to_string(),
            eyes: t.get("eyes").and_then(|v| {
                let p: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                (p.len() == 3).then(|| [p[0], p[1], p[2]])
            }),
            sends: format!(
                "{} goal {} named {} dist {} own {} wakes {} attacks {}",
                t.get("sends").unwrap_or("-"),
                t.get("goal").unwrap_or("-"),
                t.get("named").unwrap_or("-"),
                t.get("cdist").unwrap_or("-"),
                t.get("own").unwrap_or("-"),
                t.get("wakes").unwrap_or("-"),
                t.get("attacks").unwrap_or("-")
            ),
        })
    }

    /// Game `i`'s player's health and the hits on it from the host's
    /// enemies its game applied.
    fn player_health(
        &mut self,
        i: usize,
        step: &'static str,
        opts: &Options,
    ) -> Result<(Option<i32>, u32), Failure> {
        let t = self.ask(i, "hlamp_whealth", "WHEALTH", None, step, opts.reply)?;
        Ok((
            t.get("hp").and_then(|h| h.parse().ok()),
            t.get("hurts").and_then(|h| h.parse().ok()).unwrap_or(0),
        ))
    }

    /// HM-322: what each hit on player `i`'s game took since its hurt count
    /// was `since` (the game keeps the last 16): the count now and the
    /// amounts, oldest first, a blast's as `b<amount>`.
    fn hurt_dmgs(
        &mut self,
        i: usize,
        since: u32,
        step: &'static str,
        opts: &Options,
    ) -> Result<(u32, Vec<String>), Failure> {
        let t = self.ask(i, "hlamp_whealth", "WHEALTH", None, step, opts.reply)?;
        let hurts: u32 = t.get("hurts").and_then(|h| h.parse().ok()).unwrap_or(0);
        let all: Vec<String> = t
            .get("dmgs")
            .unwrap_or("-")
            .split(',')
            .filter(|x| !x.is_empty() && *x != "-")
            .map(|x| x.to_string())
            .collect();
        let n = (hurts.saturating_sub(since) as usize).min(all.len());
        Ok((hurts, all[all.len() - n..].to_vec()))
    }

    /// Puts the client's player at `at` (its feet) and waits until its eyes
    /// are near there and the host has heard the new place.
    fn put_client(
        &mut self,
        step: &'static str,
        at: [f32; 3],
        opts: &Options,
    ) -> Result<(), Failure> {
        self.players[1].app.command(&format!(
            "{} {:.2} {:.2} {:.2}",
            opts.setpos, at[0], at[1], at[2]
        ));
        let want = [at[0], at[1], at[2] + EYE_HEIGHT];
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "`{}` never moved the client player to {:.0} {:.0} {:.0} (its head is at {:?})",
                    opts.setpos,
                    at[0],
                    at[1],
                    at[2],
                    r.players[1].pose.map(|p| p.pose.head.pos)
                )
            },
            &|r| {
                r.players[1].pose.is_some_and(|p| {
                    let h = p.pose.head.pos;
                    ((h[0] - want[0]).powi(2) + (h[1] - want[1]).powi(2)).sqrt() < 64.0
                })
            },
        )?;
        // The fall to the floor, in game time.
        self.wait_game(step, Duration::from_millis(500))
    }

    /// Puts the client player next to a prop: 40 units to one side, trying
    /// each side in turn (one may be in a wall).
    fn put_client_near(
        &mut self,
        step: &'static str,
        p: &[f32; 3],
        opts: &Options,
    ) -> Result<(), Failure> {
        let mut last = None;
        for (dx, dy) in [(40.0, 0.0), (-40.0, 0.0), (0.0, 40.0), (0.0, -40.0)] {
            match self.put_client(step, [p[0] + dx, p[1] + dy, p[2] + LIFT], opts) {
                Ok(()) => return Ok(()),
                Err(f) => last = Some(f),
            }
        }
        Err(last.expect("tried four sides"))
    }

    /// Steps the client player away from a prop it handled, to stand next
    /// to another prop 120 to 500 units from it (in the same room, likely:
    /// some spots setpos can't take, or the player falls). A body is solid
    /// only in its own game, so a prop resting against it would rest
    /// differently in the other. Returns where its head is.
    fn step_away(
        &mut self,
        step: &'static str,
        from: &[f32; 3],
        places: &[[f32; 3]],
        opts: &Options,
    ) -> Result<[f32; 3], Failure> {
        let flat = |a: &[f32; 3]| ((a[0] - from[0]).powi(2) + (a[1] - from[1]).powi(2)).sqrt();
        let mut near: Vec<[f32; 3]> = places
            .iter()
            .copied()
            .filter(|p| (120.0..500.0).contains(&flat(p)) && (p[2] - from[2]).abs() < 64.0)
            .collect();
        near.sort_by(|a, b| flat(a).total_cmp(&flat(b)));
        for at in near.into_iter().take(4) {
            if self.put_client_near(step, &at, opts).is_ok() {
                let head = self.players[1].pose.map(|p| p.pose.head.pos);
                // Fell (out of the world, or off a ledge)? Try another.
                if head.is_some_and(|h| (h[2] - EYE_HEIGHT - at[2]).abs() < 64.0) {
                    return Ok(head.expect("checked"));
                }
            }
        }
        Err(fail(step, format!("nowhere to step away to from {from:?}")))
    }

    /// A prop's place and mode in game `i` (`hlamp_winfo`).
    fn prop_info(
        &mut self,
        i: usize,
        id: u32,
        step: &'static str,
        opts: &Options,
    ) -> Result<PropInfo, Failure> {
        let t = self.winfo_all(i, id, step, opts.reply)?;
        let at = t
            .get("at")
            .and_then(|a| protocol::parse_transform(a).ok().flatten());
        Ok(PropInfo {
            valid: t.get("valid") == Some("1"),
            at,
            mode: t.get("mode").unwrap_or("-").to_string(),
            frozen: t.get("frozen") == Some("1"),
            hp: t.get("hp").and_then(|h| h.parse().ok()),
            fixes: t.get("fixes").unwrap_or("-").to_string(),
        })
    }

    /// Waits until the host's world has a new rest for each prop (its epoch
    /// went past the one given and nobody owns it), then for both games to
    /// settle, and says how each ended (in the order given).
    fn rested(
        &mut self,
        props: &[(u32, u16)],
        step: &'static str,
        opts: &Options,
    ) -> Result<Vec<Rested>, Failure> {
        let done = |r: &Rig, id: u32, epoch: u16| {
            let s = r.players[0].app.world().state_of(id);
            s.owner == hlamp_net::world::NO_OWNER
                && s.rest.is_some()
                && s.epoch.wrapping_sub(epoch) as i16 > 0
        };
        let waited = self.until(
            step,
            Duration::from_secs(30),
            &|r| {
                let open: Vec<String> = props
                    .iter()
                    .filter(|(id, e)| !done(r, *id, *e))
                    .map(|(id, _)| format!("{id} {:?}", r.players[0].app.world().state_of(*id)))
                    .collect();
                format!(
                    "props never came to rest in the host's world: {}",
                    open.join(", ")
                )
            },
            &|r| props.iter().all(|(id, e)| done(r, *id, *e)),
        );
        if let Err(mut f) = waited {
            // Say how each game has them, for the report.
            let open: Vec<u32> = props
                .iter()
                .filter(|(id, e)| !done(self, *id, *e))
                .map(|(id, _)| *id)
                .collect();
            for id in open.into_iter().take(3) {
                for i in 0..2 {
                    if let Ok(t) = self.winfo_all(i, id, step, opts.reply) {
                        let all: Vec<String> =
                            t.fields.iter().map(|(k, v)| format!("{k}={v}")).collect();
                        f.reason.push_str(&format!(
                            "; the {}: {}",
                            self.players[i].label,
                            all.join(" ")
                        ));
                    }
                }
            }
            return Err(f);
        }
        // The rest reaches the client; both set it, and a game whose copy
        // settles off it puts it back (a few tries, each after it is still):
        // up to 8 seconds for every prop to end the same in both games.
        self.run(step, Duration::from_millis(1500))?;
        let until = Instant::now() + Duration::from_secs(8);
        let mut out = Vec::new();
        loop {
            out.clear();
            for (id, _) in props {
                let rest = self.players[0]
                    .app
                    .world()
                    .state_of(*id)
                    .rest
                    .expect("checked above")
                    .to_transform();
                let h = self.prop_info(0, *id, step, opts)?;
                let c = self.prop_info(1, *id, step, opts)?;
                let off = |p: &PropInfo| p.at.map_or(f32::INFINITY, |a| apart(&a, &rest));
                out.push(Rested {
                    same: match (h.at, c.at) {
                        (Some(a), Some(b)) => apart(&a, &b),
                        _ => f32::INFINITY,
                    },
                    off: off(&h).max(off(&c)),
                    rest,
                    how: format!(
                        "host {:.2} off (fixed {}), client {:.2} off (fixed {})",
                        off(&h),
                        h.fixes,
                        off(&c),
                        c.fixes
                    ),
                });
            }
            if out.iter().all(|r| r.same <= SAME_REST) || Instant::now() >= until {
                break;
            }
            self.run(step, Duration::from_millis(500))?;
        }
        Ok(out)
    }

    /// The enemies step (HM-32): see [`Options::enemies`].
    fn check_enemies(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "enemies";
        const NEAR_STILL: f32 = 4.0;
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        let mut said = Vec::new();
        let dist = |a: &[f32; 3], b: &[f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };

        // 1. Every enemy the host's game has is drawn in the client's by a
        // puppet where the host's enemy stands.
        let enemies: Vec<u32> = self.players[0]
            .app
            .world()
            .list()
            .iter()
            .filter(|l| hlamp_net::enemies::is_enemy(&l.class))
            .map(|l| l.id)
            .collect();
        // HM-330: scene kinds (npc_furniture, generic_actor) keep their
        // copy unmerged by design (HM-120); a2_pistol's pipe headcrab is one.
        let scenes: Vec<u32> = self.players[0]
            .app
            .world()
            .list()
            .iter()
            .filter(|l| hlamp_net::enemies::is_scene(&l.class))
            .map(|l| l.id)
            .collect();
        let mut drawn = 0;
        let mut unmerged = 0;
        let mut worst = 0.0f32;
        for id in &enemies {
            let h = self.npc_info(0, *id, step, opts)?;
            if !h.valid {
                continue; // already dead in the host's game
            }
            let c = self.npc_info(1, *id, step, opts)?;
            let (Some(ha), Some(cp)) = (h.at, c.pupat) else {
                return Err(fail(
                    step,
                    format!("enemy {id}: the client's game has no puppet for it ({c:?})"),
                ));
            };
            let d = dist(&ha.pos, &cp.pos);
            if !c.npc || !c.valid || d > NEAR_STILL {
                return Err(fail(
                    step,
                    format!(
                        "enemy {id}: the client's puppet is {d:.1} units from the host's enemy, or its copy is gone ({c:?})"
                    ),
                ));
            }
            if c.hp.is_some_and(|hp| hp < HP_PAD) {
                return Err(fail(
                    step,
                    format!("enemy {id}: the client's copy has only {:?} health", c.hp),
                ));
            }
            // HM-53: the copy is bone merged onto the puppet, which takes
            // the shots. A scene kind's copy is moved with the puppet
            // instead (HM-120, HM-330).
            if scenes.contains(id) {
                if c.merged {
                    return Err(fail(
                        step,
                        format!(
                            "enemy {id}: a scene kind's copy is bone merged onto its puppet, which closed the game in probe s83 ({c:?})"
                        ),
                    ));
                }
                unmerged += 1;
            } else if !c.merged {
                return Err(fail(
                    step,
                    format!(
                        "enemy {id}: the client's copy is not bone merged onto its puppet ({c:?})"
                    ),
                ));
            }
            worst = worst.max(d);
            drawn += 1;
        }
        if drawn == 0 {
            return Err(fail(
                step,
                "the host's game has no living enemy in this map",
            ));
        }
        said.push(format!(
            "all {drawn} enemies of the host's game drawn by puppets in the client's (within {worst:.2} units, copies asleep with their health padded and bone merged onto the puppets, but {unmerged} scene kind(s) moved with theirs)"
        ));

        // 1b. (HM-52) Each puppet looks like the host's enemy: the same body
        // parts, material group, scale, colour and clothing, read back from
        // both games; the hidden copy has the same body parts.
        let (same, clothed) = self.looks_match(&enemies, step, opts)?;
        said.push(format!(
            "all {same} puppets look like the host's enemies (body parts, material group, scale, colour and clothing read back equal; {clothed} wear clothing)"
        ));

        // 1c. (HM-55) Enemies the map holds in a scripted pose play it on
        // the client; the pictures (`--shots`) show them in it; then two
        // scripted actions begun in the host's game. Before the zombies of
        // steps 2 to 4: these enemies stand far from them.
        if opts.map == "a2_pistol" {
            let lines = self.check_scripts(&enemies, opts, false)?;
            for l in &lines {
                self.say(&format!("scripts: {l}"));
            }
            said.extend(lines);
        }
        if let Some((from, to)) = &opts.shots {
            let n = self.enemy_shots(&enemies, from, to, step, opts)?;
            said.push(format!(
                "{n} picture(s) of enemies saved in {}",
                to.display()
            ));
        }
        if opts.map == "a2_pistol" {
            let lines = self.check_scripts(&enemies, opts, true)?;
            for l in &lines {
                self.say(&format!("scripts: {l}"));
            }
            said.extend(lines);
        }

        // 2. A zombie the host's game makes is shared too.
        self.players[0].app.command(&format!(
            "hlamp_wnpcspawn npc_zombie {} {} {} 0 check_zombie",
            ZOMBIE_AT[0], ZOMBIE_AT[1], ZOMBIE_AT[2]
        ));
        let find = |r: &Rig| {
            r.players[0]
                .app
                .world()
                .entries()
                .iter()
                .find(|(_, e)| {
                    e.state
                        .spawn
                        .as_ref()
                        .is_some_and(|s| s.name == "check_zombie")
                })
                .map(|(id, _)| *id)
        };
        self.until(
            step,
            opts.reply,
            &|_| "the zombie the host's game made never got an id".to_string(),
            &|r| find(r).is_some(),
        )?;
        let z = find(self).expect("found");
        let until = Instant::now() + opts.reply;
        loop {
            let c = self.npc_info(1, z, step, opts)?;
            if c.pup && c.valid {
                break;
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!("the client's game never drew the host's new zombie {z}: {c:?}"),
                ));
            }
            self.run(step, Duration::from_millis(200))?;
        }

        // 2b. (HM-52) It looks like the host's too.
        let (_, clothed) = self.looks_match(&[z], step, opts)?;
        said.push(format!(
            "the zombie the host's game made looks alike in the client's ({})",
            if clothed > 0 {
                "wearing clothing"
            } else {
                "no clothing"
            }
        ));

        // 3. The client's player is the nearest player: the host's zombie
        // goes after it (HM-329: woken by the addon for the client's
        // stand-in, out of the host's player's view, and from then on its
        // own AI, never a scripted walk or attack; the client waits at
        // CLIENT_SEEN, in a clear line from it), the client's puppet
        // follows, and each swipe takes the player's value.
        let start = self.players[1]
            .pose
            .ok_or_else(|| fail(step, "no pose from the client game"))?
            .pose
            .head
            .pos;
        let host_at = self.players[0]
            .pose
            .ok_or_else(|| fail(step, "no pose from the host game"))?
            .pose
            .head
            .pos;
        let from_host = dist(&host_at, &ZOMBIE_AT);
        let from_client = dist(&CLIENT_SEEN, &ZOMBIE_AT);
        if from_host < from_client + 64.0 {
            return Err(fail(
                step,
                format!(
                    "the host's player stands {from_host:.0} units from the zombie (at {host_at:?}), the client's would be {from_client:.0}: the client must be the nearest"
                ),
            ));
        }
        // HM-322: every zombie of a2_pistol hates the boards' bullseye at
        // rank 4 (`relationship_zombies_hate_boards`), above any player's
        // rank, and stands facing it while the boards hold. The map removes
        // it once the boards break or a player crosses them; the host does
        // that here so its zombie's own AI looks for players.
        if opts.map == "a2_pistol" {
            self.players[0].app.command("ent_fire bullseye_boards Kill");
        }
        let (hp0, hurts0) = self.player_health(1, step, opts)?;
        self.put_client(
            step,
            [CLIENT_SEEN[0], CLIENT_SEEN[1], CLIENT_SEEN[2] + LIFT],
            opts,
        )?;
        let t0 = Instant::now();
        let mut host_samples: Vec<(Instant, [f32; 3], u16)> = Vec::new();
        let mut client_samples: Vec<(Instant, [f32; 3], u16, String)> = Vec::new();
        let mut hurt = None;
        let mut next_health = Instant::now();
        let mut hits = 0;
        let mut last_host = None;
        // HM-53: one head shot while it walks, once it has walked a while.
        let mut walking_shot: Option<(f32, String)> = None;
        let mut flinch_ms: u128 = 0;
        let mut walk_tries = 0;
        let mut walk_from: Option<[f32; 3]> = None;
        let mut z_full: Option<i32> = None;
        let mut scripted = 0;
        while t0.elapsed() < Duration::from_secs(40) {
            let h = self.npc_info(0, z, step, opts)?;
            let c = self.npc_info(1, z, step, opts)?;
            let now = Instant::now();
            if walking_shot.is_none() && walk_tries < 10 {
                if let Some(a) = h.at {
                    let from = *walk_from.get_or_insert(a.pos);
                    let moving = matches!(
                        h.anim,
                        Some(hlamp_net::enemies::anim::WALK) | Some(hlamp_net::enemies::anim::RUN)
                    );
                    if moving && dist(&from, &a.pos) >= 48.0 {
                        walk_tries += 1;
                        let hp_before = h.hp;
                        z_full = z_full.or(h.hp);
                        if let Some(r) = self.shoot(z, "head", step, opts)? {
                            // The shooter's feedback is its own game's: the
                            // puppet flinches before the host has answered.
                            let shot_at = Instant::now();
                            let c0 = self.npc_info(1, z, step, opts)?;
                            if !c0.seq.contains("flinch") {
                                return Err(fail(
                                    step,
                                    format!(
                                        "the client's puppet didn't flinch at once when shot ({r}): it plays {:?}",
                                        c0.seq
                                    ),
                                ));
                            }
                            flinch_ms = shot_at.elapsed().as_millis();
                            let (amount, host) = self.shot_applied(z, hp_before, step, opts)?;
                            let c = self.npc_info(1, z, step, opts)?;
                            if !host.lastshot.starts_with("head:")
                                || !c.lastshot.starts_with("head:")
                            {
                                return Err(fail(
                                    step,
                                    format!(
                                        "a head shot at the walking zombie's puppet ({r}) was placed as {:?} in the client's game and applied as {:?} in the host's",
                                        c.lastshot, host.lastshot
                                    ),
                                ));
                            }
                            walking_shot =
                                Some((amount, format!("{:?} -> {:?}", hp_before, host.hp)));
                        }
                    }
                }
            }
            if let (Some(a), Some(code)) = (h.at, h.anim) {
                host_samples.push((now, a.pos, code));
            }
            if let (Some(a), Some(code)) = (c.pupat, c.anim) {
                client_samples.push((now, a.pos, code, c.seq.clone()));
            }
            // "<sends> goal <x,y,z> named <0|1> dist <d> own <f>,<h> wakes <w> attacks <n>"
            if let Some(a) = h
                .sends
                .rsplit(' ')
                .next()
                .and_then(|x| x.parse::<u32>().ok())
            {
                scripted = scripted.max(a);
            }
            hits = h.hits;
            last_host = Some(h);
            if now >= next_health {
                next_health = now + Duration::from_millis(500);
                let (hp, hurts) = self.player_health(1, step, opts)?;
                if hurts > hurts0 {
                    hurt = Some((hp, hurts - hurts0));
                }
            }
            if hurt.is_some() && hits > 0 {
                break;
            }
            self.run(step, Duration::from_millis(100))?;
        }
        let first = host_samples.first().map(|s| s.1);
        let last = host_samples.last().map(|s| s.1);
        let walked = match (first, last) {
            (Some(a), Some(b)) => dist(&a, &b),
            _ => 0.0,
        };
        if walked < 64.0 {
            return Err(fail(
                step,
                format!(
                    "the host's zombie moved only {walked:.0} units in {:.0} s with the client's avatar the nearest player (the host's game: {last_host:?})",
                    t0.elapsed().as_secs_f32()
                ),
            ));
        }
        // Each client sample against the host's places of the last half
        // second (the puppet plays 100 ms behind, plus the network).
        let window = Duration::from_millis(500);
        let mut errs = Vec::new();
        let mut same_anim = 0;
        for (tc, at, code, _) in &client_samples {
            let recent: Vec<&(Instant, [f32; 3], u16)> = host_samples
                .iter()
                .filter(|(th, _, _)| *th <= *tc && tc.duration_since(*th) <= window)
                .collect();
            if recent.is_empty() {
                continue;
            }
            // The nearest point of the host's path (sampled ~every 150 ms,
            // so between samples it is a straight line).
            let mut e = recent
                .iter()
                .map(|(_, p, _)| dist(p, at))
                .fold(f32::INFINITY, f32::min);
            for w in recent.windows(2) {
                let (a, b) = (w[0].1, w[1].1);
                let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let len2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
                if len2 > 0.0 {
                    let k = (((at[0] - a[0]) * ab[0]
                        + (at[1] - a[1]) * ab[1]
                        + (at[2] - a[2]) * ab[2])
                        / len2)
                        .clamp(0.0, 1.0);
                    let q = [a[0] + ab[0] * k, a[1] + ab[1] * k, a[2] + ab[2] * k];
                    e = e.min(dist(&q, at));
                }
            }
            errs.push(e);
            if recent.iter().any(|(_, _, c)| c == code) {
                same_anim += 1;
            }
        }
        if errs.is_empty() {
            return Err(fail(step, "no samples of the zombie from both games"));
        }
        let worst = errs.iter().copied().fold(0.0f32, f32::max);
        let mean = errs.iter().sum::<f32>() / errs.len() as f32;
        let anim_share = same_anim as f32 / errs.len() as f32;
        let codes: std::collections::BTreeSet<u16> = client_samples.iter().map(|s| s.2).collect();
        let seqs: std::collections::BTreeSet<String> =
            client_samples.iter().map(|s| s.3.clone()).collect();
        if worst > 24.0 || mean > 8.0 || anim_share < 0.8 {
            return Err(fail(
                step,
                format!(
                    "the client's puppet followed the host's zombie within {mean:.1} units on average, {worst:.1} at worst, with the host's animation in {:.0}% of {} samples (codes {codes:?}, animations {seqs:?})",
                    anim_share * 100.0,
                    errs.len()
                ),
            ));
        }
        said.push(format!(
            "the host's zombie {z} went {walked:.0} units after the client's avatar and the client's puppet followed within {mean:.1} units on average ({worst:.1} at worst) with the host's animation in {:.0}% of {} samples (codes {codes:?}, animations {seqs:?})",
            anim_share * 100.0,
            errs.len()
        ));
        let Some((hp1, n_hurt)) = hurt else {
            return Err(fail(
                step,
                format!(
                    "the host's zombie never hurt the client's player ({hits} hits reported by the host's game; last: {last_host:?})"
                ),
            ));
        };
        if hits == 0 || !matches!((hp0, hp1), (Some(a), Some(b)) if b < a) {
            return Err(fail(
                step,
                format!(
                    "the client's player's health went {hp0:?} -> {hp1:?} after {n_hurt} hit(s); the host's game reported {hits}"
                ),
            ));
        }
        if scripted > 0 {
            return Err(fail(
                step,
                format!(
                    "the host's addon played {scripted} scripted attack(s) of its zombie on the client's avatar: a zombie's hits on a client are its own AI's (HM-322)"
                ),
            ));
        }
        let (_, dmgs) = self.hurt_dmgs(1, hurts0, step, opts)?;
        if dmgs.is_empty() || dmgs.iter().any(|d| *d != ZOMBIE_SWIPE.to_string()) {
            return Err(fail(
                step,
                format!(
                    "the zombie's hits took {dmgs:?} from the client's player, not {ZOMBIE_SWIPE} a swipe (sk_zombie_dmg_one_slash)"
                ),
            ));
        }
        said.push(format!(
            "its own AI swiped the client's stand-in ({hits} hit(s) in the host's game, no scripted attack) and the client's player lost {dmgs:?} ({} -> {})",
            hp0.unwrap_or(0),
            hp1.unwrap_or(0)
        ));
        // HM-66: the hits are proven. The zombies to come would otherwise
        // kill the client's player, who then comes back next to the host,
        // too far away to shoot them.
        self.players[1].app.command("sv_cheats 1;god");
        let Some((head_amount, head_hp)) = walking_shot else {
            return Err(fail(
                step,
                format!(
                    "the client's player never shot the walking zombie's head ({walk_tries} tries)"
                ),
            ));
        };
        if head_amount <= SHOT_DMG as f32 {
            return Err(fail(
                step,
                format!("a head shot of {SHOT_DMG} on a zombie took only {head_amount:.0} health in the host's game: the head counted no more than the body"),
            ));
        }
        said.push(format!(
            "a head shot of {SHOT_DMG} at the walking zombie's puppet was placed on its head in the client's game (the puppet flinching at the bot's next look, {flinch_ms} ms later) and applied as a head shot of {head_amount:.0} in the host's (health {head_hp})"
        ));

        // 4. (HM-53) Shots by the client's player until it dies: the head
        // shot above and more at the head. The number it takes matches what
        // the game's own values give in one game (its health, the weapon's
        // damage, the head's scale); each is applied once; the client's
        // copy never dies by itself; one death in the host's game, a
        // ragdoll in both. Then a second zombie at the body and a headcrab.
        self.run(step, Duration::from_millis(500))?;
        let hits0 = self.players[1].app.world_stats().hits;
        let shots0 = self.players[1].app.world_stats().shots;
        let host_look = self.npc_info(0, z, step, opts)?.look;
        let full = z_full.unwrap_or(0);
        let head = self.kill_by_shots(z, "head", 1, head_amount, step, opts)?;
        let c = self.npc_info(1, z, step, opts)?;
        if !same_look(&c.raglook, &host_look) {
            return Err(fail(
                step,
                format!(
                    "the client's ragdoll of zombie {z} looks like {:?}, the host's zombie like {host_look:?}",
                    c.raglook
                ),
            ));
        }
        let want_head = (full as f32 / head_amount).ceil() as u32;
        if head.shots != want_head {
            return Err(fail(
                step,
                format!(
                    "the zombie took {} head shots to die ({:?}); one game's values ({full} health, {SHOT_DMG} a shot, {head_amount:.0} at the head) give {want_head}",
                    head.shots, head.hp
                ),
            ));
        }
        said.push(format!(
            "it died to {} head shots, as one game's values give ({full} health, {head_amount:.0} a head shot; health {:?}); the client's copy stayed alive, both games show the ragdoll, looking alike; the client's game showed the death {} ms after the killing shot (the bot saw it after {} ms)",
            head.shots, head.hp, head.death_ms, head.seen_ms
        ));
        // A second zombie, shot at the body.
        let z2 = self.spawn_enemy("npc_zombie", "check_zombie2", step, opts)?;
        let body = self.kill_by_shots(z2, "chest", 2, SHOT_DMG as f32, step, opts)?;
        let want_body = (full as f32 / SHOT_DMG as f32).ceil() as u32;
        if body.shots != want_body {
            return Err(fail(
                step,
                format!(
                    "the second zombie took {} body shots to die ({:?}); one game's values give {want_body}",
                    body.shots, body.hp
                ),
            ));
        }
        said.push(format!(
            "a second zombie died to {} body shots ({:?}); death shown {} ms after the killing shot ({} ms seen)",
            body.shots, body.hp, body.death_ms, body.seen_ms
        ));
        // A headcrab: hit anywhere, unscaled.
        let hc = self.spawn_enemy("npc_headcrab", "check_headcrab", step, opts)?;
        let crab_full = self.npc_info(0, hc, step, opts)?.hp.unwrap_or(0);
        let crab = self.kill_by_shots(hc, "center", 0, SHOT_DMG as f32, step, opts)?;
        let want_crab = (crab_full as f32 / SHOT_DMG as f32).ceil() as u32;
        if crab.shots != want_crab {
            return Err(fail(
                step,
                format!(
                    "the headcrab took {} shots to die ({:?}); one game's values ({crab_full} health) give {want_crab}",
                    crab.shots, crab.hp
                ),
            ));
        }
        said.push(format!(
            "a headcrab died to {} shots ({:?}); death shown {} ms after the killing shot ({} ms seen)",
            crab.shots, crab.hp, crab.death_ms, crab.seen_ms
        ));
        let sent = self.players[1].app.world_stats().hits - hits0;
        let placed = self.players[1].app.world_stats().shots - shots0;
        let total = (head.shots - 1 + body.shots + crab.shots) as u64;
        if sent != total || placed != total {
            return Err(fail(
                step,
                format!("{total} shots became {sent} request(s), {placed} of them placed shots"),
            ));
        }
        said.push(format!(
            "every shot was one request ({total} after the walking one)"
        ));
        // Away again: the client's player goes back where it was.
        self.put_client(
            step,
            [start[0], start[1], start[2] - EYE_HEIGHT + LIFT],
            opts,
        )?;
        Ok(format!("enemies: {}", said.join("; ")))
    }

    /// HM-55: the client's puppet of an enemy in a scripted animation in
    /// the host's game plays the same named animation. Every enemy the
    /// host's game holds in a scripted idle (the map's poses, from the
    /// start) is checked; then two sequences are begun in the host's game,
    /// one that ends by itself and one that loops until it is cancelled.
    fn check_scripts(
        &mut self,
        enemies: &[u32],
        opts: &Options,
        actions: bool,
    ) -> Result<Vec<String>, Failure> {
        let step = "scripts";
        let mut said = Vec::new();
        let eye_gap = |h: &NpcInfo, c: &NpcInfo| match (h.eyes, c.eyes) {
            (Some(a), Some(b)) => {
                Some(((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt())
            }
            _ => None,
        };
        let yaw_gap = |h: &NpcInfo, c: &NpcInfo| match (h.at, c.pupat) {
            (Some(a), Some(b)) => {
                let d = (a.ang[1] - b.ang[1]).rem_euclid(360.0);
                Some(d.min(360.0 - d))
            }
            _ => None,
        };
        // What the host's script has the puppet play first.
        let first = |s: &hlamp_net::enemies::Script| {
            s.anims
                .iter()
                .find(|a| !a.is_empty())
                .cloned()
                .unwrap_or_default()
        };
        // a. The map's poses: the same idle, the eyes where the host's are.
        if !actions {
            let (mut posed, mut worst_eye, mut worst_yaw) = (0, 0.0f32, 0.0f32);
            let mut names = Vec::new();
            let mut moving = Vec::new();
            for id in enemies {
                let h = self.npc_info(0, *id, step, opts)?;
                let Some(hs) = hlamp_net::enemies::Script::parse(&h.script) else {
                    continue;
                };
                if !h.valid || hs.act {
                    continue;
                }
                let want = first(&hs);
                let until = Instant::now() + opts.reply;
                let c = loop {
                    let c = self.npc_info(1, *id, step, opts)?;
                    if c.script == want {
                        break c;
                    }
                    if Instant::now() >= until {
                        return Err(fail(
                        step,
                        format!(
                            "enemy {id} waits in {want} in the host's game; the client's puppet plays {:?} ({c:?})",
                            c.script
                        ),
                    ));
                    }
                    self.run(step, Duration::from_millis(200))?;
                };
                // The pose shows once the puppet has played it a moment. Some
                // idles move (a zombie pounding its head): where in its loop
                // each game is isn't known, so the eyes are compared over a
                // second.
                self.run(step, Duration::from_millis(300))?;
                let (mut sum, mut looks) = (0.0f32, 0);
                let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                let mut seqs = BTreeSet::new();
                for _ in 0..5 {
                    let h2 = self.npc_info(0, *id, step, opts)?;
                    let c2 = self.npc_info(1, *id, step, opts)?;
                    sum += eye_gap(&h2, &c2).unwrap_or(f32::MAX / 8.0);
                    looks += 1;
                    if let Some(e) = h2.eyes {
                        for k in 0..3 {
                            lo[k] = lo[k].min(e[k]);
                            hi[k] = hi[k].max(e[k]);
                        }
                    }
                    seqs.insert(c2.seq.clone());
                    self.run(step, Duration::from_millis(200))?;
                }
                let eye = sum / looks as f32;
                // An idle that moves (a zombie pounding its head) is at
                // a point of its loop each game picked by itself: only
                // a still one's eyes can be held to the tight limit.
                let sway = (0..3).map(|k| hi[k] - lo[k]).fold(0.0f32, f32::max);
                let limit = if sway > SCRIPT_IDLE_SWAY {
                    SCRIPT_MOVING_IDLE_EYES
                } else {
                    SCRIPT_IDLE_EYES
                };
                let yaw = yaw_gap(&h, &c).unwrap_or(f32::MAX);
                if eye > limit || yaw > SCRIPT_YAW || seqs.len() != 1 || !seqs.contains(&want) {
                    return Err(fail(
                    step,
                    format!(
                        "enemy {id} in {want}: the client's puppet plays {seqs:?}, its eyes {eye:.1} units from the host's enemy's on average (limit {limit}: the host's eyes moved {sway:.1}), turned {yaw:.1} degrees from it"
                    ),
                ));
                }
                if sway > SCRIPT_IDLE_SWAY {
                    moving.push(format!("{want} {eye:.1}"));
                } else {
                    worst_eye = worst_eye.max(eye);
                }
                worst_yaw = worst_yaw.max(yaw);
                posed += 1;
                names.push(want);
            }
            if posed == 0 {
                return Err(fail(
                    step,
                    "no enemy of the host's game waits in a scripted pose",
                ));
            }
            names.sort();
            names.dedup();
            said.push(format!(
            "{posed} enemies the map holds in a pose ({}) play the same idle on the client (eyes {worst_eye:.1} units from the host's on average at worst; in idles that move, where each game is in the loop differs: {}; turned within {worst_yaw:.1} degrees)",
            names.join(", "),
            if moving.is_empty() { "none".to_string() } else { moving.join(", ") }
        ));
            return Ok(said);
        }
        // b. Actions begun in the host's game.
        for (ss, target, ends) in [
            (
                "ss_surprise_zombie",
                "zombie_act_busy_door_pushthrough",
                true,
            ),
            (
                "4517_ss_zombie_lean_on_pillar",
                "4517_npc_zombie_leaning_on_wall",
                false,
            ),
        ] {
            let Some(id) = self.players[0]
                .app
                .world()
                .list()
                .iter()
                .find(|l| l.name == target)
                .map(|l| l.id)
            else {
                return Err(fail(step, format!("the host's world lists no {target}")));
            };
            self.players[0]
                .app
                .command(&format!("ent_fire {ss} BeginSequence"));
            let until = Instant::now() + opts.reply;
            let hs = loop {
                let h = self.npc_info(0, id, step, opts)?;
                if let Some(s) = hlamp_net::enemies::Script::parse(&h.script).filter(|s| s.act) {
                    break s;
                }
                if Instant::now() >= until {
                    return Err(fail(
                        step,
                        format!("{ss} began, but the host's game reports no action for enemy {id} ({h:?})"),
                    ));
                }
                self.run(step, Duration::from_millis(100))?;
            };
            let until = Instant::now() + opts.reply;
            let mut seen = BTreeSet::new();
            let lag = loop {
                let c = self.npc_info(1, id, step, opts)?;
                seen.insert(format!("{}:{:?}:{}", c.script, c.slag, c.swant));
                if c.script != "-" && hs.anims.contains(&c.script) {
                    if let Some(l) = c.slag {
                        break l;
                    }
                }
                if Instant::now() >= until {
                    return Err(fail(
                        step,
                        format!(
                            "{ss}: the host's enemy {id} plays {:?}; the client's puppet plays {:?} (scripts written {}, seen {seen:?}, {c:?})",
                            hs.anims,
                            c.script,
                            self.players[1].app.world_stats().scripts
                        ),
                    ));
                }
                self.run(step, Duration::from_millis(50))?;
            };
            if lag > SCRIPT_LAG_MS {
                return Err(fail(
                    step,
                    format!("{ss}: the client's puppet began the action {lag} ms after the host's enemy"),
                ));
            }
            // Side by side while it plays: the eyes and the facing.
            let (mut sum, mut n, mut worst, mut yaw_worst) = (0.0f32, 0, 0.0f32, 0.0f32);
            let mut played = BTreeSet::new();
            let watch_until = Instant::now() + Duration::from_millis(3000);
            while Instant::now() < watch_until {
                let h = self.npc_info(0, id, step, opts)?;
                let c = self.npc_info(1, id, step, opts)?;
                if h.script == "-" {
                    break; // it ended
                }
                if let Some(e) = eye_gap(&h, &c) {
                    sum += e;
                    n += 1;
                    worst = worst.max(e);
                }
                if let Some(y) = yaw_gap(&h, &c) {
                    yaw_worst = yaw_worst.max(y);
                }
                played.insert(c.script.clone());
                self.run(step, Duration::from_millis(200))?;
            }
            if yaw_worst > SCRIPT_YAW {
                return Err(fail(
                    step,
                    format!("{ss}: the client's puppet turned up to {yaw_worst:.1} degrees from the host's enemy"),
                ));
            }
            let mean = if n > 0 { sum / n as f32 } else { f32::MAX };
            if mean > SCRIPT_ACT_EYES {
                return Err(fail(
                    step,
                    format!(
                        "{ss}: the client's puppet's eyes were {mean:.1} units from the host's enemy's on average ({worst:.1} at worst, {n} looks)"
                    ),
                ));
            }
            if !ends {
                self.players[0]
                    .app
                    .command(&format!("ent_fire {ss} CancelSequence"));
            }
            // It ends in the host's game, then in the client's.
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                let h = self.npc_info(0, id, step, opts)?;
                if h.script == "-" {
                    break;
                }
                if Instant::now() >= until {
                    return Err(fail(
                        step,
                        format!("{ss}: the host's enemy {id} never ended its action ({h:?})"),
                    ));
                }
                self.run(step, Duration::from_millis(100))?;
            }
            let ended = Instant::now();
            let until = ended + Duration::from_secs(2);
            loop {
                let c = self.npc_info(1, id, step, opts)?;
                if c.script == "-" {
                    break;
                }
                if Instant::now() >= until {
                    return Err(fail(
                        step,
                        format!("{ss}: the host's enemy {id} ended its action; the client's puppet still plays {:?}", c.script),
                    ));
                }
                self.run(step, Duration::from_millis(50))?;
            }
            let played: Vec<String> = played.into_iter().filter(|p| p != "-").collect();
            said.push(format!(
                "{ss} begun in the host's game: the client's puppet began {} {lag} ms after the host's enemy, its eyes {mean:.1} units from the host's on average ({worst:.1} at worst, {n} looks), turned within {yaw_worst:.1} degrees, and went back to the host's animation codes {} ms after the host's enemy {}",
                played.join(" then "),
                ended.elapsed().as_millis(),
                if ends { "ended it" } else { "was cancelled" }
            ));
        }
        Ok(said)
    }

    /// The lid's place and whether it is still held by its constraints, in
    /// game `i` (HM-74).
    fn tied_at(
        &mut self,
        i: usize,
        id: u32,
        step: &'static str,
        opts: &Options,
    ) -> Result<(hlamp_net::Transform, bool), Failure> {
        let t = self.winfo_all(i, id, step, opts.reply)?;
        let at = t
            .get("at")
            .and_then(|a| protocol::parse_transform(a).ok().flatten())
            .ok_or_else(|| {
                fail(
                    step,
                    format!("the {}'s prop {id} has no place", self.players[i].label),
                )
            })?;
        Ok((at, t.get("tied") == Some("1")))
    }

    /// HM-74 (`--tied`, on `a2_pistol`): a hinged hazmat crate lid
    /// (`8004_hazmat_crate_lid`, held by its constraint, so never frozen or
    /// claimed, HM-44) swinging. Both players stand far off. Then:
    /// 1. the host's game knocks its lid open (as nobody): the client's lid
    ///    must open the same way, still held by its constraint;
    /// 2. the client's game knocks its lid (as nobody, as an enemy's
    ///    puppet did in HM-50's chapter run): the client's must go back to
    ///    the host's, which doesn't move;
    /// 3. the client's player, moved next to it, swings its lid
    ///    (`hlamp_wpush ... player`): the host's lid must follow it, and the
    ///    client's stay.
    /// Each lid is read every 250 ms; a lid is settled when two looks in a
    /// row are within half a degree.
    fn check_tied(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "tied";
        const SAME: f32 = 2.0; // units or degrees apart that count as the same
        const SWUNG: f32 = 20.0; // degrees a lid must turn to count as swung
        if opts.map != "a2_pistol" {
            return Err(fail(step, "the tied check runs on a2_pistol"));
        }
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        let Some(lid) = self.players[0]
            .app
            .world()
            .list()
            .iter()
            .find(|l| l.name == "8004_hazmat_crate_lid")
            .map(|l| l.id)
        else {
            return Err(fail(
                step,
                "the host's world lists no 8004_hazmat_crate_lid",
            ));
        };
        for i in 0..2 {
            self.players[i]
                .app
                .command(&format!("{} 842 460 355", opts.setpos));
        }
        self.run(step, Duration::from_millis(2000))?;
        let (shut, ht) = self.tied_at(0, lid, step, opts)?;
        let (c0, ct) = self.tied_at(1, lid, step, opts)?;
        if !(ht && ct) || apart(&shut, &c0) > SAME {
            return Err(fail(
                step,
                format!(
                    "before: the lid {lid} isn't the same and tied in both games: host {:?} tied {ht}, client {:?} tied {ct}",
                    shut.ang, c0.ang
                ),
            ));
        }
        // Watches both lids until `done(host, client, host settled, client
        // settled)`, for at most 15 s. Returns the last looks and when it
        // was done.
        type Look = (hlamp_net::Transform, bool);
        let watch = |r: &mut Self,
                     what: &str,
                     done: &dyn Fn(&Look, &Look, bool, bool) -> bool|
         -> Result<(Look, Look, u128, Vec<String>), Failure> {
            let t0 = Instant::now();
            let mut prev: Option<(hlamp_net::Transform, hlamp_net::Transform)> = None;
            let mut seen = Vec::new();
            loop {
                let h = r.tied_at(0, lid, step, opts)?;
                let c = r.tied_at(1, lid, step, opts)?;
                let (hs, cs) = prev.as_ref().map_or((false, false), |(ph, pc)| {
                    (apart(ph, &h.0) <= 0.5, apart(pc, &c.0) <= 0.5)
                });
                let ms = t0.elapsed().as_millis();
                let line = format!(
                    "{ms} ms: host pitch {:.1} tied {}, client pitch {:.1} tied {}",
                    h.0.ang[0], h.1, c.0.ang[0], c.1
                );
                if seen.last().map(|l: &String| &l[l.find(':').unwrap_or(0)..])
                    != Some(&line[line.find(':').unwrap_or(0)..])
                {
                    seen.push(line);
                }
                if done(&h, &c, hs, cs) {
                    return Ok((h, c, ms, seen));
                }
                if ms > 15_000 {
                    return Err(fail(
                        step,
                        format!("{what}: not done in 15 s; {}", seen.join(" | ")),
                    ));
                }
                prev = Some((h.0, c.0));
                r.run(step, Duration::from_millis(250))?;
            }
        };
        // 1. The host's lid knocked open by nobody.
        self.players[0]
            .app
            .command(&format!("hlamp_wpush {lid} 0 0 {TIED_KICK}"));
        let (h1, c1, ms1, seen1) = watch(self, "the host's lid knocked open", &|h, c, hs, cs| {
            hs && cs && apart(&h.0, &shut) > SWUNG && apart(&h.0, &c.0) <= SAME
        })?;
        if !(h1.1 && c1.1) {
            return Err(fail(
                step,
                format!(
                    "the lid came loose opening (host tied {}, client tied {}): {}",
                    h1.1,
                    c1.1,
                    seen1.join(" | ")
                ),
            ));
        }
        let open = h1.0;
        // Shut again by a push the way the shut lid points (it swings open
        // on its hinge at the back, nose up).
        let yaw = shut.ang[1].to_radians();
        let close = format!(
            "{:.0} {:.0} 0",
            TIED_KICK * yaw.cos(),
            TIED_KICK * yaw.sin()
        );
        // 2. The client's lid knocked by nobody: back to the host's.
        self.players[1]
            .app
            .command(&format!("hlamp_wpush {lid} {close}"));
        let moved = std::cell::Cell::new(false);
        let (h2, c2, ms2, seen2) = watch(
            self,
            "the client's lid knocked by nobody",
            &|h, c, hs, cs| {
                if apart(&c.0, &open) > SWUNG / 2.0 {
                    moved.set(true);
                }
                moved.get() && hs && cs && apart(&c.0, &h.0) <= SAME
            },
        )?;
        if apart(&h2.0, &open) > SAME || !c2.1 {
            return Err(fail(
                step,
                format!(
                    "the client's knock moved the host's lid, or the client's came loose (client tied {}): {}",
                    c2.1,
                    seen2.join(" | ")
                ),
            ));
        }
        // 3. The client's player, in the crafting room next to it, swings
        // its lid: the host's follows. (From where both stood, the host
        // refuses it as out of reach, and the client's goes back.)
        self.players[1]
            .app
            .command(&format!("{} 172 1260 436", opts.setpos));
        self.run(step, Duration::from_millis(1000))?;
        self.players[1]
            .app
            .command(&format!("hlamp_wpush {lid} {close} player"));
        let (h3, c3, ms3, seen3) = watch(
            self,
            "the client's player swinging the lid",
            &|h, c, hs, cs| hs && cs && apart(&h.0, &open) > SWUNG && apart(&h.0, &c.0) <= SAME,
        )?;
        if !(h3.1 && c3.1) {
            return Err(fail(
                step,
                format!(
                    "the lid came loose (host tied {}, client tied {}): {}",
                    h3.1,
                    c3.1,
                    seen3.join(" | ")
                ),
            ));
        }
        let ws = self.players[1].app.world_stats();
        Ok(format!(
            "tied: the lid {lid} (8004_hazmat_crate_lid), held by its constraint in both games throughout: knocked open in the host's game (pitch {:.1} to {:.1}), the client's the same in {ms1} ms ({:.2} apart); knocked in the client's game by nobody, put back at the host's in {ms2} ms ({:.2} apart, the host's unmoved); swung by the client's player, the host's followed to pitch {:.1} in {ms3} ms ({:.2} apart); the client asked {} swing(s). Host: {}. Client: {}",
            shut.ang[0],
            open.ang[0],
            apart(&h1.0, &c1.0),
            apart(&h2.0, &c2.0),
            h3.0.ang[0],
            apart(&h3.0, &c3.0),
            ws.swings,
            seen1.join(" | "),
            seen3.join(" | "),
        ))
    }

    /// HM-69 (`--glass`, on `a2_hideout`): the glass-smasher zombie. In
    /// the host's game the map's relay (`logic_relay_start_glass_smash`,
    /// which a player looking at the window fires) begins its scripted
    /// action; a script event in it hits the window (`func_shatterglass`).
    /// The client's puppet must play the same action, and the window must
    /// break in both games: the client's own copy of the sequence is
    /// removed, so the break comes from the host's. Read back every 200 ms
    /// from both games: the host's script and the client's puppet's
    /// animation, and whether each game's window broke (`hlamp_winfo`'s
    /// `shattered`, set by the window's own `OnBroken` in that game).
    fn check_glass(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "glass";
        if opts.map != "a2_hideout" {
            return Err(fail(step, "the glass check runs on a2_hideout"));
        }
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        let find = |r: &Self, name: &str| {
            r.players[0]
                .app
                .world()
                .list()
                .iter()
                .find(|l| l.name == name)
                .map(|l| l.id)
        };
        let (Some(zombie), Some(glass)) = (
            find(self, "npc_zombie_glass_smasher"),
            find(self, "zombie_shatterglass_target"),
        ) else {
            return Err(fail(
                step,
                "the host's world lists no npc_zombie_glass_smasher or zombie_shatterglass_target",
            ));
        };
        let shattered = |t: &protocol::Tagged| t.get("shattered") == Some("1");
        for i in 0..2 {
            let t = self.winfo_all(i, glass, step, opts.reply)?;
            if shattered(&t) {
                return Err(fail(
                    step,
                    format!(
                        "the window {glass} is broken in the {} before the zombie began",
                        self.players[i].label
                    ),
                ));
            }
        }
        // With `--shots DIR`: both players stand where HM-65's pictures were
        // taken (80 units in front of the zombie, outside the window). The
        // host's player faces away until the action has begun (looking at
        // the window fires the map's own trigger), then both games take a
        // picture at the same moment, 1.2 s into the action.
        let mut shot_at = None;
        let mut back = 0.0f32;
        if opts.shots.is_some() {
            let h = self.npc_info(0, zombie, step, opts)?;
            let at =
                h.at.ok_or_else(|| fail(step, "the host's zombie has no place"))?;
            let yaw = at.ang[1].to_radians();
            let eye = [
                at.pos[0] + 80.0 * yaw.cos(),
                at.pos[1] + 80.0 * yaw.sin(),
                at.pos[2],
            ];
            back = at.ang[1] + 180.0;
            for (i, face) in [(0usize, at.ang[1]), (1usize, back)] {
                self.players[i].app.command(&format!(
                    "{} {:.1} {:.1} {:.1};setang 15 {face:.1} 0",
                    opts.setpos, eye[0], eye[1], eye[2]
                ));
            }
            self.run(step, Duration::from_millis(1500))?;
            shot_at = Some(1200u64);
        }
        self.players[0]
            .app
            .command("ent_fire logic_relay_start_glass_smash Trigger");
        let t0 = Instant::now();
        let mut turned = false;
        let mut shot = false;
        let ms = |t0: Instant| t0.elapsed().as_millis() as u64;
        let (mut host_broke, mut client_broke) = (None, None);
        let (mut host_act, mut client_entry) = (None, None);
        let mut host_ended = None;
        let mut timeline: Vec<String> = Vec::new();
        let mut last = String::new();
        let mut entry = String::new();
        let mut played = Vec::new();
        let until = t0 + Duration::from_secs(25);
        loop {
            let h = self.npc_info(0, zombie, step, opts)?;
            let c = self.npc_info(1, zombie, step, opts)?;
            let hg = self.winfo_all(0, glass, step, opts.reply)?;
            let cg = self.winfo_all(1, glass, step, opts.reply)?;
            let now = ms(t0);
            let hs = hlamp_net::enemies::Script::parse(&h.script);
            if let Some(s) = hs.as_ref().filter(|s| s.act) {
                if host_act.is_none() {
                    host_act = Some(now);
                    entry = s.anims.first().cloned().unwrap_or_default();
                }
            } else if host_act.is_some() && host_ended.is_none() {
                host_ended = Some(now);
            }
            if !entry.is_empty() && c.script == entry && client_entry.is_none() {
                client_entry = Some(now);
            }
            if c.script != "-" && played.last() != Some(&c.script) {
                played.push(c.script.clone());
            }
            if shattered(&hg) && host_broke.is_none() {
                host_broke = Some(now);
            }
            if shattered(&cg) && client_broke.is_none() {
                client_broke = Some(now);
            }
            let line = format!(
                "host {} glass {} | client puppet {} (seq {}) glass {} known {}",
                hs.as_ref()
                    .map(|s| format!(
                        "{} {}",
                        if s.act { "act" } else { "idle" },
                        s.anims.join("/")
                    ))
                    .unwrap_or_else(|| "-".into()),
                hg.get("shattered").unwrap_or("?"),
                c.script,
                c.seq,
                cg.get("shattered").unwrap_or("?"),
                cg.get("known").unwrap_or("?"),
            );
            if line != last {
                timeline.push(format!("{now} ms: {line}"));
                last = line;
            }
            if shot_at.is_some() && !turned && host_act.is_some() {
                turned = true;
                self.players[0]
                    .app
                    .command(&format!("setang 15 {back:.1} 0"));
            }
            if let Some(at) = shot_at.filter(|at| !shot && now >= *at) {
                shot = true;
                for (i, who) in [(0usize, "host"), (1usize, "client")] {
                    self.players[i]
                        .app
                        .command(&format!("jpeg_screenshot hlamp_shot_glass_{who}"));
                }
                timeline.push(format!(
                    "{now} ms: pictures taken in both games (asked for at {at} ms)"
                ));
            }
            let done = host_ended.is_some() && client_broke.is_some() && c.script == "-";
            if done || Instant::now() >= until {
                break;
            }
            self.run(step, Duration::from_millis(200))?;
        }
        for l in &timeline {
            self.say(&format!("glass: {l}"));
        }
        if let (true, Some((from, to))) = (shot, opts.shots.clone()) {
            let _ = std::fs::create_dir_all(&to);
            fn found(dir: &std::path::Path, depth: u32, out: &mut Vec<std::path::PathBuf>) {
                for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        if depth > 0 {
                            found(&p, depth - 1, out);
                        }
                    } else if p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("hlamp_shot_glass"))
                    {
                        out.push(p);
                    }
                }
            }
            let mut files = Vec::new();
            let until = Instant::now() + Duration::from_secs(5);
            while files.len() < 2 && Instant::now() < until {
                self.run(step, Duration::from_millis(250))?;
                files.clear();
                found(&from, 4, &mut files);
            }
            for p in &files {
                let who = if p.to_string_lossy().contains("glass_host") {
                    "host"
                } else {
                    "client"
                };
                let dest = to.join(format!("glass-{who}.jpg"));
                if std::fs::copy(p, &dest).is_ok() {
                    let _ = std::fs::remove_file(p);
                }
            }
            self.say(&format!(
                "glass: {} picture(s) saved in {}",
                files.len(),
                to.display()
            ));
        }
        let Some(act) = host_act else {
            return Err(fail(
                step,
                "the relay fired, but the host's zombie reports no scripted action",
            ));
        };
        let Some(c_entry) = client_entry else {
            return Err(fail(
                step,
                format!("the host's zombie began {entry}; the client's puppet never played it (played {played:?})"),
            ));
        };
        let Some(hb) = host_broke else {
            return Err(fail(step, "the window never broke in the host's game"));
        };
        let Some(cb) = client_broke else {
            return Err(fail(
                step,
                format!("the window broke in the host's game ({hb} ms) but never in the client's"),
            ));
        };
        let (valid, known) = self.winfo(1, glass, step, opts.reply)?;
        if !valid || known & hlamp_net::world::flags::BROKEN == 0 {
            return Err(fail(
                step,
                format!("the client's window {glass}: valid {valid}, the host's state there {known} (no BROKEN)"),
            ));
        }
        let gap = cb.saturating_sub(hb);
        if gap > 1500 {
            return Err(fail(
                step,
                format!("the window broke in the client's game {gap} ms after the host's"),
            ));
        }
        Ok(format!(
            "glass: the host's zombie {zombie} began its action at {act} ms; the client's puppet played {} (from {c_entry} ms, each look 200 ms apart); the window {glass} broke in the host's game at {hb} ms and in the client's at {cb} ms ({gap} ms later, by the host's state); the action ended in the host's game at {} ms",
            played.join(" then "),
            host_ended.map_or("-".to_string(), |e| e.to_string())
        ))
    }

    /// HM-70 (`--panes`, on `a2_pistol`): windows the client's player
    /// breaks. A window (`func_shatterglass`) has no health, so the
    /// client's game names its player as the cause only if the window's
    /// own `OnBroken` does. The client's player shoots one window from a
    /// place about 200 units off (`hlamp_wshootat`: the game's bullet
    /// damage from its eyes), then throws a prop at another
    /// (`hlamp_wthrowat`). Each window must break in both games and be
    /// broken in the host's state; the report says what the client's game
    /// named as the cause (`hlamp_winfo`'s `shatterby`).
    fn check_panes(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "panes";
        if opts.map != "a2_pistol" {
            return Err(fail(step, "the panes check runs on a2_pistol"));
        }
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        let me = self.players[1]
            .app
            .slot()
            .ok_or_else(|| fail(step, "the client has no slot"))?;
        let list = self.players[0].app.world().list().to_vec();
        let mut panes: Vec<u32> = list
            .iter()
            .filter(|l| l.class == "func_shatterglass")
            .map(|l| l.id)
            .collect();
        if panes.is_empty() {
            return Err(fail(step, "the host's world lists no func_shatterglass"));
        }
        let total = panes.len();
        let mut said: Vec<String> = Vec::new();
        let parse3 = |v: Option<&str>| -> Option<[f32; 3]> {
            let v: Vec<f32> = v?
                .split(',')
                .filter_map(|x| x.trim().parse().ok())
                .collect();
            (v.len() == 3).then(|| [v[0], v[1], v[2]])
        };
        // A window both games have whole, with a place to stand in sight
        // of it; the client's player stands there.
        let pick = |r: &mut Self, panes: &mut Vec<u32>| -> Result<(u32, [f32; 3]), Failure> {
            let mut skipped: Vec<String> = Vec::new();
            while let Some(id) = (!panes.is_empty()).then(|| panes.remove(0)) {
                let h = r.winfo_all(0, id, step, opts.reply)?;
                let c = r.winfo_all(1, id, step, opts.reply)?;
                if h.get("valid") != Some("1")
                    || c.get("valid") != Some("1")
                    || h.get("shattered") == Some("1")
                    || c.get("shattered") == Some("1")
                {
                    continue;
                }
                let t = r.ask(
                    1,
                    &format!("hlamp_wpanespot {id} 200"),
                    "WPANESPOT",
                    Some(id),
                    step,
                    opts.reply,
                )?;
                let Some(stand) = parse3(t.get("stand")).filter(|_| t.get("ok") == Some("1"))
                else {
                    skipped.push(format!("{id} {}", t.get("why").unwrap_or("?")));
                    continue;
                };
                if r.put_client(step, [stand[0], stand[1], stand[2] + LIFT], opts)
                    .is_err()
                {
                    skipped.push(format!("{id} not put at {stand:?}"));
                    continue;
                }
                return Ok((id, stand));
            }
            Err(fail(
                step,
                format!(
                    "no whole window with a place to stand in sight of it (of {total}; {})",
                    skipped
                        .iter()
                        .take(12)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
            ))
        };
        // Waits up to 3 s for window id to break in both games.
        let watch = |r: &mut Self, id: u32| -> Result<String, Failure> {
            let t0 = Instant::now();
            let (mut hb, mut cb) = (None, None);
            while t0.elapsed() < Duration::from_secs(3) && (hb.is_none() || cb.is_none()) {
                r.run(step, Duration::from_millis(100))?;
                let ms = t0.elapsed().as_millis() as u64;
                if hb.is_none()
                    && r.winfo_all(0, id, step, opts.reply)?.get("shattered") == Some("1")
                {
                    hb = Some(ms);
                }
                if cb.is_none()
                    && r.winfo_all(1, id, step, opts.reply)?.get("shattered") == Some("1")
                {
                    cb = Some(ms);
                }
            }
            r.run(step, Duration::from_millis(500))?;
            let c = r.winfo_all(1, id, step, opts.reply)?;
            let h = r.winfo_all(0, id, step, opts.reply)?;
            let known: u16 = c.get("known").and_then(|k| k.parse().ok()).unwrap_or(0);
            let line = format!(
                "window {id}: broke in the client's game at {} ms (told as {}), in the host's at {} ms (told as {}); the host's state in the client's game {known}",
                cb.map_or("never".into(), |v| v.to_string()),
                c.get("shatterby").unwrap_or("?"),
                hb.map_or("never".into(), |v| v.to_string()),
                h.get("shatterby").unwrap_or("?"),
            );
            if cb.is_none() {
                return Err(fail(
                    step,
                    format!("{line}: the client's player didn't break it"),
                ));
            }
            if hb.is_none() || known & hlamp_net::world::flags::BROKEN == 0 {
                return Err(fail(
                    step,
                    format!("{line}: it stayed broken only in the client's game"),
                ));
            }
            Ok(line)
        };
        // 1. A shot.
        let mut shot = None;
        for _ in 0..4 {
            let (id, _) = pick(self, &mut panes)?;
            self.run(step, Duration::from_millis(300))?;
            let t = self.ask(
                1,
                &format!("hlamp_wshootat {id}"),
                "WSHOTAT",
                Some(id),
                step,
                opts.reply,
            )?;
            if t.get("ok") != Some("1") {
                said.push(format!("shot at {id} met {}", t.get("ent").unwrap_or("?")));
                continue;
            }
            shot = Some(watch(self, id).map_err(|f| fail(step, format!("shot: {}", f.reason)))?);
            break;
        }
        let Some(shot) = shot else {
            return Err(fail(
                step,
                format!("no window in plain sight to shoot: {}", said.join("; ")),
            ));
        };
        said.clear();
        // 2. A thrown prop: the nearest unbreakable prop both games have at
        // the same place to the next window's standing place.
        let (pane, stand) = pick(self, &mut panes)?;
        let flat =
            |a: &[f32; 3], b: &[f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        let mut props: Vec<(u32, [f32; 3])> = Vec::new();
        for l in list.iter().filter(|l| l.class == "prop_physics") {
            let h = self.prop_info(0, l.id, step, opts)?;
            let c = self.prop_info(1, l.id, step, opts)?;
            if let (true, true, Some(a), Some(b)) = (h.valid, c.valid, h.at, c.at) {
                if apart(&a, &b) < 1.0
                    && h.mode == "mine"
                    && c.mode == "host"
                    && !h.hp.is_some_and(|x| x > 0)
                    && flat(&a.pos, &stand) < 1500.0
                    && (a.pos[2] - stand[2]).abs() < 128.0
                {
                    props.push((l.id, a.pos));
                }
            }
        }
        props.sort_by(|a, b| flat(&a.1, &stand).total_cmp(&flat(&b.1, &stand)));
        let mut thrown = None;
        for (prop, at) in props.into_iter().take(4) {
            self.put_client_near(step, &at, opts)?;
            self.players[1].app.command(&format!("hlamp_wgrab {prop}"));
            if self
                .until(step, opts.reply, &|_| String::new(), &|r| {
                    r.players[0].app.world().state_of(prop).owner == me
                })
                .is_err()
            {
                said.push(format!("prop {prop} never given to the client"));
                continue;
            }
            self.put_client(step, [stand[0], stand[1], stand[2] + LIFT], opts)?;
            self.run(step, Duration::from_millis(300))?;
            let t = self.ask(
                1,
                &format!("hlamp_wthrowat {prop} {pane} 1500 120"),
                "WTHROWN",
                Some(prop),
                step,
                opts.reply,
            )?;
            if t.get("ok") != Some("1") {
                said.push(format!("prop {prop} not thrown: {:?}", t.get("why")));
                continue;
            }
            let mass = t.get("mass").unwrap_or("?").to_string();
            match watch(self, pane) {
                Ok(l) => {
                    thrown = Some(format!("prop {prop} (mass {mass}) thrown at {l}"));
                    break;
                }
                Err(f) if f.reason.contains("didn't break it") => {
                    said.push(format!(
                        "prop {prop} (mass {mass}) didn't break window {pane}"
                    ));
                }
                Err(f) => {
                    return Err(fail(
                        step,
                        format!("thrown prop {prop} (mass {mass}): {}", f.reason),
                    ));
                }
            }
        }
        let Some(thrown) = thrown else {
            return Err(fail(
                step,
                format!("no thrown prop broke window {pane}: {}", said.join("; ")),
            ));
        };
        Ok(format!("panes ({total} windows): shot {shot}; {thrown}"))
    }

    /// HM-60 (`--busy`, on `a2_hideout`): the act-busy zombie. The glass
    /// smasher is the actor of the map's `ai_goal_actbusy` whose hint
    /// (`Zombie_Bang_Fence`) stands behind it: once its window is smashed
    /// and its enemy can't reach it, it pounds that fence (the game's
    /// `actbusy.txt` sets its animgraph's `b_act_busy`; the graph plays one
    /// of two loops). Both players stand on the other side of the window
    /// (where the map's look trigger is), with `god` on. The host's game
    /// fires the window's relay; read back every 200 ms: the host's script
    /// and the client's puppet. The client's puppet must play the host's
    /// loop; then the host's game turns the goal off, and the puppet must
    /// play the host's exit and go back to the animation codes after it.
    fn check_busy(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "busy";
        const LOOPS: [&str; 5] = [
            "zombie_act_busy_pounding_head_02",
            "zombie_act_busy_pounding_hitting_01",
            "zombie_act_busy_pounding_shoulderlean_01",
            "zombie_act_busy_ground_inspect_idle",
            "zombie_act_busy_player_above_idle",
        ];
        const EXIT: &str = "zombie_act_busy_pounding_exit";
        if opts.map != "a2_hideout" {
            return Err(fail(step, "the busy check runs on a2_hideout"));
        }
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        let Some(zombie) = self.players[0]
            .app
            .world()
            .list()
            .iter()
            .find(|l| l.name == "npc_zombie_glass_smasher")
            .map(|l| l.id)
        else {
            return Err(fail(
                step,
                "the host's world lists no npc_zombie_glass_smasher",
            ));
        };
        for i in 0..2 {
            self.players[i].app.command(&format!(
                "sv_cheats 1;god;{} 1190 {} 0;setang 0 180 0",
                opts.setpos,
                1096 + 40 * i
            ));
        }
        self.run(step, Duration::from_millis(1500))?;
        self.players[0]
            .app
            .command("ent_fire logic_relay_start_glass_smash Trigger");
        let t0 = Instant::now();
        let ms = |t0: Instant| t0.elapsed().as_millis() as u64;
        let mut timeline: Vec<String> = Vec::new();
        let mut last = String::new();
        let mut played: Vec<String> = Vec::new();
        // The host's loop (its last pick), when it began and was last
        // changed; the client's puppet playing it.
        let mut host_busy: Option<u64> = None;
        let mut host_loop = String::new();
        let mut host_pick_at = 0u64;
        let mut client_loop: Option<u64> = None;
        // Eyes apart (relative to each one's origin) once the pick is final.
        let mut apart: Vec<f32> = Vec::new();
        let mut off_at: Option<u64> = None;
        let (mut host_exit, mut client_exit) = (None, None);
        let (mut host_end, mut client_end) = (None, None);
        let until = t0 + Duration::from_secs(90);
        loop {
            let h = self.npc_info(0, zombie, step, opts)?;
            let c = self.npc_info(1, zombie, step, opts)?;
            let now = ms(t0);
            let hs = hlamp_net::enemies::Script::parse(&h.script);
            let hl = hs.as_ref().and_then(|s| {
                s.anims
                    .iter()
                    .find(|a| LOOPS.contains(&a.as_str()))
                    .cloned()
            });
            if let Some(l) = &hl {
                if host_busy.is_none() {
                    host_busy = Some(now);
                }
                if *l != host_loop {
                    host_loop = l.clone();
                    host_pick_at = now;
                    client_loop = None;
                    apart.clear();
                }
            }
            if !host_loop.is_empty() && c.script == host_loop && client_loop.is_none() {
                client_loop = Some(now);
            }
            if hl.is_some() && client_loop.is_some() && now >= host_pick_at + 1000 {
                if let (Some(he), Some(ce), Some(ha), Some(ca)) = (h.eyes, c.eyes, h.at, c.pupat) {
                    let d: f32 = (0..3)
                        .map(|k| ((he[k] - ha.pos[k]) - (ce[k] - ca.pos[k])).powi(2))
                        .sum::<f32>()
                        .sqrt();
                    apart.push(d);
                }
            }
            if off_at.is_some() {
                if host_exit.is_none() && hs.as_ref().is_some_and(|s| s.anims[0] == EXIT) {
                    host_exit = Some(now);
                }
                if client_exit.is_none() && c.script == EXIT {
                    client_exit = Some(now);
                }
                if host_end.is_none() && hs.is_none() {
                    host_end = Some(now);
                }
                if client_exit.is_some() && client_end.is_none() && c.script == "-" {
                    client_end = Some(now);
                }
            }
            if c.script != "-" && played.last() != Some(&c.script) {
                played.push(c.script.clone());
            }
            let line = format!(
                "host {} | client puppet {} (seq {})",
                hs.as_ref()
                    .map(|s| format!(
                        "{} {}",
                        if s.act { "act" } else { "idle" },
                        s.anims.join("/")
                    ))
                    .unwrap_or_else(|| "-".into()),
                c.script,
                c.seq,
            );
            if line != last {
                timeline.push(format!("{now} ms: {line}"));
                last = line;
            }
            // Busy long enough for the loop to be told apart and looked at:
            // turn the goal off in the host's game.
            if off_at.is_none() && hl.is_some() && client_loop.is_some() && apart.len() >= 15 {
                self.players[0]
                    .app
                    .command("ent_fire @actbusy_zombies Deactivate");
                off_at = Some(now);
                timeline.push(format!(
                    "{now} ms: the host's game turned @actbusy_zombies off"
                ));
            }
            let done = host_end.is_some() && client_end.is_some();
            let late = off_at.is_some_and(|o| now > o + 8000);
            if done || late || Instant::now() >= until {
                break;
            }
            self.run(step, Duration::from_millis(200))?;
        }
        for l in &timeline {
            self.say(&format!("busy: {l}"));
        }
        let Some(busy) = host_busy else {
            return Err(fail(
                step,
                "the host's zombie never reported an act-busy loop (in 90 s after its window's relay)",
            ));
        };
        let Some(c_loop) = client_loop else {
            return Err(fail(
                step,
                format!("the host's zombie played {host_loop}; the client's puppet never did (played {played:?})"),
            ));
        };
        let lag = c_loop.saturating_sub(host_pick_at);
        if lag > 1000 {
            return Err(fail(
                step,
                format!("the client's puppet began {host_loop} {lag} ms after the host's"),
            ));
        }
        let Some(off) = off_at else {
            return Err(fail(
                step,
                "the zombie wasn't busy long enough to be looked at",
            ));
        };
        let Some(hx) = host_exit else {
            return Err(fail(
                step,
                "the goal was turned off, but the host reported no exit",
            ));
        };
        let Some(cx) = client_exit else {
            return Err(fail(
                step,
                format!("the host's zombie played {EXIT}; the client's puppet never did (played {played:?})"),
            ));
        };
        let (Some(he), Some(ce)) = (host_end, client_end) else {
            return Err(fail(
                step,
                "the exit never ended in both games (the puppet stayed on it)",
            ));
        };
        let mean = apart.iter().sum::<f32>() / apart.len().max(1) as f32;
        let worst = apart.iter().cloned().fold(0.0f32, f32::max);
        Ok(format!(
            "busy: the host's zombie {zombie} was busy at {busy} ms ({host_loop} from {host_pick_at} ms); the client's puppet played it {lag} ms later, eyes {mean:.1} units apart on average ({worst:.1} at worst, {} looks); turned off at {off} ms: exit in the host's report at {hx} ms, on the puppet at {cx} ms; back on the codes at {ce} ms (the host's ended at {he} ms); the puppet played {}",
            apart.len(),
            played.join(" then ")
        ))
    }

    /// HM-56 (`--thrown`): the client's player throws a prop at a zombie's
    /// puppet. Its game notices the hit and asks the host for the damage
    /// one game deals at the speed the prop struck (the addon's table,
    /// measured in research runs s42 and s43); the host's zombie loses
    /// exactly that, once per throw (a blow from the host's copy of the
    /// flying prop is undone there, HM-342), and a killing throw shows the
    /// death in both games.
    /// Two throws: a slow one (a little or no damage) and a fast one
    /// (kills). Also says how many props the client's game froze or put
    /// back meanwhile (the puppet is solid there).
    fn check_thrown(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "thrown";
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        let me = self.players[1]
            .app
            .slot()
            .ok_or_else(|| fail(step, "the client has no slot"))?;
        let mut said = Vec::new();
        let start = self.players[1]
            .pose
            .ok_or_else(|| fail(step, "no pose from the client game"))?
            .pose
            .head
            .pos;
        let flat =
            |a: &[f32; 3], b: &[f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        // Props both games have at the same place, nobody holding them, not
        // breakable, nearest the zombie's place first.
        let list = self.players[0].app.world().list().to_vec();
        let mut props: Vec<Candidate> = Vec::new();
        for l in list.iter().filter(|l| l.class == "prop_physics") {
            let h = self.prop_info(0, l.id, step, opts)?;
            let c = self.prop_info(1, l.id, step, opts)?;
            if let (true, true, Some(a), Some(b)) = (h.valid, c.valid, h.at, c.at) {
                if apart(&a, &b) < 1.0
                    && h.mode == "mine"
                    && c.mode == "host"
                    && !h.hp.is_some_and(|x| x > 0)
                    && (a.pos[2] - ZOMBIE_AT[2]).abs() < 128.0
                {
                    props.push((l.id, a.pos, h.hp));
                }
            }
        }
        props.sort_by(|a, b| flat(&a.1, &ZOMBIE_AT).total_cmp(&flat(&b.1, &ZOMBIE_AT)));
        if props.is_empty() {
            return Err(fail(
                step,
                "no unbreakable prop both games have at the same place",
            ));
        }
        let props0 = self.props_count(1, step, opts)?;
        let z = self.spawn_enemy("npc_zombie", "check_thrown", step, opts)?;
        let full = self.npc_info(0, z, step, opts)?.hp.unwrap_or(0);
        let requests0 = self.players[1].app.world_stats().requests;
        let mut prop: Option<u32> = None;
        let mut throws = 0u32;
        let mut applied = 0u32;
        let mut dead = false;
        let mut misses: Vec<String> = Vec::new();
        for (speed, kind) in [(650.0f32, "slow"), (1000.0f32, "fast")] {
            let mut tries = 0;
            loop {
                tries += 1;
                if tries > 4 {
                    return Err(fail(
                        step,
                        format!(
                            "the client's {kind} throws at zombie {z}'s puppet never struck it ({} tries: {})",
                            tries - 1,
                            misses.join("; ")
                        ),
                    ));
                }
                // The client's player holds a prop of at least 5 (lighter
                // ones hurt nobody), near where it stands.
                let id = match prop {
                    Some(id) => id,
                    None => {
                        let (id, at, _) = props.remove(0);
                        self.put_client_near(step, &at, opts)?;
                        id
                    }
                };
                self.players[1].app.command(&format!("hlamp_wgrab {id}"));
                self.until(
                    step,
                    opts.reply,
                    &|r| {
                        format!(
                            "the host never gave prop {id} to the client: {:?}",
                            r.players[0].app.world().state_of(id)
                        )
                    },
                    &|r| r.players[0].app.world().state_of(id).owner == me,
                )?;
                // It throws from where it waits for enemies (open floor).
                self.put_client(
                    step,
                    [CLIENT_WAITS[0], CLIENT_WAITS[1], CLIENT_WAITS[2] + LIFT],
                    opts,
                )?;
                self.run(step, Duration::from_millis(300))?;
                let host0 = self.npc_info(0, z, step, opts)?;
                let client0 = self.npc_info(1, z, step, opts)?;
                let t = self.ask(
                    1,
                    &format!("hlamp_wthrowat {id} {z} {speed:.0} 120"),
                    "WTHROWN",
                    Some(id),
                    step,
                    opts.reply,
                )?;
                if t.get("ok") != Some("1") {
                    // Ours a moment later (the host's grant on its way).
                    misses.push(format!("not thrown: {:?}", t.get("why")));
                    self.run(step, Duration::from_millis(500))?;
                    continue;
                }
                let mass: f32 = t.get("mass").and_then(|m| m.parse().ok()).unwrap_or(0.0);
                if mass < 5.0 {
                    if props.is_empty() {
                        return Err(fail(step, "no prop of 5 or more to throw"));
                    }
                    prop = None;
                    tries -= 1;
                    continue;
                }
                prop = Some(id);
                // The client's game notices the hit (or the prop lands).
                let until = Instant::now() + Duration::from_secs(3);
                let mut trail: Vec<[i32; 3]> = Vec::new();
                let client1 = loop {
                    self.run(step, Duration::from_millis(50))?;
                    if trail.len() < 8 {
                        if let Some(a) = self.prop_info(1, id, step, opts)?.at {
                            trail.push([a.pos[0] as i32, a.pos[1] as i32, a.pos[2] as i32]);
                        }
                    }
                    let c = self.npc_info(1, z, step, opts)?;
                    if c.thrown.0 > client0.thrown.0 || Instant::now() >= until {
                        break c;
                    }
                };
                if client1.thrown.0 == client0.thrown.0 {
                    let pi = self.prop_info(1, id, step, opts)?;
                    misses.push(format!(
                        "thrown {t:?}; the prop went {trail:?} and ended at {:?}, the puppet at {:?} (biggest change of speed striking it, props followed: {})",
                        pi.at.map(|a| a.pos),
                        client1.pupat.map(|a| a.pos),
                        client1.tdbg
                    ));
                    // Missed (the zombie moved, or something stood between).
                    self.run(step, Duration::from_millis(1000))?;
                    continue;
                }
                if client1.thrown.0 != client0.thrown.0 + 1 {
                    return Err(fail(
                        step,
                        format!(
                            "one {kind} throw: the client's puppet noted {:?} before and {:?} after ({client1:?}); before: {}",
                            client0.thrown,
                            client1.thrown,
                            said.join("; ")
                        ),
                    ));
                }
                throws += 1;
                let (struck_at, dmg) = client1
                    .thrown
                    .1
                    .split_once(':')
                    .and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<i32>().ok()?)))
                    .ok_or_else(|| {
                        fail(
                            step,
                            format!("the client's thrown note {:?}", client1.thrown.1),
                        )
                    })?;
                let before = host0.hp.unwrap_or(0);
                // Long enough for a request to come and go twice.
                let until = Instant::now() + Duration::from_millis(1500);
                let host1 = loop {
                    self.run(step, Duration::from_millis(50))?;
                    let h = self.npc_info(0, z, step, opts)?;
                    let gone = !h.valid || h.hp.is_some_and(|x| x <= 0);
                    if Instant::now() >= until || (dmg > 0 && gone) {
                        break h;
                    }
                };
                let gone = !host1.valid
                    || host1.hp.is_some_and(|x| x <= 0)
                    || self.players[0].app.world().state_of(z).has(flags::REMOVED);
                let after = if gone { 0 } else { host1.hp.unwrap_or(0) };
                let took = before - after;
                let want = dmg.min(before);
                let requests = i64::from(host1.thrown.0) - i64::from(host0.thrown.0);
                if took != want || requests != i64::from(dmg > 0) {
                    return Err(fail(
                        step,
                        format!(
                            "a {kind} throw struck the client's puppet at {struck_at:.0} units a second ({dmg} damage in one game) and the host's zombie took {took} ({before} to {after}) from {requests} request(s); its hits (time:health after:attacker): {}",
                            host1.hurts
                        ),
                    ));
                }
                if dmg > 0 {
                    applied += 1;
                }
                said.push(format!(
                    "a {kind} throw ({speed:.0} units a second, a prop of {mass:.0}) struck the client's puppet at {struck_at:.0}: {dmg} damage in one game, and the host's zombie took {took} ({before} to {after}) from one request (its hits: {})",
                    host1.hurts
                ));
                if gone {
                    let until = Instant::now() + opts.reply;
                    loop {
                        let c = self.npc_info(1, z, step, opts)?;
                        if c.rag && !c.pup {
                            break;
                        }
                        if Instant::now() >= until {
                            return Err(fail(
                                step,
                                format!("zombie {z} died in the host's game but the client's never showed it: {c:?}"),
                            ));
                        }
                        self.run(step, Duration::from_millis(50))?;
                    }
                    dead = true;
                    said.push("both games show its death".to_string());
                }
                break;
            }
            if dead {
                break;
            }
        }
        if !dead {
            return Err(fail(
                step,
                format!(
                    "the fast throw didn't kill zombie {z} ({full} health): {}",
                    said.join("; ")
                ),
            ));
        }
        let requests = self.players[1].app.world_stats().requests - requests0;
        let props1 = self.props_count(1, step, opts)?;
        said.push(format!(
            "{throws} throws struck, {applied} hurt, {requests} request(s) of any kind from the client meanwhile; the client's game froze {} and put back {} props meanwhile",
            props1.0.saturating_sub(props0.0),
            props1.1.saturating_sub(props0.1)
        ));
        // Away again: the client's player goes back where it was.
        self.put_client(
            step,
            [start[0], start[1], start[2] - EYE_HEIGHT + LIFT],
            opts,
        )?;
        Ok(format!("thrown: {}", said.join("; ")))
    }

    /// HM-336: the hits enemy `id`, held by `hlamp_whold`, took in the
    /// host's game since it had taken `since`: how many in all now, and
    /// the new ones (amount, the class that dealt it), oldest first (the
    /// addon keeps the last 40).
    fn held_hits(
        &mut self,
        id: u32,
        since: u32,
        step: &'static str,
        opts: &Options,
    ) -> Result<(u32, Vec<(i32, String)>), Failure> {
        let t = self.ask(
            0,
            &format!("hlamp_wholdinfo {id}"),
            "WHOLDINFO",
            Some(id),
            step,
            opts.reply,
        )?;
        let n: u32 = t.get("n").and_then(|x| x.parse().ok()).unwrap_or(0);
        let all: Vec<(i32, String)> = t
            .get("hits")
            .unwrap_or("-")
            .split(',')
            .filter_map(|h| {
                let (a, b) = h.split_once(':')?;
                Some((a.parse().ok()?, b.to_string()))
            })
            .collect();
        let k = (n.saturating_sub(since) as usize).min(all.len());
        Ok((n, all[all.len() - k..].to_vec()))
    }

    /// HM-341: where enemy `id`, held or free (`hlamp_whold`), is in the
    /// host's game now, and the farthest it was from the place it was
    /// given at a tick (`hlamp_wholdinfo`'s `at` and `far`).
    fn hits_where(
        &mut self,
        id: u32,
        step: &'static str,
        opts: &Options,
    ) -> Result<(Option<[f32; 3]>, f32), Failure> {
        let t = self.ask(
            0,
            &format!("hlamp_wholdinfo {id}"),
            "WHOLDINFO",
            Some(id),
            step,
            opts.reply,
        )?;
        let at = t.get("at").and_then(|a| {
            let v: Vec<f32> = a.split(',').filter_map(|x| x.parse().ok()).collect();
            (v.len() == 3).then(|| [v[0], v[1], v[2]])
        });
        let far = t.get("far").and_then(|x| x.parse().ok()).unwrap_or(0.0);
        Ok((at, far))
    }

    /// HM-345: the floor under `p` in the host's game (`hlamp_wfloor`,
    /// traced down from `p`, `ignore` left out), if a trace found one.
    fn hits_floor(
        &mut self,
        p: [f32; 3],
        ignore: u32,
        step: &'static str,
        opts: &Options,
    ) -> Result<Option<[f32; 3]>, Failure> {
        let t = self.ask(
            0,
            &format!("hlamp_wfloor {} {} {} {ignore}", p[0], p[1], p[2]),
            "WFLOOR",
            None,
            step,
            opts.reply,
        )?;
        if t.get("ok") != Some("1") {
            return Ok(None);
        }
        Ok(t.get("at").and_then(|a| {
            let v: Vec<f32> = a.split(',').filter_map(|x| x.parse().ok()).collect();
            (v.len() == 3).then(|| [v[0], v[1], v[2]])
        }))
    }

    /// HM-345: where the reference soldier is made for free twin `id` (a
    /// hovering manhack) on its `side`-th try: [`HITS_GUNNER_FREE_OFF`] from
    /// where the twin is now, on its -x, +y, -y then +x side, on the floor
    /// there, facing it. With the yaw, what was done and the farthest the
    /// twin went from its place.
    #[allow(clippy::type_complexity)]
    fn hits_gunner_spot(
        &mut self,
        id: u32,
        side: usize,
        step: &'static str,
        opts: &Options,
    ) -> Result<Option<([f32; 3], f32, String, f32)>, Failure> {
        let (a, far) = self.hits_where(id, step, opts)?;
        let Some(a) = a else {
            return Ok(None);
        };
        let (dx, dy) = [(-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (1.0, 0.0)][side % 4];
        let (x, y) = (
            a[0] + dx * HITS_GUNNER_FREE_OFF,
            a[1] + dy * HITS_GUNNER_FREE_OFF,
        );
        let floor = self.hits_floor([x, y, a[2]], id, step, opts)?;
        let z = floor.map_or(HITS_GUNNER[2], |f| f[2]);
        let yaw = (a[1] - y).atan2(a[0] - x).to_degrees();
        let text = format!(
            "the twin at {:.0},{:.0},{:.0}, the soldier at {x:.0},{y:.0},{z:.0}{}",
            a[0],
            a[1],
            a[2],
            if floor.is_some() {
                ""
            } else {
                " (no floor found)"
            }
        );
        Ok(Some(([x, y, z], yaw, text, far)))
    }

    /// HM-345: a free twin's grenade line (a hovering manhack, which moves
    /// while a grenade goes). One grenade at a time, each laid on the floor
    /// (`hlamp_wfloor`) [`HITS_NADE_OFF`] short of where its twin is then:
    /// the host's until [`HITS_NADE_FREE_HOST`] reached its twin, the
    /// client's until one did, each side at most [`HITS_NADE_FREE_TRIES`].
    /// One that went off past a grenade's reach from its twin (HM-344's run
    /// A: under the floor, at z -1183) or took nothing is dropped and laid
    /// again. Each host grenade is moved to the client's distance by the
    /// blast's fall; the client's is the same when it is within
    /// [`HITS_NADE_WITHIN`] of any of them (as a drum's further strikes,
    /// HM-338: the host's own grenade on a hovering manhack is read from a
    /// moving body, HM-344's runs 69 to 78 at its middle).
    #[allow(clippy::too_many_arguments)]
    fn hits_nade_free(
        &mut self,
        kind: &'static str,
        h: u32,
        c: u32,
        step: &'static str,
        opts: &Options,
    ) -> Result<HitLine, Failure> {
        let sent0 = self.blasts(1, "sent", step, opts)?;
        let made0 = self.blasts(0, "made", step, opts)?;
        let apart = |a: [f32; 3], b: [f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        let p_text = |p: Option<[f32; 3]>| {
            p.map_or("-".to_string(), |p| {
                format!("{:.0},{:.0},{:.0}", p[0], p[1], p[2])
            })
        };
        // (distance from the blast to its twin the tick before its first
        // hit, what it took) for each grenade kept; what each try was.
        let mut kept: [Vec<(f32, i32)>; 2] = [Vec::new(), Vec::new()];
        let mut said: [Vec<String>; 2] = [Vec::new(), Vec::new()];
        let mut client_tries = 0u32;
        for (i, id, key, want) in [(0usize, h, "nade", HITS_NADE_FREE_HOST), (1, c, "made", 1)] {
            let mut tries = 0;
            while kept[i].len() < want && tries < HITS_NADE_FREE_TRIES {
                tries += 1;
                self.ask(
                    0,
                    &format!("hlamp_whold {id} reblast"),
                    "WHOLD",
                    Some(id),
                    step,
                    opts.reply,
                )?;
                let made_before = self.blasts(0, "made", step, opts)?;
                let a = self.npc_info(0, id, step, opts)?.at.map(|t| t.pos);
                let p = if i == 0 {
                    HITS_HOST_TWIN
                } else {
                    HITS_CLIENT_TWIN
                };
                let a = a.unwrap_or([p[0], p[1], p[2] + HITS_HOVER]);
                let floor = self.hits_floor([a[0] - HITS_NADE_OFF, a[1], a[2]], id, step, opts)?;
                let g = floor.map_or([a[0] - HITS_NADE_OFF, a[1], p[2] + 8.0], |f| {
                    [f[0], f[1], f[2] + 8.0]
                });
                let t = self.ask(
                    i,
                    &format!(
                        "hlamp_whitnade {} {} {} {HITS_NADE_SETTLE} {HITS_NADE_FUSE}",
                        g[0], g[1], g[2]
                    ),
                    "WHITNADE",
                    None,
                    step,
                    opts.reply,
                )?;
                if t.get("ok") != Some("1") {
                    return Err(fail(
                        step,
                        format!(
                            "the {} couldn't make and arm a grenade: {t:?}",
                            self.players[i].label
                        ),
                    ));
                }
                if i == 1 {
                    client_tries += 1;
                }
                self.run(step, HITS_NADE_WAIT)?;
                let (twin, dmg) = self.hits_blast_at(id, key, step, opts)?;
                let (nade_at, made_at) = self.blast_places(step, opts)?;
                let blast = if i == 0 {
                    nade_at
                } else if self.blasts(0, "made", step, opts)? > made_before {
                    made_at
                } else {
                    None
                };
                let d = blast.zip(twin).map(|(b, t)| apart(b, t));
                let laid = format!("laid at {}", p_text(Some(g)));
                match d {
                    Some(d) if d <= HITS_NADE_REACH && dmg > 0 => {
                        kept[i].push((d, dmg));
                        said[i].push(format!("{dmg} at {d:.0} ({laid})"));
                    }
                    _ => said[i].push(format!(
                        "dropped: went off at {}, its twin {} at its first hit, took {dmg} ({laid})",
                        p_text(blast),
                        p_text(twin)
                    )),
                }
            }
        }
        let sent = self.blasts(1, "sent", step, opts)? - sent0;
        let made = self.blasts(0, "made", step, opts)? - made0;
        let client = kept[1].first().copied();
        let host_at: Vec<f32> = kept[0]
            .iter()
            .map(|&(dh, dmg)| match client {
                Some((dc, _)) => dmg as f32 + HITS_NADE_DMG * (dh - dc) / HITS_NADE_REACH,
                None => dmg as f32,
            })
            .collect();
        let mut why = String::new();
        if host_at.is_empty() {
            why = format!(
                "none of the host's {HITS_NADE_FREE_TRIES} grenades reached its twin within {HITS_NADE_REACH:.0}"
            );
        } else if client.is_none() {
            why = format!(
                "none of the client's {client_tries} grenades reached its twin within {HITS_NADE_REACH:.0}"
            );
        } else if sent != client_tries || made != client_tries {
            why = format!(
                "the client's grenades didn't explode once in each game: {client_tries} laid, the client's game sent {sent} blasts, the host's made {made}"
            );
        }
        let host_text: Vec<String> = host_at.iter().map(|v| format!("{v:.1}")).collect();
        Ok(HitLine {
            kind,
            attack: "frag grenade".to_string(),
            host: host_at.first().copied(),
            client: client.filter(|_| why.is_empty()).map(|x| x.1 as f32),
            how: format!(
                "one at a time on the floor {HITS_NADE_OFF:.0} short of its hovering twin, armed by each game (ArmGrenade); the client's exploded in its game ({sent} sent) and the host's game made its blast ({made}); host: {}; client: {}; the host's at the client's distance: {}",
                said[0].join(", "),
                said[1].join(", "),
                if host_text.is_empty() {
                    "-".to_string()
                } else {
                    host_text.join(" or ")
                }
            ),
            why,
            within: HITS_NADE_WITHIN,
            alt: host_at.iter().skip(1).copied().collect(),
        })
    }

    /// HM-343: where enemy `id` (`hlamp_whold`) was in the host's game the
    /// tick before a grenade's first hit on it, and what that grenade took
    /// from it in all: `nade`, the host's own check grenade; `made`, the
    /// blast it made for a client's grenade. No place until it was hit.
    fn hits_blast_at(
        &mut self,
        id: u32,
        key: &str,
        step: &'static str,
        opts: &Options,
    ) -> Result<(Option<[f32; 3]>, i32), Failure> {
        let t = self.ask(
            0,
            &format!("hlamp_wholdinfo {id}"),
            "WHOLDINFO",
            Some(id),
            step,
            opts.reply,
        )?;
        let at = t.get(&format!("at{key}")).and_then(|a| {
            let v: Vec<f32> = a.split(',').filter_map(|x| x.parse().ok()).collect();
            (v.len() == 3).then(|| [v[0], v[1], v[2]])
        });
        let dmg = t
            .get(&format!("dmg{key}"))
            .and_then(|x| x.parse().ok())
            .unwrap_or(0);
        Ok((at, dmg))
    }

    /// HM-339: a count from `hlamp_wblasts` in player `i`'s game (`sent`:
    /// its own grenades sent for their blast; `made`: client grenades'
    /// blasts it made).
    fn blasts(
        &mut self,
        i: usize,
        what: &str,
        step: &'static str,
        opts: &Options,
    ) -> Result<u32, Failure> {
        let t = self.ask(i, "hlamp_wblasts", "WBLASTS", None, step, opts.reply)?;
        Ok(t.get(what).and_then(|x| x.parse().ok()).unwrap_or(0))
    }

    /// HM-339: where the host's game's own check grenade went off
    /// (`nadeat`) and where it made the last client grenade's blast
    /// (`madeat`), from `hlamp_wblasts`.
    fn blast_places(
        &mut self,
        step: &'static str,
        opts: &Options,
    ) -> Result<(Option<[f32; 3]>, Option<[f32; 3]>), Failure> {
        let t = self.ask(0, "hlamp_wblasts", "WBLASTS", None, step, opts.reply)?;
        let place = |k: &str| {
            let v: Vec<f32> = t
                .get(k)?
                .split(',')
                .map(|x| x.parse().ok())
                .collect::<Option<_>>()?;
            (v.len() == 3).then(|| [v[0], v[1], v[2]])
        };
        Ok((place("nadeat"), place("madeat")))
    }

    /// HM-336: the id of the newest entity the host's game made under
    /// `name` (its spawn shared with that name), not yet removed.
    fn made_named(&self, name: &str) -> Option<u32> {
        let w = self.players[0].app.world();
        w.entries()
            .iter()
            .filter(|(id, e)| {
                e.state.spawn.as_ref().is_some_and(|s| s.name == name)
                    && !w.state_of(**id).has(flags::REMOVED)
            })
            .map(|(id, _)| *id)
            .max()
    }

    /// HM-336: the host's game makes enemy `class` at `at` facing `yaw`,
    /// waits until the client's game draws it, and holds it there
    /// (`hlamp_whold`, padded; `mode` `neutral`: also neutral to the
    /// players, the soldiers and the stand-ins; `free`: that, not held in
    /// place; `-`: only held). Returns its id.
    #[allow(clippy::too_many_arguments)]
    fn hits_twin(
        &mut self,
        class: &str,
        name: &str,
        at: [f32; 3],
        yaw: f32,
        mode: &str,
        step: &'static str,
        opts: &Options,
    ) -> Result<u32, Failure> {
        let id = self.spawn_enemy_facing(
            class,
            name,
            [at[0], at[1], at[2] + HITS_SPAWN_UP],
            yaw,
            // HM-343: as the maps make their manhacks (all 7, map data).
            if class == "npc_manhack" { "1" } else { "" },
            step,
            opts,
        )?;
        let t = self.ask(
            0,
            &format!("hlamp_whold {id} {} {} {} {}", at[0], at[1], at[2], mode),
            "WHOLD",
            Some(id),
            step,
            opts.reply,
        )?;
        if t.get("ok") != Some("1") {
            return Err(fail(
                step,
                format!("the host's game couldn't hold its {class} {id}: {t:?}"),
            ));
        }
        self.run(step, Duration::from_millis(500))?;
        Ok(id)
    }

    /// HM-336: the client's shots at twin `c`'s `aim` (`hlamp_wshoot`, the
    /// request path of a client's shot), [`HITS_SHOTS`] of them placed on
    /// that part in the client's game (any part for `center`): what each
    /// took from the host's twin, and what else happened.
    fn hits_client_shots(
        &mut self,
        c: u32,
        aim: &str,
        step: &'static str,
        opts: &Options,
    ) -> Result<(Vec<i32>, Vec<String>), Failure> {
        let mut took = Vec::new();
        let mut notes = Vec::new();
        let mut tries = 0;
        while took.len() < HITS_SHOTS && tries < HITS_SHOTS + 10 {
            tries += 1;
            let (n0, _) = self.held_hits(c, 0, step, opts)?;
            if self.shoot(c, aim, step, opts)?.is_none() {
                notes.push(format!("missed: {}", self.last_miss));
                self.run(step, Duration::from_millis(300))?;
                continue;
            }
            let until = Instant::now() + opts.reply;
            let new = loop {
                self.run(step, Duration::from_millis(100))?;
                let (n1, new) = self.held_hits(c, n0, step, opts)?;
                if n1 > n0 || Instant::now() >= until {
                    break new;
                }
            };
            let placed = self.npc_info(1, c, step, opts)?.lastshot;
            let part = placed.split(':').next().unwrap_or("-").to_string();
            if aim != "center" && part != aim {
                notes.push(format!("a shot at the {aim} was placed on the {part}"));
                self.run(step, Duration::from_millis(250))?;
                continue;
            }
            if new.is_empty() {
                notes.push(format!("a shot placed on the {part} took nothing"));
                took.push(0);
            } else {
                took.push(new.iter().map(|h| h.0).sum());
            }
            self.run(step, Duration::from_millis(250))?;
        }
        Ok((took, notes))
    }

    /// HM-336: one drum throw at `speed` (`hlamp_wthrowat` from the +x
    /// side, 120 units off) by game `i` at enemy `target`: the client's at
    /// its twin's puppet, its game noticing the strike and asking the
    /// host; the host's at its own twin, the game's own physics. Returns
    /// what the host's twin took (the sum of its hits in the 2 s after),
    /// whether it was struck (`None` when the throw missed), and a note.
    /// HM-343: for a `free` twin (a hovering manhack) the host's drum struck
    /// when its middle came within [`HITS_STRIKE_NEAR`] of the twin's in
    /// flight (where the drum comes to rest says nothing of one that moves).
    #[allow(clippy::too_many_arguments)]
    fn hits_throw(
        &mut self,
        i: usize,
        drum: u32,
        target: u32,
        speed: f32,
        free: bool,
        step: &'static str,
        opts: &Options,
    ) -> Result<(Option<i32>, String), Failure> {
        if i == 1 {
            let me = self.players[1]
                .app
                .slot()
                .ok_or_else(|| fail(step, "the client has no slot"))?;
            self.players[1].app.command(&format!("hlamp_wgrab {drum}"));
            self.until(
                step,
                opts.reply,
                &|r| {
                    format!(
                        "the host never gave drum {drum} to the client: {:?}",
                        r.players[0].app.world().state_of(drum)
                    )
                },
                &|r| r.players[0].app.world().state_of(drum).owner == me,
            )?;
            self.run(step, Duration::from_millis(300))?;
        }
        let (n0, _) = self.held_hits(target, 0, step, opts)?;
        let c0 = self.npc_info(1, target, step, opts)?.thrown;
        // HM-372: each game follows its own drum, to say what it met first.
        self.players[i]
            .app
            .command(&format!("hlamp_whitfly {drum} {target}"));
        let t = self.ask(
            i,
            &format!("hlamp_wthrowat {drum} {target} {speed:.0} 120 1 0 {HITS_THROW_UP}"),
            "WTHROWN",
            Some(drum),
            step,
            opts.reply,
        )?;
        if t.get("ok") != Some("1") {
            return Ok((None, format!("not thrown: {:?}", t.get("why"))));
        }
        self.run(step, Duration::from_millis(2000))?;
        let (_, new) = self.held_hits(target, n0, step, opts)?;
        let sum: i32 = new.iter().map(|h| h.0).sum();
        let list: Vec<String> = new.iter().map(|h| format!("{} by {}", h.0, h.1)).collect();
        // The drum's speed where it first struck something, and what that
        // was, as the client's game measures its own.
        let f = self.ask(i, "hlamp_whitflyinfo", "WHITFLY", None, step, opts.reply)?;
        let first = f.get("first").unwrap_or("none").to_string();
        let fly = format!(
            "first met {first} at {} (aimed {} up, lowest point {} over the floor then; fastest {}, its middle came {} from the twin's)",
            f.get("struck").unwrap_or("-"),
            t.get("up").unwrap_or("-"),
            f.get("gap").unwrap_or("-"),
            f.get("top").unwrap_or("-"),
            f.get("near").unwrap_or("-")
        );
        // HM-372: a throw counts only when the enemy is the first thing its
        // drum met (one that met the floor first arrived bounced, and the
        // bounce was read as the strike).
        let first_ok = hits_first_ok(&first);
        if i == 1 {
            let c1 = self.npc_info(1, target, step, opts)?.thrown;
            if c1.0 == c0.0 {
                return Ok((
                    None,
                    format!("the client's puppet noticed no strike ({fly})"),
                ));
            }
            if !first_ok {
                return Ok((
                    None,
                    format!(
                        "not counted, it met {first} first: struck the puppet as {} ({fly})",
                        c1.1
                    ),
                ));
            }
            return Ok((
                Some(sum),
                format!(
                    "struck the puppet as {} (speed:damage), the host's twin took {list:?} ({fly})",
                    c1.1
                ),
            ));
        }
        // HM-338: a drum read far faster than it was thrown jumped (HM-338's
        // first run: 14843 and 61064 for a throw of 1250, each taking 500):
        // not a throw at that speed, so it doesn't count as one.
        let top: f32 = f.get("top").and_then(|t| t.parse().ok()).unwrap_or(0.0);
        // HM-343: a free twin (a hovering manhack) is struck when the drum's
        // middle came near its own; a jump after that is the drum thrown
        // off the manhack (its middle came 14 from it, then 120 units in a
        // frame), not a jump into it.
        if free {
            let near: Option<f32> = f.get("near").and_then(|t| t.parse().ok());
            let jumped = if top > speed * HITS_JUMP {
                ", then thrown off it"
            } else {
                ""
            };
            return Ok(match near {
                Some(d) if d <= HITS_STRIKE_NEAR && first_ok => {
                    (Some(sum), format!("{fly}{jumped}, took {list:?}"))
                }
                Some(d) if d <= HITS_STRIKE_NEAR => (
                    None,
                    format!("not counted, it met {first} first ({fly}, took {list:?})"),
                ),
                _ => (None, format!("the drum didn't reach it ({fly})")),
            });
        }
        if top > speed * HITS_JUMP {
            return Ok((
                None,
                format!("the drum jumped, not a throw ({fly}; the twin took {list:?})"),
            ));
        }
        if !first_ok {
            return Ok((
                None,
                format!("not counted, it met {first} first ({fly}; the twin took {list:?})"),
            ));
        }
        if new.is_empty() {
            // Met it first and took nothing (a slow drum takes nothing from
            // a zombie, s42).
            return Ok((Some(0), format!("{fly}, took nothing")));
        }
        Ok((Some(sum), format!("{fly}, took {list:?}")))
    }

    /// HM-336: once the host's game removed twin `id`, the client's game
    /// shows its death with a ragdoll (`hlamp_rag_<id>`), which would stand
    /// in the next kind's way (shots and drums met it): removed in the
    /// client's game only, once it is there and the puppet is gone (a
    /// puppet still there then, `hlamp_pup_<id>`, is removed too: the third
    /// run's shots met a leftover `prop_dynamic`).
    fn hits_clear(&mut self, id: u32, step: &'static str, opts: &Options) -> Result<(), Failure> {
        let until = Instant::now() + opts.reply;
        loop {
            let c = self.npc_info(1, id, step, opts)?;
            if (c.rag && !c.pup) || Instant::now() >= until {
                break;
            }
            self.run(step, Duration::from_millis(200))?;
        }
        self.players[1].app.command(&format!(
            "sv_cheats 1;ent_fire hlamp_rag_{id} kill;ent_fire hlamp_pup_{id} kill"
        ));
        self.run(step, Duration::from_millis(300))
    }

    /// HM-336 (`--hits`, P-8 m3; with `--world`, on `a2_train_yard`): a
    /// client's attacks against the host's same attack, side by side in
    /// the host's game. For each kind of [`HIT_KINDS`] the host's game makes
    /// two, held still and padded (`hlamp_whold`), one at
    /// [`HITS_HOST_TWIN`] and one at [`HITS_CLIENT_TWIN`], and reads what
    /// each hit took:
    /// 1. shots: the client's player shoots its twin's puppet (head and
    ///    body for a kind with a head, its middle for the rest); the host's
    ///    reference is the game's own bullet, a Combine soldier's at the
    ///    host's twin (step 4), scaled to the pistol's 8;
    /// 2. a drum: the client's player throws one at its twin's puppet
    ///    ([`HITS_THROWS`]), the host's game throws another at its twin at
    ///    the same speed from the same side;
    /// 3. a frag grenade: each game makes one [`HITS_NADE_OFF`] from its
    ///    twin and pulls its pin (`hlamp_whitnade`; in the client's game it
    ///    is the client's own grenade);
    /// 4. the client's twin goes, and a soldier made at [`HITS_GUNNER`]
    ///    (made to hate the host's twin by name) fires at the host's twin
    ///    for up to [`HITS_GUNNER_SECS`] s.
    ///
    /// One line per kind and attack: host, client, equal or not
    /// ([`HitLine`]). Fails, listing them, when any differs or couldn't be
    /// measured (HM-335 expects gaps until HM-337 to HM-339).
    fn check_hits(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "hits";
        if opts.map != "a2_train_yard" {
            return Err(fail(step, "the hits check runs on a2_train_yard"));
        }
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        // The host's player near the soldier (an enemy far from it hardly
        // thinks, HM-96), out of the grenades' reach; both players kept
        // alive through blasts that may reach them.
        self.players[0].app.command(&format!(
            "{} {:.2} {:.2} {:.2}",
            opts.setpos,
            GRUNT_HOST[0],
            GRUNT_HOST[1],
            GRUNT_HOST[2] + LIFT
        ));
        self.players[0]
            .app
            .command("sv_cheats 1;hlamp_wsethealth 1000");
        self.players[1].app.command("hlamp_wsethealth 1000");
        // HM-341: no scripted chase while the twins are made: one flight
        // to the client's stand-in (a manhack's, HM-323) gave it an enemy
        // its own flight then kept after, past the hold (HM-336's twins
        // went 630 to 780 off, s210: a calm one stays held).
        self.players[0].app.command("hlamp_sinchase 0");
        let mut lines: Vec<HitLine> = Vec::new();
        for (k, &(class, kind, head)) in HIT_KINDS.iter().enumerate() {
            if !opts.hits_only.is_empty() && !opts.hits_only.iter().any(|c| c == class) {
                continue;
            }
            let up = if class == "npc_manhack" {
                HITS_HOVER
            } else {
                0.0
            };
            let at = |p: [f32; 3]| [p[0], p[1], p[2] + up];
            let hname = format!("check_hits_h{k}");
            let cname = format!("check_hits_c{k}");
            self.put_client(
                step,
                [
                    HITS_CLIENT_AT[0],
                    HITS_CLIENT_AT[1],
                    HITS_CLIENT_AT[2] + LIFT,
                ],
                opts,
            )?;
            // A manhack isn't kept by a held place (s196; s212: held, its
            // body flew 830 off while its origin read still): only padded.
            // HM-341: free, with no scripted chase, it hovers near its place.
            let mode = if class == "npc_manhack" {
                "free"
            } else {
                "neutral"
            };
            let h = self.hits_twin(class, &hname, at(HITS_HOST_TWIN), 180.0, mode, step, opts)?;
            let c = self.hits_twin(class, &cname, at(HITS_CLIENT_TWIN), 0.0, mode, step, opts)?;
            let mut said: Vec<String> = Vec::new();

            // 1. The client's shots.
            let aims: &[(&str, &str)] = if head {
                &[("head", "pistol, head"), ("chest", "pistol, body")]
            } else {
                &[("center", "pistol")]
            };
            let mut client_shots: Vec<(String, Option<f32>, String)> = Vec::new();
            for &(aim, attack) in aims {
                let (took, notes) = self.hits_client_shots(c, aim, step, opts)?;
                let mean =
                    (!took.is_empty()).then(|| took.iter().sum::<i32>() as f32 / took.len() as f32);
                let mut how = format!("the client's {} shot(s) took {took:?}", took.len());
                if !notes.is_empty() {
                    how.push_str(&format!(" ({})", notes.join("; ")));
                }
                client_shots.push((attack.to_string(), mean, how));
            }

            // 2. A drum each, at each speed.
            let dc = format!("check_hits_dc{k}");
            let dh = format!("check_hits_dh{k}");
            self.players[0].app.command(&format!(
                "hlamp_whitprop {} {} {} {dc}",
                HITS_CLIENT_AT[0] - 60.0,
                HITS_CLIENT_AT[1] + 60.0,
                HITS_CLIENT_AT[2] + 20.0
            ));
            self.players[0].app.command(&format!(
                "hlamp_whitprop {} {} {} {dh}",
                HITS_HOST_TWIN[0] + 200.0,
                HITS_HOST_TWIN[1] + 60.0,
                HITS_HOST_TWIN[2] + 20.0
            ));
            self.until(
                step,
                opts.reply,
                &|_| "the host's game never shared its two drums".to_string(),
                &|r| r.made_named(&dc).is_some() && r.made_named(&dh).is_some(),
            )?;
            let drum_c = self.made_named(&dc).expect("found");
            let drum_h = self.made_named(&dh).expect("found");
            let until = Instant::now() + opts.reply;
            while !self.prop_info(1, drum_c, step, opts)?.valid {
                if Instant::now() >= until {
                    return Err(fail(
                        step,
                        format!("the client's game never made the host's drum {drum_c}"),
                    ));
                }
                self.run(step, Duration::from_millis(200))?;
            }
            // HM-343: a hovering twin is missed more often (its middle 35 to
            // 55 off), so each side has its own number of throws.
            let tries_each = if mode == "free" {
                HITS_THROW_TRIES_FREE
            } else {
                HITS_THROW_TRIES
            };
            for speed in HITS_THROWS {
                let mut client = (None, String::new());
                let mut notes = Vec::new();
                // HM-338: the host's drum strikes [`HITS_HOST_STRIKES`]
                // times, each a throw tried again when it missed.
                let mut strikes: Vec<(i32, String)> = Vec::new();
                let mut tries = 0;
                while strikes.len() < HITS_HOST_STRIKES
                    && tries < tries_each * HITS_HOST_STRIKES as u32
                    && (tries < tries_each || !strikes.is_empty())
                {
                    tries += 1;
                    let t = self.hits_throw(0, drum_h, h, speed, mode == "free", step, opts)?;
                    match t.0 {
                        Some(x) => strikes.push((x, t.1)),
                        None => notes.push(format!("host: {}", t.1)),
                    }
                }
                let host: (Option<i32>, String) = (
                    strikes.first().map(|x| x.0),
                    strikes
                        .iter()
                        .map(|x| x.1.clone())
                        .collect::<Vec<_>>()
                        .join(" / "),
                );
                let alt: Vec<f32> = strikes.iter().skip(1).map(|x| x.0 as f32).collect();
                for _ in 0..tries_each {
                    client = self.hits_throw(1, drum_c, c, speed, false, step, opts)?;
                    if client.0.is_some() {
                        break;
                    }
                    notes.push(format!("client: {}", client.1));
                    self.run(step, Duration::from_millis(500))?;
                }
                let mut why = String::new();
                if host.0.is_none() {
                    why = format!("the host's drum never struck its twin in {tries_each} throws");
                } else if client.0.is_none() {
                    why = format!(
                        "the client's drum never struck its twin's puppet in {tries_each} throws"
                    );
                }
                lines.push(HitLine {
                    kind,
                    attack: format!("drum at {speed:.0}"),
                    host: host.0.map(|x| x as f32),
                    client: client.0.map(|x| x as f32),
                    how: format!(
                        "host: {}; client: {}{}",
                        host.1,
                        client.1,
                        if notes.is_empty() {
                            String::new()
                        } else {
                            format!(" (before: {})", notes.join("; "))
                        }
                    ),
                    why,
                    within: 0.0,
                    alt,
                });
            }
            for d in [&dc, &dh] {
                self.players[0].app.command(&format!("ent_fire {d} kill"));
            }

            // 3. A grenade each (HM-345: a free twin's, one at a time).
            if mode == "free" {
                let l = self.hits_nade_free(kind, h, c, step, opts)?;
                lines.push(l);
            } else {
                let (hn0, _) = self.held_hits(h, 0, step, opts)?;
                let (cn0, _) = self.held_hits(c, 0, step, opts)?;
                // HM-339: the client's grenade explodes once in each game: its
                // own (sent for its blast) and the host's blast of it.
                let sent0 = self.blasts(1, "sent", step, opts)?;
                let made0 = self.blasts(0, "made", step, opts)?;
                // HM-341: each grenade is laid from where its twin is now (a
                // held one is at its place; one that moved is followed), on
                // the floor. HM-343: free twins (manhacks) drift together
                // (2687 and 2728 in one run, the grenades 13 apart), so one
                // blast knocked the other twin before its own went: theirs go
                // one after the other, each laid once the last has settled.
                let one_by_one = mode == "free";
                let mut nades = Vec::new();
                let mut pre = Vec::new();
                let mut off = Vec::new();
                for (i, id, p) in [(0usize, h, HITS_HOST_TWIN), (1, c, HITS_CLIENT_TWIN)] {
                    let a = self.npc_info(0, id, step, opts)?.at.map(|t| t.pos);
                    let (x, y) = a.map_or((p[0], p[1]), |a| (a[0], a[1]));
                    let g = [x - HITS_NADE_OFF, y, p[2] + 8.0];
                    nades.push(g);
                    let t = self.ask(
                        i,
                        &format!(
                            "hlamp_whitnade {} {} {} {HITS_NADE_SETTLE} {HITS_NADE_FUSE}",
                            g[0], g[1], g[2]
                        ),
                        "WHITNADE",
                        None,
                        step,
                        opts.reply,
                    )?;
                    if t.get("ok") != Some("1") {
                        return Err(fail(
                            step,
                            format!(
                                "the {} couldn't make and arm a grenade: {t:?}",
                                self.players[i].label
                            ),
                        ));
                    }
                    // Where the twin was from its grenade (a free manhack drifts).
                    let a = self.npc_info(0, id, step, opts)?.at.map(|t| t.pos);
                    pre.push(a);
                    off.push(a.map_or(f32::INFINITY, |a| {
                        ((a[0] - g[0]).powi(2) + (a[1] - g[1]).powi(2) + (a[2] - g[2]).powi(2))
                            .sqrt()
                    }));
                    if one_by_one {
                        self.run(step, HITS_NADE_WAIT)?;
                    }
                }
                let (hb_d, cb_d) = (off[0], off[1]);
                if !one_by_one {
                    self.run(step, HITS_NADE_WAIT)?;
                }
                let (_, hb) = self.held_hits(h, hn0, step, opts)?;
                let (_, cb) = self.held_hits(c, cn0, step, opts)?;
                let sent = self.blasts(1, "sent", step, opts)? - sent0;
                let made = self.blasts(0, "made", step, opts)? - made0;
                let blast = |v: &[(i32, String)]| v.iter().map(|x| x.0).sum::<i32>();
                // HM-339: each grenade went off where it had rolled, so the
                // host's amount is moved to the client's distance by the
                // blast's own fall (75 over 175 units) before they are compared.
                let (ref_at, made_at) = self.blast_places(step, opts)?;
                // Where each twin stood the tick before its grenade went off
                // (HM-343: a free manhack moved between being read and the
                // blast: 54 at 78 read 2.5 s before didn't fit), else when the
                // grenades were armed.
                let (hb_at, hb_own) = self.hits_blast_at(h, "nade", step, opts)?;
                let (cb_at, cb_own) = self.hits_blast_at(c, "made", step, opts)?;
                let (twin_h, twin_c) = (hb_at.or(pre[0]), cb_at.or(pre[1]));
                let apart = |a: Option<[f32; 3]>, b: Option<[f32; 3]>| {
                    a.zip(b).map(|(a, b)| {
                        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2))
                            .sqrt()
                    })
                };
                let (dh, dc) = (apart(ref_at, twin_h), apart(made_at, twin_c));
                // Past a blast's reach is read where each twin was when it went.
                let (hb_d, cb_d) = (dh.unwrap_or(hb_d), dc.unwrap_or(cb_d));
                // HM-343: each twin's own grenade's hits, told apart in the host's
                // game (a drifted free twin may be reached by both blasts).
                let host_raw = if hb_at.is_some() { hb_own } else { blast(&hb) };
                let client_raw = if cb_at.is_some() { cb_own } else { blast(&cb) };
                let host_at_client = match (dh, dc) {
                    (Some(dh), Some(dc)) if host_raw > 0 => {
                        host_raw as f32 + HITS_NADE_DMG * (dh - dc) / HITS_NADE_REACH
                    }
                    _ => host_raw as f32,
                };
                let d_text = |d: Option<f32>| d.map_or("-".to_string(), |d| format!("{d:.0}"));
                let p_text = |p: Option<[f32; 3]>| {
                    p.map_or("-".to_string(), |p| {
                        format!("{:.0},{:.0},{:.0}", p[0], p[1], p[2])
                    })
                };
                let mut why = String::new();
                if hb_d > HITS_NADE_REACH || cb_d > HITS_NADE_REACH {
                    why = format!(
                        "a twin was past a grenade's reach ({HITS_NADE_REACH:.0}) from its grenade"
                    );
                } else if sent != 1 || made != 1 {
                    why = format!(
                    "the client's grenade didn't explode once in each game: the client's game sent {sent} blasts, the host's made {made}"
                );
                }
                lines.push(HitLine {
                kind,
                attack: "frag grenade".to_string(),
                host: (hb_d <= HITS_NADE_REACH).then_some(host_at_client),
                client: (cb_d <= HITS_NADE_REACH && why.is_empty()).then_some(client_raw as f32),
                how: format!(
                    "laid {HITS_NADE_OFF:.0} units off, armed by each game (ArmGrenade); the client's exploded in its game ({sent} sent) and the host's game made its blast ({made}); they went off {} and {} from where their twins were at their first hit (host: grenade at {}, twin at {}; client: blast at {}, twin at {}; the host's twin's own grenade took {host_raw}, the client's twin's {client_raw}), so the host's {host_raw} is {host_at_client:.1} at the client's distance; the host's twin took {:?}, the client's {:?}",
                    d_text(dh),
                    d_text(dc),
                    p_text(ref_at),
                    p_text(twin_h),
                    p_text(made_at),
                    p_text(twin_c),
                    hb.iter().map(|x| format!("{} by {}", x.0, x.1)).collect::<Vec<_>>(),
                    cb.iter().map(|x| format!("{} by {}", x.0, x.1)).collect::<Vec<_>>()
                ),
                why,
                within: HITS_NADE_WITHIN,
                alt: Vec::new(),
            });
            }

            // 4. The game's own bullets at the host's twin.
            self.players[0]
                .app
                .command(&format!("ent_fire {cname} kill"));
            self.hits_clear(c, step, opts)?;
            self.put_client(
                step,
                [GRUNT_AWAY[0], GRUNT_AWAY[1], GRUNT_AWAY[2] + LIFT],
                opts,
            )?;
            let gname = format!("check_hits_g{k}");
            let (gn0, _) = self.held_hits(h, 0, step, opts)?;
            // HM-341: a free twin (a manhack) hovers where it went, so the
            // soldier is made near where it is now (at HITS_GUNNER it fired
            // 30 s at one 1300 away and nothing came).
            // HM-345: on the floor HITS_GUNNER_FREE_OFF from it, facing it,
            // and made again on its next side (and where it is then) every
            // HITS_GUNNER_REMAKE s while none of its bullets took health
            // (HM-344's runs A and 2: 400 short on the -x side, none in 30 s).
            let mut gun_at = HITS_GUNNER;
            let mut gun_yaw = 0.0;
            let mut spots: Vec<String> = Vec::new();
            let mut far = 0.0;
            if mode == "free" {
                if let Some((at, yaw, text, f)) = self.hits_gunner_spot(h, 0, step, opts)? {
                    (gun_at, gun_yaw, far) = (at, yaw, f);
                    spots.push(text);
                }
            }
            let _gunner =
                self.hits_twin("npc_combine_s", &gname, gun_at, gun_yaw, "-", step, opts)?;
            // Made to hate it by name and told where it is (as the maps'
            // enemy finders do; HM-336's third run: a soldier made to hate
            // another fired nothing in 61 s), again every 10 s while no
            // bullet came.
            let tell =
                format!("hlamp_whate {gname} {hname};ent_fire {gname} UpdateEnemyMemory {hname}");
            self.players[0].app.command(&tell);
            let t0 = Instant::now();
            let mut told = 1u32;
            let mut bullets: Vec<(i32, String)> = Vec::new();
            let secs = if head {
                HITS_GUNNER_HEAD_SECS
            } else {
                HITS_GUNNER_SECS
            };
            while t0.elapsed() < Duration::from_secs(secs) {
                self.run(step, Duration::from_millis(1000))?;
                if bullets.is_empty()
                    && t0.elapsed() > Duration::from_secs(HITS_GUNNER_REMAKE * told as u64)
                {
                    if mode == "free" {
                        self.players[0]
                            .app
                            .command(&format!("ent_fire {gname} kill"));
                        self.run(step, Duration::from_millis(500))?;
                        if let Some((at, yaw, text, f)) =
                            self.hits_gunner_spot(h, told as usize, step, opts)?
                        {
                            (gun_at, gun_yaw, far) = (at, yaw, f);
                            spots.push(text);
                        }
                        self.hits_twin("npc_combine_s", &gname, gun_at, gun_yaw, "-", step, opts)?;
                    }
                    self.players[0].app.command(&tell);
                    told += 1;
                }
                let (_, new) = self.held_hits(h, gn0, step, opts)?;
                bullets = new;
                let amounts: Vec<i32> = bullets.iter().map(|x| x.0).collect();
                let (_, hd, _, body, heads) = shot_reference(&amounts);
                if body >= 3 && (!head || hd.is_some() && heads >= 2) {
                    break;
                }
            }
            let fired_s = t0.elapsed().as_secs_f32();
            let wander = if spots.is_empty() {
                String::new()
            } else {
                format!(
                    " (the twin, free, at most {far:.0} from where it was made; the soldier was made {HITS_GUNNER_FREE_OFF:.0} from it, facing it: {})",
                    spots.join("; then ")
                )
            };
            self.players[0]
                .app
                .command(&format!("ent_fire {gname} kill"));
            self.players[0]
                .app
                .command(&format!("ent_fire {hname} kill"));
            self.hits_clear(h, step, opts)?;
            let amounts: Vec<i32> = bullets.iter().map(|x| x.0).collect();
            let (rb, rh, base, body, heads) = shot_reference(&amounts);
            let from = format!(
                "the soldier's hits on the host's twin in {fired_s:.0} s: {amounts:?} (its gun's {base}: {body} on the body, {heads} on the head){wander}"
            );
            for (attack, client, how) in client_shots {
                let is_head = attack.ends_with("head");
                let (host, why) = match (is_head, rb, rh) {
                    (true, _, Some(v)) => (Some(v), String::new()),
                    (true, _, None) => (
                        None,
                        format!("no bullet of the soldier's met its head in {fired_s:.0} s"),
                    ),
                    (false, Some(v), _) => (Some(v), String::new()),
                    (false, None, _) if mode == "free" => (
                        None,
                        format!(
                            "no bullet of the soldier's took health in {fired_s:.0} s, and the twin isn't held (it flies)"
                        ),
                    ),
                    (false, None, _) => (
                        Some(0.0),
                        format!(
                            "no bullet of the soldier's took health in {fired_s:.0} s; whether it fired at it isn't seen"
                        ),
                    ),
                };
                lines.push(HitLine {
                    kind,
                    attack,
                    host,
                    client,
                    how: format!("{how}; {from}"),
                    why,
                    // One bullet's rounding; 7, a soldier's gun, when none came.
                    within: SHOT_DMG as f32 / if base > 0 { base as f32 } else { 7.0 },
                    alt: Vec::new(),
                });
            }
            for l in lines.iter().filter(|l| l.kind == kind) {
                said.push(l.line());
            }
            for s in &said {
                self.say(&format!("hits: {s}"));
            }
            self.run(step, Duration::from_millis(1000))?;
        }
        self.players[0].app.command("hlamp_sinchase 1");
        self.put_client(
            step,
            [GRUNT_AWAY[0], GRUNT_AWAY[1], GRUNT_AWAY[2] + LIFT],
            opts,
        )?;
        let off: Vec<String> = lines
            .iter()
            .filter(|l| l.verdict() != "equal")
            .map(|l| l.line())
            .collect();
        let equal = lines.len() - off.len();
        if !off.is_empty() {
            return Err(fail(
                step,
                format!(
                    "{} of {} attacks differ or couldn't be measured (the lines above have all {}): {}",
                    off.len(),
                    lines.len(),
                    lines.len(),
                    off.join(" | ")
                ),
            ));
        }
        Ok(format!(
            "hits: all {equal} attacks take the same from the host's twin and the client's"
        ))
    }

    /// HM-62 (`--shove MODE`): how much a zombie's puppet, moved by setting
    /// its place, disturbs props in the client's game. The client's
    /// puppets' collision is set to `mode` (`hlamp_wpupsolid`: 1 solid, 0
    /// off, auto). The client's player waits at `CLIENT_WAITS`; the host's
    /// game sets props in the way from `ZOMBIE_AT` and beside the player
    /// (`hlamp_wplace`, shared like any move of the host's); then a zombie
    /// walks through them to the player and stays a while. A measurement:
    /// it fails only when the run can't be set up. Says what the host's
    /// zombie moved, and what the client's game did that the host's didn't:
    /// props frozen (and of them next to the player with a puppet touching:
    /// the HM-62 rule), put back, taken as its player's push, the requests
    /// and desync repairs meanwhile, and how far its props ever were from
    /// the host's places.
    fn check_shove(&mut self, opts: &Options, mode: &str) -> Result<String, Failure> {
        let step = "shove";
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        let t = self.ask(
            1,
            &format!("hlamp_wpupsolid {mode}"),
            "WPUPSOLID",
            None,
            step,
            opts.reply,
        )?;
        if t.get("mode") != Some(mode) {
            return Err(fail(
                step,
                format!("the client's game didn't take collision {mode}: {t:?}"),
            ));
        }
        let flat =
            |a: &[f32; 3], b: &[f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        let list = self.players[0].app.world().list().to_vec();
        let mut props: Vec<Candidate> = Vec::new();
        for l in list.iter().filter(|l| l.class == "prop_physics") {
            let h = self.prop_info(0, l.id, step, opts)?;
            let c = self.prop_info(1, l.id, step, opts)?;
            if let (true, true, Some(a), Some(b)) = (h.valid, c.valid, h.at, c.at) {
                if apart(&a, &b) < 1.0
                    && h.mode == "mine"
                    && c.mode == "host"
                    && !h.hp.is_some_and(|x| x > 0)
                    && (a.pos[2] - ZOMBIE_AT[2]).abs() < 128.0
                {
                    props.push((l.id, a.pos, h.hp));
                }
            }
        }
        props.sort_by(|a, b| flat(&a.1, &ZOMBIE_AT).total_cmp(&flat(&b.1, &ZOMBIE_AT)));
        // In the zombie's way (it walks from ZOMBIE_AT to the player at
        // CLIENT_WAITS, 150 units along x), and two beside the player,
        // within its reach (BODY_REACH, 72) but clear of its body (the
        // floor ends before y 598 there: a prop set at 600,598 fell).
        let spots: [[f32; 2]; 6] = [
            [500.0, 650.0],
            [530.0, 622.0],
            [530.0, 678.0],
            [565.0, 650.0],
            [600.0, 702.0],
            [560.0, 692.0],
        ];
        if props.len() < spots.len() {
            return Err(fail(
                step,
                format!(
                    "only {} unbreakable props both games have at the same place",
                    props.len()
                ),
            ));
        }
        let ids: Vec<u32> = props.iter().take(spots.len()).map(|p| p.0).collect();
        let start = self.players[1]
            .pose
            .ok_or_else(|| fail(step, "no pose from the client game"))?
            .pose
            .head
            .pos;
        self.put_client(
            step,
            [CLIENT_WAITS[0], CLIENT_WAITS[1], CLIENT_WAITS[2] + LIFT],
            opts,
        )?;
        for (id, s) in ids.iter().zip(spots.iter()) {
            let t = self.ask(
                0,
                &format!(
                    "hlamp_wplace {id} {} {} {}",
                    s[0],
                    s[1],
                    ZOMBIE_AT[2] + 32.0
                ),
                "WPLACED",
                Some(*id),
                step,
                opts.reply,
            )?;
            if t.get("ok") != Some("1") {
                return Err(fail(
                    step,
                    format!("the host's game couldn't place prop {id}: {t:?}"),
                ));
            }
        }
        // Both games settle them, and the client's follows the host's.
        self.run(step, Duration::from_millis(3000))?;
        let until = Instant::now() + opts.reply;
        loop {
            let mut worst = 0.0f32;
            let mut seen = Vec::new();
            for id in &ids {
                let h = self.prop_info(0, *id, step, opts)?;
                let c = self.prop_info(1, *id, step, opts)?;
                if let (Some(a), Some(b)) = (h.at, c.at) {
                    worst = worst.max(apart(&a, &b));
                }
                seen.push(format!(
                    "{id}: host {:?} {}, client {:?} {} frozen={} fixes={}",
                    h.at.map(|a| a.pos),
                    h.mode,
                    c.at.map(|a| a.pos),
                    c.mode,
                    c.frozen,
                    c.fixes
                ));
            }
            if worst < 4.0 {
                break;
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!(
                        "the props set in the zombie's way never rested at the same places in both games ({worst:.0} units apart): {}",
                        seen.join("; ")
                    ),
                ));
            }
            self.run(step, Duration::from_millis(500))?;
        }
        let counts = |r: &mut Rig, step| -> Result<[u64; 4], Failure> {
            let t = r.ask(1, "hlamp_wprops", "WPROPSINFO", None, step, opts.reply)?;
            let n = |k: &str| t.get(k).and_then(|v| v.parse().ok()).unwrap_or(0);
            Ok([n("pushed"), n("corrected"), n("taken"), n("pupheld")])
        };
        let mut host0 = Vec::new();
        for id in &ids {
            host0.push(self.prop_info(0, *id, step, opts)?.at);
        }
        let c0 = counts(self, step)?;
        let req0 = self.players[1].app.world_stats().requests;
        let rep0 = self.players[1].app.world_stats().repaired;
        let z = self.spawn_enemy("npc_zombie", "check_shove", step, opts)?;
        // It walks to the player and stays there a while (its attacks).
        let t0 = Instant::now();
        let mut arrived: Option<Instant> = None;
        let mut ever_apart: std::collections::BTreeMap<u32, f32> =
            std::collections::BTreeMap::new();
        while t0.elapsed() < Duration::from_secs(20) {
            let h = self.npc_info(0, z, step, opts)?;
            if arrived.is_none() && h.at.is_some_and(|a| flat(&a.pos, &CLIENT_WAITS) < 80.0) {
                arrived = Some(Instant::now());
            }
            if arrived.is_some_and(|a| a.elapsed() >= Duration::from_secs(5)) {
                break;
            }
            for id in &ids {
                let hp = self.prop_info(0, *id, step, opts)?;
                let cp = self.prop_info(1, *id, step, opts)?;
                if let (Some(a), Some(b)) = (hp.at, cp.at) {
                    let d = apart(&a, &b);
                    let e = ever_apart.entry(*id).or_insert(0.0);
                    *e = e.max(d);
                }
            }
        }
        let walked = arrived.map(|a| (a - t0).as_secs_f32());
        // Everything settles (a frozen prop waits a second for the host).
        self.run(step, Duration::from_millis(3000))?;
        let c1 = counts(self, step)?;
        let req = self.players[1].app.world_stats().requests - req0;
        let rep = self.players[1].app.world_stats().repaired - rep0;
        let mut host_moved = 0;
        let mut differ = Vec::new();
        for (k, id) in ids.iter().enumerate() {
            let h = self.prop_info(0, *id, step, opts)?.at;
            let c = self.prop_info(1, *id, step, opts)?.at;
            if let (Some(a), Some(b)) = (host0[k], h) {
                if apart(&a, &b) > 4.0 {
                    host_moved += 1;
                }
            }
            if let (Some(a), Some(b)) = (h, c) {
                let d = apart(&a, &b);
                if d > 4.0 {
                    differ.push(format!("{id}: {d:.0}"));
                }
            }
        }
        let off: Vec<String> = ever_apart
            .iter()
            .filter(|(_, d)| **d > 8.0)
            .map(|(id, d)| format!("{id}: {d:.0}"))
            .collect();
        let d = |k: usize| c1[k].saturating_sub(c0[k]);
        // Away again: the client's player goes back where it was.
        self.put_client(
            step,
            [start[0], start[1], start[2] - EYE_HEIGHT + LIFT],
            opts,
        )?;
        Ok(format!(
            "shove (the client's puppets' collision {mode}): {} props set in the way of zombie {z}, which reached the client's player {}; the host's zombie moved {host_moved} of them; the client's game froze {} (of them {} next to its player with a puppet touching), put back {}, took {} as its player's push, made {req} request(s) and {rep} desync repair(s); {} prop(s) were ever more than 8 units from the host's place ({}), {} still differ after 3 s ({})",
            ids.len(),
            walked.map_or("never".to_string(), |s| format!("after {s:.1} s")),
            d(0),
            d(3),
            d(1),
            d(2),
            off.len(),
            off.join(", "),
            differ.len(),
            differ.join(", ")
        ))
    }

    /// Game `i`'s props pushed by something not its player (frozen) and
    /// put back at their rest so far (`hlamp_wprops`).
    fn props_count(
        &mut self,
        i: usize,
        step: &'static str,
        opts: &Options,
    ) -> Result<(u64, u64), Failure> {
        let t = self.ask(i, "hlamp_wprops", "WPROPSINFO", None, step, opts.reply)?;
        let n = |k: &str| t.get(k).and_then(|v| v.parse().ok()).unwrap_or(0);
        Ok((n("pushed"), n("corrected")))
    }

    // ---- resin (HM-43) ----

    /// Our player's resin in game `i` (`hlamp_resinq`).
    fn resin_of(&mut self, i: usize, step: &'static str, opts: &Options) -> Result<u32, Failure> {
        let t = self.ask(i, "hlamp_resinq", "RESIN", None, step, opts.reply)?;
        t.get("n").and_then(|v| v.parse().ok()).ok_or_else(|| {
            fail(
                step,
                format!("no resin count from the {}", self.players[i].label),
            )
        })
    }

    /// Resin items still there in the host's world, by id, with where
    /// they were listed (not the barnacle's: it hangs out of reach).
    fn resin_items(&self) -> Vec<(u32, [f32; 3])> {
        let w = self.players[0].app.world();
        w.list()
            .iter()
            .filter(|l| hlamp_net::resin::is_resin(&l.class) && !l.name.contains("barnacle"))
            .filter(|l| !w.state_of(l.id).has(flags::REMOVED))
            .filter_map(|l| w.place_of(l.id).map(|p| (l.id, p)))
            .collect()
    }

    /// Player `i` stores resin item `id` (`hlamp_wresin`, standing in for
    /// the backpack). Returns what it was worth.
    fn store_resin(
        &mut self,
        i: usize,
        id: u32,
        step: &'static str,
        opts: &Options,
    ) -> Result<u32, Failure> {
        let t = self.ask(
            i,
            &format!("hlamp_wresin {id}"),
            "WRESINSTORE",
            Some(id),
            step,
            opts.reply,
        )?;
        if t.get("ok") != Some("1") {
            return Err(fail(
                step,
                format!(
                    "the {} could not store resin item {id}",
                    self.players[i].label
                ),
            ));
        }
        Ok(t.get("n").and_then(|v| v.parse().ok()).unwrap_or(1))
    }

    /// With `--late` (HM-43): before the second game starts, the host's
    /// player stores three resin items. Returns what they were worth.
    fn resin_before_join(&mut self, opts: &Options) -> Result<u32, Failure> {
        let step = "resin: before the join";
        let items = self.resin_items();
        if items.len() < 5 {
            return Err(fail(
                step,
                format!("only {} resin items in {}", items.len(), opts.map),
            ));
        }
        let before = self.resin_of(0, step, opts)?;
        let mut worth = 0;
        for (id, _) in items.iter().take(3) {
            worth += self.store_resin(0, *id, step, opts)?;
        }
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the host's count is {:?} after three finds",
                    r.players[0].app.world().resin()
                )
            },
            &|r| r.players[0].app.world().resin().map(|x| x.total) == Some(worth),
        )?;
        let after = self.resin_of(0, step, opts)?;
        if after != before + worth {
            return Err(fail(
                step,
                format!("the host's player has {after} resin after finding {worth} from {before}"),
            ));
        }
        self.say(&format!(
            "before anyone joins, the host's player stored three resin items ({worth} resin)"
        ));
        Ok(worth)
    }

    /// Waits until game `i` has our player at `want` resin, and keeps it
    /// there (no second give) for 2 s.
    fn resin_settles(
        &mut self,
        i: usize,
        want: u32,
        step: &'static str,
        opts: &Options,
    ) -> Result<(), Failure> {
        let until = Instant::now() + opts.reply;
        let mut have = self.resin_of(i, step, opts)?;
        while have != want && Instant::now() < until {
            self.run(step, Duration::from_millis(300))?;
            have = self.resin_of(i, step, opts)?;
        }
        if have != want {
            return Err(fail(
                step,
                format!(
                    "the {}'s player has {have} resin, not {want}",
                    self.players[i].label
                ),
            ));
        }
        self.run(step, Duration::from_secs(2))?;
        let have = self.resin_of(i, step, opts)?;
        if have != want {
            return Err(fail(
                step,
                format!(
                    "the {}'s player went on to {have} resin after reaching {want}: given twice",
                    self.players[i].label
                ),
            ));
        }
        Ok(())
    }

    /// Waits until resin item `id` is gone in both games (looked at in each
    /// game with `hlamp_winfo`).
    fn resin_gone(&mut self, id: u32, step: &'static str, opts: &Options) -> Result<(), Failure> {
        self.item_gone(id, "resin item", step, opts)
    }

    /// Waits until item `id` (`what`, for the report) is gone in both games
    /// (looked at in each game with `hlamp_winfo`).
    fn item_gone(
        &mut self,
        id: u32,
        what: &str,
        step: &'static str,
        opts: &Options,
    ) -> Result<(), Failure> {
        for i in 0..2 {
            let until = Instant::now() + opts.reply;
            loop {
                let t = self.ask(
                    i,
                    &format!("hlamp_winfo {id}"),
                    "WINFO",
                    Some(id),
                    step,
                    opts.reply,
                )?;
                if t.get("valid") == Some("0") {
                    break;
                }
                if Instant::now() >= until {
                    return Err(fail(
                        step,
                        format!("{what} {id} is still in the {}", self.players[i].label),
                    ));
                }
                self.run(step, Duration::from_millis(300))?;
            }
        }
        Ok(())
    }

    /// HM-43: the client's player stores a resin item, then the host's:
    /// each raises both players' resin by what it was worth, once, and is
    /// gone in both games. With `before` (`--late`), the joiner's player
    /// was given the host's three earlier finds first.
    fn check_resin(&mut self, opts: &Options, before: Option<u32>) -> Result<String, Failure> {
        let step = "resin";
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        let mut said = Vec::new();
        if let Some(worth) = before {
            let host = self.resin_of(0, step, opts)?;
            self.resin_settles(1, host, step, opts)?;
            said.push(format!(
                "the second game's player, joining after three finds, was given all {worth} (both have {host})"
            ));
        }
        let (mut h, mut c) = (self.resin_of(0, step, opts)?, self.resin_of(1, step, opts)?);
        // Where the client's player stood: it goes back there at the end, so
        // the steps after this one start where they would without it.
        let home = self.players[1].pose.map(|p| {
            let at = p.pose.head.pos;
            [at[0], at[1], at[2] - EYE_HEIGHT + LIFT]
        });
        let items = self.resin_items();
        // The client's player: stands next to an item it can reach.
        let mut found = None;
        for (id, at) in items.iter() {
            if self.put_client_near(step, at, opts).is_ok() {
                found = Some(*id);
                break;
            }
        }
        let cid = found.ok_or_else(|| {
            let listed = self.players[0]
                .app
                .world()
                .list()
                .iter()
                .filter(|l| hlamp_net::resin::is_resin(&l.class))
                .count();
            fail(
                step,
                format!(
                    "the client's player can't stand by any of {} resin items ({listed} listed)",
                    items.len()
                ),
            )
        })?;
        let w = self.store_resin(1, cid, step, opts)?;
        self.say(&format!(
            "resin: the client's player stored item {cid} (worth {w}; it had {c}, the host's player {h})"
        ));
        self.resin_gone(cid, step, opts)?;
        self.resin_settles(1, c + w, step, opts)?;
        self.resin_settles(0, h + w, step, opts)?;
        (h, c) = (h + w, c + w);
        said.push(format!(
            "the client's player stored item {cid}: {w} more for both, the item gone in both games"
        ));
        let hid = self
            .resin_items()
            .into_iter()
            .map(|(id, _)| id)
            .find(|id| *id != cid)
            .ok_or_else(|| fail(step, "no resin item left for the host's player"))?;
        let w2 = self.store_resin(0, hid, step, opts)?;
        self.resin_gone(hid, step, opts)?;
        self.resin_settles(0, h + w2, step, opts)?;
        self.resin_settles(1, c + w2, step, opts)?;
        said.push(format!(
            "the host's player stored item {hid}: {w2} more for both, the item gone in both games; both end with {} resin",
            h + w2
        ));
        if let Some(at) = home {
            self.put_client(step, at, opts)?;
        }
        Ok(format!("resin: {}", said.join("; ")))
    }

    // ---- found weapons (HM-91) ----

    /// Found weapons still there in the host's world, by id (a pistol,
    /// shotgun or SMG lying in the world; not trip mines, which are items
    /// like grenades).
    fn weapon_items(&self) -> Vec<u32> {
        let w = self.players[0].app.world();
        // Listed at load, or made since (the pistol's template).
        let ids: BTreeSet<u32> = w
            .list()
            .iter()
            .map(|l| l.id)
            .chain(w.entries().keys().copied())
            .collect();
        ids.into_iter()
            .filter(|id| w.class_of(*id).is_some_and(is_found_weapon))
            .filter(|id| !w.state_of(*id).has(flags::REMOVED))
            .collect()
    }

    /// What game `i` did with this map's found weapons (`hlamp_wweapons`).
    fn weapons_of(
        &mut self,
        i: usize,
        step: &'static str,
        opts: &Options,
    ) -> Result<Vec<FoundWeapon>, Failure> {
        let t = self.ask(i, "hlamp_wweapons", "WWEAPONS", None, step, opts.reply)?;
        Ok(parse_weapons(t.get("list").unwrap_or("-")))
    }

    /// Waits until game `i` says `want` for found weapon `id` (given, as
    /// `hlamp_wweapons` puts it: own, client, host or `-`).
    fn weapon_given(
        &mut self,
        i: usize,
        id: u32,
        want: &str,
        step: &'static str,
        opts: &Options,
    ) -> Result<FoundWeapon, Failure> {
        let until = Instant::now() + opts.reply;
        loop {
            let list = self.weapons_of(i, step, opts)?;
            let got = list.into_iter().find(|f| f.id == id);
            if let Some(f) = got.as_ref().filter(|f| f.given == want) {
                return Ok(f.clone());
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!(
                        "the {} has found weapon {id} as {:?}, not given `{want}`",
                        self.players[i].label, got
                    ),
                ));
            }
            self.run(step, Duration::from_millis(300))?;
        }
    }

    /// HM-111: found weapon `id` goes from the client's game with no
    /// pickup (`hlamp_wvanish`, as its own map logic or physics would),
    /// with the client's player standing right by it. That is the client
    /// game's drift, never its player's pickup: no request goes to the
    /// host, the host keeps the weapon, nobody is given it, and the desync
    /// repair makes the client's copy again (so it can still be picked up).
    fn weapon_vanish(&mut self, id: u32, opts: &Options) -> Result<String, Failure> {
        let step = "weapons";
        let at = self.players[0]
            .app
            .world()
            .place_of(id)
            .ok_or_else(|| fail(step, format!("no place for found weapon {id}")))?;
        self.put_client_near(step, &at, opts)?;
        let before = self.players[1].app.world_stats().clone();
        let t = self.ask(
            1,
            &format!("hlamp_wvanish {id}"),
            "WVANISH",
            Some(id),
            step,
            opts.reply,
        )?;
        if t.get("ok") != Some("1") {
            return Err(fail(
                step,
                format!("the client's game could not remove found weapon {id}"),
            ));
        }
        // The client's addon sees it gone and counts it as drift (other
        // entities may drift or be asked for meanwhile: only this one's
        // count is looked at).
        // (A fast repair takes it off the lost list at once, so a repair of
        // it counts too.)
        let asked = before.asked_for(id);
        let repaired = before.repairs.get(&id).copied();
        self.until(
            step,
            opts.reply,
            &|_| format!("the client never reported found weapon {id} gone"),
            &|r| {
                let s = r.players[1].app.world_stats();
                s.lost.contains(&id)
                    || s.repairs.get(&id).copied() != repaired
                    || s.asked_for(id) > asked
            },
        )?;
        // Long enough for a wrong pickup to have reached the host and
        // given the weapon out.
        self.run(step, Duration::from_secs(3))?;
        let after = self.players[1].app.world_stats().clone();
        if after.asked_for(id) != asked {
            return Err(fail(
                step,
                format!(
                    "the client asked the host to remove found weapon {id} after it went with no pickup ({})",
                    after.asked.get(&id).map_or("", |a| a.1.as_str())
                ),
            ));
        }
        if !self.weapon_items().contains(&id) {
            return Err(fail(
                step,
                format!("the host removed found weapon {id} after it went from the client's game with no pickup"),
            ));
        }
        for i in [0, 1] {
            self.weapon_given(i, id, "-", step, opts)?;
        }
        // The desync repair makes the client's copy again.
        let t0 = Instant::now();
        loop {
            let (valid, _) = self.winfo(1, id, step, opts.reply)?;
            if valid {
                break;
            }
            if t0.elapsed() > DESYNC_WITHIN + Duration::from_secs(10) {
                return Err(fail(
                    step,
                    format!(
                        "found weapon {id} was not made again in the client's game; {}",
                        self.world_copies_differ()
                    ),
                ));
            }
            self.run(step, Duration::from_millis(250))?;
        }
        // Both games have it as a found weapon nobody was given, again.
        for i in [0, 1] {
            self.weapon_given(i, id, "-", step, opts)?;
        }
        Ok(format!(
            "found weapon {id} removed in the client's game with no pickup, its player beside it: local drift, no request, the host kept it, nobody given it, the client's copy made again in {:.1} s",
            t0.elapsed().as_secs_f32()
        ))
    }

    /// HM-91 (`--weapons client|host`): that game's player picks up the
    /// map's found weapon (`hlamp_wtake`, standing in for the hands): it is
    /// gone in both games, both players are given the weapon (the taker by
    /// the pickup, the other by HLA-MP), and the host's game runs the
    /// pickup's outputs (its story) exactly once.
    fn check_weapons(&mut self, opts: &Options, who: Solver) -> Result<String, Failure> {
        let step = "weapons";
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        let mut said = Vec::new();
        if self.weapon_items().is_empty() {
            if let Some((_, t)) = WEAPON_SPAWNS.iter().find(|(m, _)| *m == opts.map) {
                // The map's logic makes it later (after the glove training):
                // the host's game makes it now, as that logic would.
                self.players[0]
                    .app
                    .command(&format!("ent_fire {t} ForceSpawn"));
                self.until(
                    step,
                    opts.reply,
                    &|_| format!("no found weapon after `ent_fire {t} ForceSpawn`"),
                    &|r| !r.weapon_items().is_empty(),
                )?;
                said.push(format!("the host's game made the weapon ({t})"));
            }
        }
        let id = *self
            .weapon_items()
            .first()
            .ok_or_else(|| fail(step, format!("no found weapon in {}", opts.map)))?;
        // Both games must have it as a found weapon before anyone takes it.
        let until = Instant::now() + opts.reply;
        loop {
            let h = self.weapons_of(0, step, opts)?;
            let c = self.weapons_of(1, step, opts)?;
            let have = |l: &[FoundWeapon]| l.iter().any(|f| f.id == id && f.given == "-");
            if have(&h) && have(&c) {
                break;
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!("found weapon {id} is not in both games (host {h:?}, client {c:?})"),
                ));
            }
            self.run(step, Duration::from_millis(300))?;
        }
        let (taker, other, why) = match who {
            Solver::Client => (1, 0, "client"),
            Solver::Host => (0, 1, "host"),
        };
        // The host takes a client's pickup only within its reach: the
        // client's player stands by the weapon first, and goes back after.
        let home = self.players[1].pose.map(|p| {
            let at = p.pose.head.pos;
            [at[0], at[1], at[2] - EYE_HEIGHT + LIFT]
        });
        said.push(self.weapon_vanish(id, opts)?);
        if let (0, Some(at)) = (taker, home) {
            self.put_client(step, at, opts)?;
        }
        if taker == 1 {
            let at = self.players[0]
                .app
                .world()
                .place_of(id)
                .ok_or_else(|| fail(step, format!("no place for found weapon {id}")))?;
            self.put_client_near(step, &at, opts)?;
        }
        let t = self.ask(
            taker,
            &format!("hlamp_wtake {id}"),
            "WTAKE",
            Some(id),
            step,
            opts.reply,
        )?;
        if t.get("ok") != Some("1") {
            return Err(fail(
                step,
                format!(
                    "the {} could not pick up found weapon {id}",
                    self.players[taker].label
                ),
            ));
        }
        self.item_gone(id, "found weapon", step, opts)?;
        let mine = self.weapon_given(taker, id, "own", step, opts)?;
        self.weapon_given(other, id, why, step, opts)?;
        // Nothing more comes: no second give, no second run of the story.
        self.run(step, Duration::from_secs(2))?;
        let host = self.weapon_given(0, id, if taker == 0 { "own" } else { why }, step, opts)?;
        if host.picks != 1 {
            return Err(fail(
                step,
                format!(
                    "the host's game ran found weapon {id}'s pickup outputs {} times, not once",
                    host.picks
                ),
            ));
        }
        self.weapon_given(other, id, why, step, opts)?;
        if let (1, Some(at)) = (taker, home) {
            self.put_client(step, at, opts)?;
        }
        said.push(format!(
            "the {}'s player picked up found weapon {id} ({}): gone in both games, the {}'s player given it too, the host's game ran its pickup outputs once",
            self.players[taker].label, mine.weapon, self.players[other].label
        ));
        Ok(format!("weapons: {}", said.join("; ")))
    }

    /// HM-53: the client's player shoots enemy `id`'s puppet at a part
    /// (`hlamp_wshoot`). `Some` with what the ray met when it hit the
    /// puppet, `None` when it met something else (a wall in the way).
    fn shoot(
        &mut self,
        id: u32,
        aim: &str,
        step: &'static str,
        opts: &Options,
    ) -> Result<Option<String>, Failure> {
        let t = self.ask(
            1,
            &format!("hlamp_wshoot {id} {aim} {SHOT_DMG}"),
            "WSHOT",
            Some(id),
            step,
            opts.reply,
        )?;
        let ent = t.get("ent").unwrap_or("-").to_string();
        self.last_miss = format!(
            "{ent} {} at {} (from {} to {}, puppet at {})",
            t.get("name").unwrap_or("-"),
            t.get("at").unwrap_or("-"),
            t.get("from").unwrap_or("-"),
            t.get("to").unwrap_or("-"),
            t.get("org").unwrap_or("-")
        );
        Ok((t.get("ok") == Some("1")).then(|| format!("aimed at the {aim}, met the {ent}")))
    }

    /// HM-53: waits until the host's enemy `id` took a shot: its health
    /// moved from `before`, or it died. Returns how much it took and what
    /// the host's game has for it.
    fn shot_applied(
        &mut self,
        id: u32,
        before: Option<i32>,
        step: &'static str,
        opts: &Options,
    ) -> Result<(f32, NpcInfo), Failure> {
        let until = Instant::now() + opts.reply;
        loop {
            let h = self.npc_info(0, id, step, opts)?;
            // Health at or below 0 is a death on its way (the game takes
            // a moment to make the ragdoll).
            let dead = !h.valid
                || h.hp.is_some_and(|x| x <= 0)
                || self.players[0].app.world().state_of(id).has(flags::REMOVED);
            if dead || h.hp != before {
                let after = if dead { 0 } else { h.hp.unwrap_or(0) };
                let amount = (before.unwrap_or(0) - after).max(0) as f32;
                return Ok((amount, h));
            }
            if Instant::now() >= until {
                let client = self.npc_info(1, id, step, opts)?;
                return Err(fail(
                    step,
                    format!(
                        "the host's game never applied the client's shot on enemy {id} (health {before:?}): {h:?}; the client's: {:?}",
                        client
                    ),
                ));
            }
            self.run(step, Duration::from_millis(50))?;
        }
    }

    /// HM-53: shoots enemy `id` at `aim` until the host's enemy dies. Each
    /// shot must be placed on part `group` in the client's game, applied
    /// once as that part in the host's (taking `amount`, or what health it
    /// had left), never kill the client's copy, and the death must show in
    /// both games. `already` counts shots it took before.
    fn kill_by_shots(
        &mut self,
        id: u32,
        aim: &str,
        group: u8,
        amount: f32,
        step: &'static str,
        opts: &Options,
    ) -> Result<KillRun, Failure> {
        let part = hlamp_net::enemies::group::name(group);
        let before = self.npc_info(0, id, step, opts)?;
        let already = before.shots[group as usize];
        let mut run = KillRun {
            shots: already,
            hp: Vec::new(),
            death_ms: 0,
            seen_ms: 0,
        };
        let mut misses = 0;
        let mut hp = before.hp;
        let waited_until = Instant::now() + Duration::from_secs(20);
        loop {
            if run.shots >= 20 {
                return Err(fail(
                    step,
                    format!(
                        "enemy {id} still lives after {} shots at the {aim} ({:?})",
                        run.shots, run.hp
                    ),
                ));
            }
            // A zombie swinging at the player leans its head over its body:
            // a body shot waits for the swing to end (a player's would hit
            // the head too).
            if aim == "chest" && run.shots > already {
                // The last shot's flinch (bent over) plays out first.
                self.run(step, Duration::from_millis(600))?;
            }
            if aim == "chest" && Instant::now() < waited_until {
                let h = self.npc_info(0, id, step, opts)?;
                if matches!(
                    h.anim,
                    Some(hlamp_net::enemies::anim::ATTACK)
                        | Some(hlamp_net::enemies::anim::ATTACK2)
                ) {
                    self.run(step, Duration::from_millis(100))?;
                    continue;
                }
            }
            let Some(what) = self.shoot(id, aim, step, opts)? else {
                misses += 1;
                // Something may stand between (the ragdoll of the last
                // one): the enemy is on its way to the player, so the shot
                // is tried again for a while.
                if misses >= 30 {
                    let c = self.npc_info(1, id, step, opts)?;
                    return Err(fail(
                        step,
                        format!(
                            "the client's shots at enemy {id}'s {aim} keep missing its puppet (the ray met: {}; {c:?})",
                            self.last_miss
                        ),
                    ));
                }
                self.run(step, Duration::from_millis(300))?;
                continue;
            };
            let shot_at = Instant::now();
            run.shots += 1;
            let (took, h) = self.shot_applied(id, hp, step, opts)?;
            let dead = !h.valid
                || h.hp.is_some_and(|x| x <= 0)
                || self.players[0].app.world().state_of(id).has(flags::REMOVED);
            hp = h.hp;
            run.hp.push(if dead { 0 } else { h.hp.unwrap_or(0) });
            let c = self.npc_info(1, id, step, opts)?;
            let host_part = h.lastshot.split(':').next().unwrap_or("-").to_string();
            let client_part = c.lastshot.split(':').next().unwrap_or("-").to_string();
            // Once it died neither game keeps its enemy's shot counts.
            if !dead && (host_part != part || client_part != part) {
                return Err(fail(
                    step,
                    format!(
                        "a shot ({what}) was placed on the {client_part:?} in the client's game ({}) and applied to the {host_part:?} in the host's; the {part} was aimed at",
                        c.lastshot
                    ),
                ));
            }
            if !dead && (took - amount).abs() > 0.5 {
                return Err(fail(
                    step,
                    format!(
                        "a {part} shot took {took} health in the host's game, not {amount} ({:?})",
                        run.hp
                    ),
                ));
            }
            if c.valid && c.hp.is_some_and(|x| x < HP_PAD - 1000) {
                return Err(fail(
                    step,
                    format!("the client's copy of enemy {id} lost its padding: {c:?}"),
                ));
            }
            if dead {
                let until = Instant::now() + opts.reply;
                loop {
                    let c = self.npc_info(1, id, step, opts)?;
                    if c.rag && !c.pup {
                        run.seen_ms = shot_at.elapsed().as_millis();
                        run.death_ms = c.deathms.unwrap_or(run.seen_ms);
                        break;
                    }
                    if Instant::now() >= until {
                        return Err(fail(
                            step,
                            format!("enemy {id} died in the host's game but the client's never showed it: {c:?}"),
                        ));
                    }
                    self.run(step, Duration::from_millis(20))?;
                }
                let until = Instant::now() + opts.reply;
                loop {
                    let h = self.npc_info(0, id, step, opts)?;
                    if h.rag {
                        break;
                    }
                    if Instant::now() >= until {
                        return Err(fail(
                            step,
                            format!("no ragdoll of enemy {id} in the host's game: {h:?}"),
                        ));
                    }
                    self.run(step, Duration::from_millis(100))?;
                }
                return Ok(run);
            }
            self.run(step, Duration::from_millis(250))?;
        }
    }

    /// HM-53: the host's game makes an enemy at the zombie's place; waits
    /// until it has an id and the client's game draws it. Returns its id.
    fn spawn_enemy(
        &mut self,
        class: &str,
        name: &str,
        step: &'static str,
        opts: &Options,
    ) -> Result<u32, Failure> {
        self.spawn_enemy_at(class, name, ZOMBIE_AT, step, opts)
    }

    /// As [`Rig::spawn_enemy`], at `at` (HM-94).
    fn spawn_enemy_at(
        &mut self,
        class: &str,
        name: &str,
        at: [f32; 3],
        step: &'static str,
        opts: &Options,
    ) -> Result<u32, Failure> {
        self.spawn_enemy_facing(class, name, at, 0.0, "", step, opts)
    }

    /// As [`Rig::spawn_enemy_at`], facing `yaw` (HM-336); `phys`, when not
    /// empty, its `physdamagescale` (HM-343).
    #[allow(clippy::too_many_arguments)]
    fn spawn_enemy_facing(
        &mut self,
        class: &str,
        name: &str,
        at: [f32; 3],
        yaw: f32,
        phys: &str,
        step: &'static str,
        opts: &Options,
    ) -> Result<u32, Failure> {
        self.players[0].app.command(&format!(
            "hlamp_wnpcspawn {class} {} {} {} {yaw} {name} {phys}",
            at[0], at[1], at[2]
        ));
        let find = |r: &Rig| {
            r.players[0]
                .app
                .world()
                .entries()
                .iter()
                .find(|(id, e)| {
                    e.state.spawn.as_ref().is_some_and(|s| s.name == name)
                        && !r.players[0].app.world().state_of(**id).has(flags::REMOVED)
                })
                .map(|(id, _)| *id)
        };
        self.until(
            step,
            opts.reply,
            &|_| format!("the {class} the host's game made never got an id"),
            &|r| find(r).is_some(),
        )?;
        let id = find(self).expect("found");
        let until = Instant::now() + opts.reply;
        loop {
            let c = self.npc_info(1, id, step, opts)?;
            if c.pup && c.valid && c.merged {
                break;
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!("the client's game never drew the host's new {class} {id}: {c:?}"),
                ));
            }
            self.run(step, Duration::from_millis(200))?;
        }
        self.run(step, Duration::from_millis(500))?;
        Ok(id)
    }

    /// HM-94: the armored, poison and fast headcrabs, on
    /// `a2_headcrabs_tunnel` (the map holds them, so their models and
    /// graphs are loaded: made on `a2_pistol` they neither animate nor
    /// move). For each kind the host's game makes one at [`CRAB_AT`], the
    /// host's player farther from it than the client's:
    /// 1. the client's game draws it alike (puppet and copy);
    /// 2. it goes after the client's avatar, and the client's puppet follows
    ///    its path and plays only that kind's animations ([`CRABS`]),
    ///    walking or running among them;
    /// 3. its hit hurts the client's player. HM-323: its own AI's leap on
    ///    the client's stand-in, no scripted attack, each hit the player's
    ///    value ([`CRAB_LEAP`], [`CRAB_BITE`]); its leaps counted while
    ///    watched [`CRAB_WATCH`] s after the first;
    /// 4. the client's shots kill it in as many as one game's values give
    ///    (its health over a shot's damage), each applied once; a ragdoll in
    ///    both games, looking alike.
    ///
    /// Then the battery the map makes at load (`item_hlvr_prop_battery`,
    /// the power unit's) is in both games.
    fn check_crabs(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "crabs";
        if opts.map != "a2_headcrabs_tunnel" {
            return Err(fail(step, "the crabs check runs on a2_headcrabs_tunnel"));
        }
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        let dist = |a: &[f32; 3], b: &[f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        if dist(&CRAB_HOST, &CRAB_AT) < dist(&CRAB_CLIENT, &CRAB_AT) + 64.0 {
            return Err(fail(
                step,
                "the client's player must be the nearest to the headcrab",
            ));
        }
        let mut said = Vec::new();
        let mut god = false;
        let hits0 = self.players[1].app.world_stats().hits;
        let mut total_shots = 0u64;
        // HM-332: the host's player is hidden from enemies (notarget) for
        // the step. After a leap a walking headcrab backs off up to about 235
        // units (probe s189), here along the corridor towards the host's
        // player, and once nearer to it went for it (6 leaps at it in one
        // run), so which player it fights would be left to chance.
        self.players[0].app.command("sv_cheats 1;notarget");
        for (k, (class, walks, anims)) in CRABS.iter().enumerate() {
            if god {
                self.players[1].app.command("sv_cheats 1;god");
                god = false;
            }
            self.players[0].app.command(&format!(
                "{} {:.2} {:.2} {:.2}",
                opts.setpos,
                CRAB_HOST[0],
                CRAB_HOST[1],
                CRAB_HOST[2] + LIFT
            ));
            let wait_at = if *walks {
                CRAB_CLIENT
            } else {
                CRAB_CLIENT_NEAR
            };
            self.put_client(step, [wait_at[0], wait_at[1], wait_at[2] + LIFT], opts)?;
            let mut name = format!("check_crab{k}");
            let mut id = self.spawn_enemy_at(class, &name, CRAB_AT, step, opts)?;
            // HM-331: how many of this kind were made (CRAB_TRIES).
            let mut tries = 1u32;
            // 1. Drawn alike.
            self.looks_match(&[id], step, opts)?;
            let first = self.npc_info(0, id, step, opts)?;
            let full = first.hp.unwrap_or(0);
            let host_look = first.look.clone();
            // 2. and 3. After the client's avatar, followed; its hit.
            let (hp0, hurts0) = self.player_health(1, step, opts)?;
            let mut t0 = Instant::now();
            let mut host_samples: Vec<(Instant, [f32; 3])> = Vec::new();
            let mut client_samples: Vec<(Instant, [f32; 3])> = Vec::new();
            let mut seqs: BTreeSet<String> = BTreeSet::new();
            let mut codes: BTreeSet<u16> = BTreeSet::new();
            let mut hurt = None;
            let mut hits = 0;
            let mut last_host = None;
            let mut next_health = Instant::now();
            let mut hurt_seen: Option<Instant> = None;
            // HM-323: scripted attacks the host's addon played (none: the
            // leap is the AI's own), and the leaps the host's headcrab made
            // (its attack codes begun), counted while it is watched.
            let mut scripted = 0u32;
            let mut leaps = 0u32;
            let mut leaping = false;
            // HM-331: when its last leap ended (CRAB_IDLE).
            let mut leap_end: Option<Instant> = None;
            while t0.elapsed() < Duration::from_secs(CRAB_WATCH_MAX) {
                let h = self.npc_info(0, id, step, opts)?;
                let c = self.npc_info(1, id, step, opts)?;
                let now = Instant::now();
                if let Some(a) = h.at {
                    host_samples.push((now, a.pos));
                }
                // "<sends> goal <x,y,z> named <0|1> dist <d> own <f>,<h> wakes <w> attacks <n>"
                if let Some(a) = h
                    .sends
                    .rsplit(' ')
                    .next()
                    .and_then(|x| x.parse::<u32>().ok())
                {
                    scripted = scripted.max(a);
                }
                let leap = matches!(
                    h.anim,
                    Some(hlamp_net::enemies::anim::ATTACK | hlamp_net::enemies::anim::ATTACK2)
                );
                if leap && !leaping {
                    leaps += 1;
                }
                if leaping && !leap {
                    leap_end = Some(now);
                }
                leaping = leap;
                if let Some(a) = c.pupat {
                    client_samples.push((now, a.pos));
                }
                if c.pup && c.seq != "-" {
                    seqs.insert(c.seq.clone());
                }
                if let Some(code) = c.anim {
                    codes.insert(code);
                }
                hits = h.hits;
                last_host = Some(h);
                if now >= next_health {
                    next_health = now + Duration::from_millis(500);
                    let (hp, hurts) = self.player_health(1, step, opts)?;
                    if hurts > hurts0 && hurt.is_none() {
                        // The first hit is proven: the client's player is
                        // kept alive while the headcrab is watched (HM-323:
                        // a poison bite takes 25) and while it shoots.
                        hurt = Some((hp, hurts - hurts0));
                        self.players[1].app.command("sv_cheats 1;god");
                        god = true;
                    } else if let Some(x) = hurt.as_mut() {
                        x.1 = hurts - hurts0;
                    }
                }
                // HM-323: watched CRAB_WATCH s after its first hit, to count
                // the leaps its own AI makes (its puppet's attack is seen
                // in that time too).
                if hurt.is_some() && hits > 0 {
                    let since = *hurt_seen.get_or_insert(now);
                    if now.duration_since(since) >= Duration::from_secs(CRAB_WATCH) {
                        break;
                    }
                }
                // HM-331: a fast headcrab that missed and stands where it
                // landed is made again (its own AI leaps again only from
                // where it was made). HM-332: a walking one too: one that
                // missed can land on a ledge beside the client's player
                // (2425,1774, 25 units up) and stands there for good, as it
                // does by the host's own player (probe s192).
                if hits == 0
                    && hurt.is_none()
                    && !leaping
                    && tries < CRAB_TRIES
                    && leap_end.is_some_and(|e| now.duration_since(e) >= CRAB_IDLE)
                {
                    self.say(&format!(
                        "crabs: {class} {id}: its leap missed and it stood {:.0} s where it landed: made again ({} of {CRAB_TRIES})",
                        CRAB_IDLE.as_secs_f32(),
                        tries + 1
                    ));
                    self.players[0]
                        .app
                        .command(&format!("ent_fire {name} kill"));
                    self.run(step, Duration::from_millis(500))?;
                    tries += 1;
                    name = format!("check_crab{k}_{tries}");
                    id = self.spawn_enemy_at(class, &name, CRAB_AT, step, opts)?;
                    t0 = Instant::now();
                    host_samples.clear();
                    client_samples.clear();
                    leaps = 0;
                    leaping = false;
                    leap_end = None;
                    last_host = None;
                    continue;
                }
                self.run(step, Duration::from_millis(100))?;
            }
            let watched = t0.elapsed().as_secs_f32();
            self.say(&format!(
                "crabs: {class} {id}: {leaps} leap(s) in {watched:.0} s, {hits} of them hit the client's stand-in, {scripted} scripted attack(s)"
            ));
            // HM-332: the farthest it got from where it was made, not where
            // it ended: after a leap its own AI backs off (up to about 235
            // units, probe s189) and may be back near its start by then.
            let walked = host_samples.first().map_or(0.0, |a| {
                host_samples
                    .iter()
                    .map(|b| dist(&a.1, &b.1))
                    .fold(0.0f32, f32::max)
            });
            if *walks && walked < 64.0 {
                return Err(fail(
                    step,
                    format!(
                        "the host's {class} got only {walked:.0} units from where it was made in {:.0} s with the client's avatar the nearest player (the host's game: {last_host:?})",
                        t0.elapsed().as_secs_f32()
                    ),
                ));
            }
            let errs = follow_errors(&host_samples, &client_samples);
            if errs.is_empty() {
                return Err(fail(
                    step,
                    format!("no samples of the {class} from both games"),
                ));
            }
            let worst = errs.iter().copied().fold(0.0f32, f32::max);
            let mean = errs.iter().sum::<f32>() / errs.len() as f32;
            if worst > CRAB_WORST || mean > CRAB_MEAN {
                return Err(fail(
                    step,
                    format!(
                        "the client's puppet followed the host's {class} within {mean:.1} units on average, {worst:.1} at worst ({} samples)",
                        errs.len()
                    ),
                ));
            }
            let strange: Vec<&String> = seqs
                .iter()
                .filter(|s| !anims.contains(&s.as_str()))
                .collect();
            if !strange.is_empty() {
                return Err(fail(
                    step,
                    format!(
                        "the client's puppet of the {class} played {strange:?}, not its own animations {anims:?} (codes {codes:?})"
                    ),
                ));
            }
            if *walks && !seqs.contains(anims[0]) && !seqs.contains(anims[1]) {
                return Err(fail(
                    step,
                    format!(
                        "the client's puppet of the {class} never walked or ran ({} or {}): it played {seqs:?} (codes {codes:?})",
                        anims[0], anims[1]
                    ),
                ));
            }
            if !seqs.contains(anims[3]) {
                return Err(fail(
                    step,
                    format!(
                        "the client's puppet of the {class} never played its attack ({}): it played {seqs:?} (codes {codes:?})",
                        anims[3]
                    ),
                ));
            }
            let line = format!(
                "{class} {id} ({full} health): went {walked:.0} units after the client's avatar, the client's puppet within {mean:.1} units of its path on average ({worst:.1} at worst, {} samples), playing {seqs:?}",
                errs.len()
            );
            self.say(&format!("crabs: {line}"));
            said.push(line);
            let Some((hp1, n_hurt)) = hurt else {
                return Err(fail(
                    step,
                    format!(
                        "the host's {class} never hurt the client's player ({hits} hits reported by the host's game; last: {last_host:?})"
                    ),
                ));
            };
            if hits == 0 || !matches!((hp0, hp1), (Some(a), Some(b)) if b < a) {
                return Err(fail(
                    step,
                    format!(
                        "the client's player's health went {hp0:?} -> {hp1:?} after {n_hurt} hit(s) of the {class}; the host's game reported {hits}"
                    ),
                ));
            }
            if scripted > 0 {
                return Err(fail(
                    step,
                    format!(
                        "the host's addon played {scripted} scripted attack(s) of its {class} on the client's avatar: a headcrab's leap on a client is its own AI's (HM-323)"
                    ),
                ));
            }
            let want_dmg = if *class == "npc_headcrab_black" {
                CRAB_BITE
            } else {
                CRAB_LEAP
            };
            let (_, dmgs) = self.hurt_dmgs(1, hurts0, step, opts)?;
            if dmgs.is_empty() || dmgs.iter().any(|d| *d != want_dmg.to_string()) {
                return Err(fail(
                    step,
                    format!(
                        "the {class}'s hits took {dmgs:?} from the client's player, not {want_dmg} each (its player value)"
                    ),
                ));
            }
            let made = if tries > 1 {
                format!(" (made {tries} times: a leap that missed, HM-331)")
            } else {
                String::new()
            };
            said.push(format!(
                "its own AI leapt {leaps} time(s) in {watched:.0} s{made}, {hits} on the client's stand-in, no scripted attack; the client's player lost {dmgs:?} ({} -> {} at the first)",
                hp0.unwrap_or(0),
                hp1.unwrap_or(0)
            ));
            // 4. Killed by the client's shots.
            self.run(step, Duration::from_millis(500))?;
            // HM-333: a headcrab that leapt behind the pipe along the wall
            // can't be seen from the client's spot (the pipe's crown is in
            // the way): the client's player steps up beside the pipe first,
            // as a player would, and shoots down behind it (probe s193).
            if let Some(at) = self.npc_info(0, id, step, opts)?.at.map(|a| a.pos) {
                if behind_pipe(&at) {
                    let x = at[0].clamp(CRAB_PIPE_X.0, CRAB_PIPE_X.1);
                    self.put_client(step, [x, CRAB_PIPE_SHOOT_Y, CRAB_CLIENT[2] + LIFT], opts)?;
                    let line = format!(
                        "{class} {id} stood behind the pipe at {:.0},{:.0},{:.0}: the client's player stepped to {x:.0},{CRAB_PIPE_SHOOT_Y:.0} to shoot it",
                        at[0], at[1], at[2]
                    );
                    self.say(&format!("crabs: {line}"));
                    said.push(line);
                }
            }
            let kill = self.kill_by_shots(id, "center", 0, SHOT_DMG as f32, step, opts)?;
            let want = (full as f32 / SHOT_DMG as f32).ceil() as u32;
            if kill.shots != want {
                return Err(fail(
                    step,
                    format!(
                        "the {class} took {} shots to die ({:?}); one game's values ({full} health, {SHOT_DMG} a shot) give {want}",
                        kill.shots, kill.hp
                    ),
                ));
            }
            let c = self.npc_info(1, id, step, opts)?;
            if !same_look(&c.raglook, &host_look) {
                return Err(fail(
                    step,
                    format!(
                        "the client's ragdoll of the {class} looks like {:?}, the host's like {host_look:?}",
                        c.raglook
                    ),
                ));
            }
            total_shots += kill.shots as u64;
            said.push(format!(
                "it died to {} shots, as one game's values give ({:?}); both games show the ragdoll, alike; death shown {} ms after the killing shot",
                kill.shots, kill.hp, kill.death_ms
            ));
        }
        if god {
            self.players[1].app.command("sv_cheats 1;god");
        }
        let sent = self.players[1].app.world_stats().hits - hits0;
        if sent != total_shots {
            return Err(fail(
                step,
                format!("{total_shots} shots became {sent} request(s)"),
            ));
        }
        // The power unit's battery, made by the map at load in the host's
        // game, is in the client's too.
        let bats: Vec<u32> = self.players[0]
            .app
            .world()
            .list()
            .iter()
            .filter(|l| l.class == "item_hlvr_prop_battery")
            .map(|l| l.id)
            .collect();
        if bats.is_empty() {
            return Err(fail(
                step,
                "the host's world lists no item_hlvr_prop_battery",
            ));
        }
        for b in &bats {
            let (hv, _) = self.winfo(0, *b, step, opts.reply)?;
            let (cv, _) = self.winfo(1, *b, step, opts.reply)?;
            if !(hv && cv) {
                return Err(fail(
                    step,
                    format!(
                        "the battery {b} exists in the host's game: {hv}, in the client's: {cv}"
                    ),
                ));
            }
        }
        // HM-332: notarget is a toggle: the host's player is seen again.
        self.players[0].app.command("sv_cheats 1;notarget");
        said.push(format!(
            "every shot was one request ({total_shots}); the battery ({}) is in both games",
            bats.iter()
                .map(|b| b.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        Ok(format!("crabs: {}", said.join("; ")))
    }

    /// HM-95: a manhack, on `a2_drainage` (chapter 3's first manhacks). The
    /// host's game makes one at [`MANHACK_AT`], the host's player farther
    /// from it than the client's:
    /// 1. the client's game draws it (a puppet; its own copy asleep, bone
    ///    merged onto the puppet), looking alike;
    /// 2. it flies after the client's avatar, and the client's puppet
    ///    follows its path in the air, height too, playing only
    ///    [`MANHACK_SEQ`];
    /// 3. its hit hurts the client's player. HM-323: one scripted flight,
    ///    then its own AI for good; no scripted attack, each cut
    ///    [`MANHACK_CUT`];
    /// 4. the client's shots kill it in as many as one game's values give,
    ///    each applied once; the client's puppet goes and its game makes no
    ///    ragdoll of its own: the pieces the host's manhack breaks into
    ///    (gibs and a ragdoll, shared props) are in both games.
    fn check_manhacks(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "manhacks";
        if opts.map != "a2_drainage" {
            return Err(fail(step, "the manhacks check runs on a2_drainage"));
        }
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        let dist = |a: &[f32; 3], b: &[f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        if dist(&MANHACK_HOST, &MANHACK_AT) < dist(&MANHACK_CLIENT, &MANHACK_AT) + 64.0 {
            return Err(fail(
                step,
                "the client's player must be the nearest to the manhack",
            ));
        }
        let mut said = Vec::new();
        let hits0 = self.players[1].app.world_stats().hits;
        self.players[0].app.command(&format!(
            "{} {:.2} {:.2} {:.2}",
            opts.setpos,
            MANHACK_HOST[0],
            MANHACK_HOST[1],
            MANHACK_HOST[2] + LIFT
        ));
        self.put_client(
            step,
            [
                MANHACK_CLIENT[0],
                MANHACK_CLIENT[1],
                MANHACK_CLIENT[2] + LIFT,
            ],
            opts,
        )?;
        // The host's player is hidden from enemies (notarget) for the
        // step: a manhack's own AI flies at the player its game knows when
        // it sees it, however far, so whether the addon sends it after the
        // client's avatar would be left to chance.
        self.players[0].app.command("sv_cheats 1;notarget");
        let class = "npc_manhack";
        let id = self.spawn_enemy_at(class, "check_manhack", MANHACK_AT, step, opts)?;
        // 1. Drawn alike.
        self.looks_match(&[id], step, opts)?;
        let first = self.npc_info(0, id, step, opts)?;
        let full = first.hp.unwrap_or(0);
        // 2. and 3. After the client's avatar, followed in the air; its hit.
        let (hp0, hurts0) = self.player_health(1, step, opts)?;
        let t0 = Instant::now();
        let mut host_samples: Vec<(Instant, [f32; 3])> = Vec::new();
        let mut client_samples: Vec<(Instant, [f32; 3])> = Vec::new();
        let mut seqs: BTreeSet<String> = BTreeSet::new();
        let mut codes: BTreeSet<u16> = BTreeSet::new();
        let mut hurt = None;
        let mut hits = 0;
        let mut last_host = None;
        let mut next_health = Instant::now();
        // HM-323: the scripted flights sent in all and whether it was handed
        // to its own AI for good (`own <flights>,<0|1>` in `sends`), and the
        // scripted attacks played (its last number).
        let mut flights = 0u32;
        let mut scripted = 0u32;
        let mut handed = false;
        while t0.elapsed() < Duration::from_secs(30) {
            let h = self.npc_info(0, id, step, opts)?;
            let c = self.npc_info(1, id, step, opts)?;
            let now = Instant::now();
            if let Some(a) = h.at {
                host_samples.push((now, a.pos));
            }
            // "<sends> goal <x,y,z> named <0|1> dist <d> own <f>,<h> wakes <w> attacks <n>"
            if let Some((f, hd)) = h
                .sends
                .split(" own ")
                .nth(1)
                .and_then(|x| x.split(' ').next())
                .and_then(|x| x.split_once(','))
            {
                flights = flights.max(f.parse().unwrap_or(0));
                handed |= hd == "1";
            }
            if let Some(a) = h
                .sends
                .rsplit(' ')
                .next()
                .and_then(|x| x.parse::<u32>().ok())
            {
                scripted = scripted.max(a);
            }
            if let Some(a) = c.pupat {
                client_samples.push((now, a.pos));
            }
            if c.pup && c.seq != "-" {
                seqs.insert(c.seq.clone());
            }
            if let Some(code) = c.anim {
                codes.insert(code);
            }
            hits = h.hits;
            last_host = Some(h);
            if now >= next_health {
                next_health = now + Duration::from_millis(500);
                let (hp, hurts) = self.player_health(1, step, opts)?;
                if hurts > hurts0 && hurt.is_none() {
                    // HM-323: the first cut is proven; 15 a cut, its own AI
                    // cuts often: the client's player is kept alive.
                    hurt = Some((hp, hurts - hurts0));
                    self.players[1].app.command("sv_cheats 1;god");
                } else if let Some(x) = hurt.as_mut() {
                    x.1 = hurts - hurts0;
                }
            }
            // The puppet's attack code may show after the hurt (the host
            // sends both): a little longer to see it. At least 8 s of its
            // flight are compared (it reaches the avatar in a second or two).
            if hurt.is_some()
                && hits > 0
                && t0.elapsed() >= Duration::from_secs(8)
                && (codes.contains(&hlamp_net::enemies::anim::ATTACK)
                    || t0.elapsed() >= Duration::from_secs(25))
            {
                break;
            }
            self.run(step, Duration::from_millis(100))?;
        }
        // The hit is proven: the client's player was kept alive (god, set
        // at the first cut) and stays so while it shoots.
        // From where it was made: it is quick, and may have reached the
        // avatar before the first sample.
        let flew = host_samples
            .iter()
            .map(|s| dist(&MANHACK_AT, &s.1))
            .fold(0.0f32, f32::max);
        if flew < 64.0 {
            return Err(fail(
                step,
                format!(
                    "the host's manhack moved only {flew:.0} units in {:.0} s with the client's avatar the nearest player (the host's game: {last_host:?})",
                    t0.elapsed().as_secs_f32()
                ),
            ));
        }
        let span = |s: &[(Instant, [f32; 3])]| {
            let lo = s.iter().map(|x| x.1[2]).fold(f32::INFINITY, f32::min);
            let hi = s.iter().map(|x| x.1[2]).fold(f32::NEG_INFINITY, f32::max);
            (lo, hi)
        };
        let (hlo, hhi) = span(&host_samples);
        let (clo, chi) = span(&client_samples);
        // It flies: on average well above the floor it was sent along
        // (z 114), where a walker would be (it swoops lower at times).
        let hmean =
            host_samples.iter().map(|x| x.1[2]).sum::<f32>() / host_samples.len().max(1) as f32;
        if hmean < MANHACK_CLIENT[2] + 32.0 {
            return Err(fail(
                step,
                format!("the host's manhack was at z {hmean:.0} on average ({hlo:.0} to {hhi:.0}), near the floor's height (z {}): it isn't flying", MANHACK_CLIENT[2]),
            ));
        }
        let errs = follow_errors(&host_samples, &client_samples);
        if errs.is_empty() {
            return Err(fail(step, "no samples of the manhack from both games"));
        }
        let worst = errs.iter().copied().fold(0.0f32, f32::max);
        let mean = errs.iter().sum::<f32>() / errs.len() as f32;
        if worst > MANHACK_WORST || mean > MANHACK_MEAN {
            return Err(fail(
                step,
                format!(
                    "the client's puppet followed the host's manhack within {mean:.1} units on average, {worst:.1} at worst ({} samples)",
                    errs.len()
                ),
            ));
        }
        if seqs.iter().any(|s| s != MANHACK_SEQ) || seqs.is_empty() {
            return Err(fail(
                step,
                format!(
                    "the client's puppet of the manhack played {seqs:?}, not only {MANHACK_SEQ} (codes {codes:?})"
                ),
            ));
        }
        said.push(format!(
            "{class} {id} ({full} health): flew {flew:.0} units after the client's avatar at heights {hlo:.0} to {hhi:.0}, {hmean:.0} on average (the client's puppet {clo:.0} to {chi:.0}), the puppet within {mean:.1} units of its path on average ({worst:.1} at worst, {} samples), playing {seqs:?} (codes {codes:?})",
            errs.len()
        ));
        self.say(&format!("manhacks: {}", said[0]));
        let Some((hp1, n_hurt)) = hurt else {
            return Err(fail(
                step,
                format!(
                    "the host's manhack never hurt the client's player ({hits} hits reported by the host's game; last: {last_host:?})"
                ),
            ));
        };
        if hits == 0 || !matches!((hp0, hp1), (Some(a), Some(b)) if b < a) {
            return Err(fail(
                step,
                format!(
                    "the client's player's health went {hp0:?} -> {hp1:?} after {n_hurt} hit(s) of the manhack; the host's game reported {hits}"
                ),
            ));
        }
        if !codes.contains(&hlamp_net::enemies::anim::ATTACK) {
            return Err(fail(
                step,
                format!("the client's puppet of the manhack never had the attack code: {codes:?}"),
            ));
        }
        if scripted > 0 {
            return Err(fail(
                step,
                format!(
                    "the host's addon played {scripted} scripted attack(s) of its manhack on the client's avatar: a manhack's cuts on a client are its own AI's (HM-323)"
                ),
            ));
        }
        if !handed {
            return Err(fail(
                step,
                format!(
                    "the host's manhack was never handed to its own AI after its scripted flight ({flights} flight(s) sent)"
                ),
            ));
        }
        let (_, dmgs) = self.hurt_dmgs(1, hurts0, step, opts)?;
        if dmgs.is_empty() || dmgs.iter().any(|d| *d != MANHACK_CUT.to_string()) {
            return Err(fail(
                step,
                format!(
                    "the manhack's cuts took {dmgs:?} from the client's player, not {MANHACK_CUT} each (sk_manhack_melee_dmg)"
                ),
            ));
        }
        said.push(format!(
            "{flights} scripted flight(s), then its own AI: {hits} cut(s) on the client's stand-in, no scripted attack; the client's player lost {dmgs:?} ({} -> {} at the first)",
            hp0.unwrap_or(0),
            hp1.unwrap_or(0)
        ));
        // 4. Killed by the client's shots; its pieces in both games.
        self.run(step, Duration::from_millis(500))?;
        // Pieces of a manhack in each game before (the map lays some about).
        let host_before = self.npc_info(0, id, step, opts)?.pieces.unwrap_or(0);
        let client_before = self.npc_info(1, id, step, opts)?.pieces.unwrap_or(0);
        let mut hp = self.npc_info(0, id, step, opts)?.hp;
        let mut shots = 0u32;
        let mut hps = Vec::new();
        let mut misses = 0;
        let mut died_at = None;
        let mut shot_at = Instant::now();
        while shots < 20 {
            let Some(_) = self.shoot(id, "center", step, opts)? else {
                misses += 1;
                if misses >= 30 {
                    let c = self.npc_info(1, id, step, opts)?;
                    return Err(fail(
                        step,
                        format!(
                            "the client's shots at the manhack keep missing its puppet (the ray met: {}; {c:?})",
                            self.last_miss
                        ),
                    ));
                }
                self.run(step, Duration::from_millis(300))?;
                continue;
            };
            shot_at = Instant::now();
            shots += 1;
            let (took, h) = self.shot_applied(id, hp, step, opts)?;
            let dead = !h.valid
                || h.hp.is_some_and(|x| x <= 0)
                || self.players[0].app.world().state_of(id).has(flags::REMOVED);
            hps.push(if dead { 0 } else { h.hp.unwrap_or(0) });
            if dead {
                died_at = h.at.map(|a| a.pos).or(host_samples.last().map(|s| s.1));
                break;
            }
            if (took - SHOT_DMG as f32).abs() > 0.5 {
                return Err(fail(
                    step,
                    format!(
                        "a shot took {took} health in the host's game, not {SHOT_DMG} ({hps:?})"
                    ),
                ));
            }
            hp = h.hp;
            self.run(step, Duration::from_millis(250))?;
        }
        let want = (full as f32 / SHOT_DMG as f32).ceil() as u32;
        if died_at.is_none() || shots != want {
            return Err(fail(
                step,
                format!(
                    "the manhack took {shots} shots ({hps:?}, dead: {}); one game's values ({full} health, {SHOT_DMG} a shot) give {want}",
                    died_at.is_some()
                ),
            ));
        }
        let until = Instant::now() + opts.reply;
        loop {
            let c = self.npc_info(1, id, step, opts)?;
            if !c.pup {
                break;
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!("the manhack died in the host's game but the client's still shows it: {c:?}"),
                ));
            }
            self.run(step, Duration::from_millis(20))?;
        }
        let shown = shot_at.elapsed().as_millis();
        // The pieces: break pieces are each game's own (HM-45); the
        // client's game breaks its puppet into the pieces the host's game
        // broke its manhack into.
        self.run(step, Duration::from_secs(1))?;
        let h = self.npc_info(0, id, step, opts)?;
        let c = self.npc_info(1, id, step, opts)?;
        let host_pieces = h.pieces.unwrap_or(0).saturating_sub(host_before);
        let client_pieces = c.pieces.unwrap_or(0).saturating_sub(client_before);
        if host_pieces == 0 || client_pieces != host_pieces || !c.rag {
            return Err(fail(
                step,
                format!(
                    "the dead manhack broke into {host_pieces} pieces in the host's game and {client_pieces} in the client's (its ragdoll there: {})",
                    c.rag
                ),
            ));
        }
        self.players[1].app.command("sv_cheats 1;god");
        self.players[0].app.command("sv_cheats 1;notarget");
        let sent = self.players[1].app.world_stats().hits - hits0;
        if sent != shots as u64 {
            return Err(fail(
                step,
                format!("{shots} shots became {sent} request(s)"),
            ));
        }
        said.push(format!(
            "it died to {shots} shots, as one game's values give ({hps:?}), each one request; the client's puppet went {} ms after the killing shot ({shown} ms seen); it broke into {host_pieces} pieces in each game",
            c.deathms.unwrap_or(shown),
        ));
        Ok(format!("manhacks: {}", said.join("; ")))
    }

    /// HM-96: a Combine grunt, on `a2_train_yard` (chapter 3's soldiers).
    /// With both players far away, the host's game makes one at
    /// [`GRUNT_AT`] and a zombie at [`GRUNT_ZOMBIE`]:
    /// 1. the client's game draws the grunt (a puppet; its copy asleep, bone
    ///    merged onto the puppet), looking alike;
    /// 2. the grunt fights the zombie in the host's game: the client's
    ///    puppet plays its firing (and its gun is heard there), and the
    ///    zombie dies in both games.
    ///    Then the client's player comes to [`GRUNT_CLIENT`]:
    /// 3. the grunt goes after the client's avatar and shoots it from where
    ///    it sees it; the client's puppet follows its path playing only
    ///    [`GRUNT_SEQS`], its firing heard; the shots hurt the client's
    ///    player;
    /// 4. the client's shots kill it in as many as one game's values give,
    ///    each applied once; the client's puppet goes and a ragdoll falls
    ///    there; what it drops in the host's game is in the client's too.
    fn check_grunts(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "grunts";
        if opts.map != "a2_train_yard" {
            return Err(fail(step, "the grunts check runs on a2_train_yard"));
        }
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        self.run(step, Duration::from_millis(1500))?;
        let dist = |a: &[f32; 3], b: &[f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        let mut said = Vec::new();
        let hits0 = self.players[1].app.world_stats().hits;
        // Both players far from the fight (farther than the addon's chase
        // range, 768): the grunt's own AI picks the zombie.
        self.players[0].app.command(&format!(
            "{} {:.2} {:.2} {:.2}",
            opts.setpos,
            GRUNT_HOST[0],
            GRUNT_HOST[1],
            GRUNT_HOST[2] + LIFT
        ));
        self.put_client(
            step,
            [GRUNT_AWAY[0], GRUNT_AWAY[1], GRUNT_AWAY[2] + LIFT],
            opts,
        )?;
        self.players[0].app.command("sv_cheats 1;notarget");
        let class = "npc_combine_s";
        let id = self.spawn_enemy_at(class, "check_grunt", GRUNT_AT, step, opts)?;
        // 1. Drawn alike.
        self.looks_match(&[id], step, opts)?;
        let first = self.npc_info(0, id, step, opts)?;
        let full = first.hp.unwrap_or(0);
        // 2. The fight with a zombie.
        let zid =
            self.spawn_enemy_at("npc_zombie", "check_grunt_zombie", GRUNT_ZOMBIE, step, opts)?;
        let t0 = Instant::now();
        let mut host_codes: BTreeSet<u16> = BTreeSet::new();
        let mut client_codes: BTreeSet<u16> = BTreeSet::new();
        let mut zhp = Vec::new();
        let mut zdead = false;
        while t0.elapsed() < Duration::from_secs(45) {
            let h = self.npc_info(0, id, step, opts)?;
            let c = self.npc_info(1, id, step, opts)?;
            host_codes.extend(h.anim);
            client_codes.extend(c.anim);
            let z = self.npc_info(0, zid, step, opts)?;
            if zhp.last() != Some(&z.hp) {
                zhp.push(z.hp);
            }
            if !z.valid
                || z.hp.is_some_and(|x| x <= 0)
                || self.players[0]
                    .app
                    .world()
                    .state_of(zid)
                    .has(flags::REMOVED)
            {
                zdead = true;
                break;
            }
            self.run(step, Duration::from_millis(150))?;
        }
        let fight_s = t0.elapsed().as_secs_f32();
        let fired_fight = self.npc_info(1, id, step, opts)?.fired;
        if !zdead {
            return Err(fail(
                step,
                format!(
                    "the host's grunt didn't kill the zombie in {fight_s:.0} s (its health: {zhp:?}; the grunt's codes {host_codes:?})"
                ),
            ));
        }
        let attack = hlamp_net::enemies::anim::ATTACK;
        if !host_codes.contains(&attack) || !client_codes.contains(&attack) || fired_fight == 0 {
            return Err(fail(
                step,
                format!(
                    "the grunt killed the zombie, but its firing wasn't shared: the host's codes {host_codes:?}, the client's puppet's {client_codes:?}, its gun heard {fired_fight} times in the client's game"
                ),
            ));
        }
        // The zombie is dead in the client's game too.
        let until = Instant::now() + opts.reply + Duration::from_secs(2);
        loop {
            let c = self.npc_info(1, zid, step, opts)?;
            if !c.pup && c.rag {
                break;
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!(
                        "the zombie died in the host's game but the client's still shows it: {c:?}"
                    ),
                ));
            }
            self.run(step, Duration::from_millis(100))?;
        }
        said.push(format!(
            "{class} {id} ({full} health) killed a zombie in {fight_s:.0} s in the host's game (its health {zhp:?}); the client's puppet played the codes {client_codes:?} (the host sent {host_codes:?}), its gun heard {fired_fight} times there, and the zombie died there too"
        ));
        self.say(&format!("grunts: {}", said[0]));
        // 3. After the client's avatar; its shots. The zombie's headcrab
        // (let go at its death) is taken away: it would go after the
        // avatar too.
        self.players[0].app.command("ent_fire npc_headcrab Kill");
        self.players[0].app.command(&format!(
            "{} {:.2} {:.2} {:.2}",
            opts.setpos,
            GRUNT_HOST2[0],
            GRUNT_HOST2[1],
            GRUNT_HOST2[2] + LIFT
        ));
        // HM-113: it may still be on its way back from where it ran (a
        // grenade of its own in the fight): up to 10 s for it to be nearer
        // the client's spot.
        let until = Instant::now() + Duration::from_secs(10);
        let g = loop {
            let g = self
                .npc_info(0, id, step, opts)?
                .at
                .map(|a| a.pos)
                .unwrap_or(GRUNT_AT);
            if dist(&g, &GRUNT_CLIENT) + 32.0 <= dist(&g, &GRUNT_HOST2) || Instant::now() >= until {
                break g;
            }
            self.run(step, Duration::from_millis(500))?;
        };
        if dist(&g, &GRUNT_CLIENT) + 32.0 > dist(&g, &GRUNT_HOST2) {
            return Err(fail(
                step,
                format!(
                    "after the fight the grunt is at {g:?}: the client's player at {GRUNT_CLIENT:?} wouldn't be the nearest"
                ),
            ));
        }
        self.put_client(
            step,
            [GRUNT_CLIENT[0], GRUNT_CLIENT[1], GRUNT_CLIENT[2] + LIFT],
            opts,
        )?;
        // HM-322: the grunt is told where the client's stand-in is
        // (`UpdateEnemyMemory`, as the maps' enemy finders tell soldiers
        // where the player is): facing away after its fight it may never
        // see the silent stand-in (once not in 40 s). The rest is its own AI.
        let slot = self.players[1]
            .app
            .slot()
            .ok_or_else(|| fail(step, "the client has no slot"))?;
        self.players[0].app.command(&format!(
            "ent_fire check_grunt UpdateEnemyMemory hlamp_sin_{slot}"
        ));
        let (hp0, hurts0) = self.player_health(1, step, opts)?;
        let fired0 = self.npc_info(1, id, step, opts)?.fired;
        let start = self
            .npc_info(0, id, step, opts)?
            .at
            .map(|a| a.pos)
            .unwrap_or(GRUNT_AT);
        let t0 = Instant::now();
        let mut host_samples: Vec<(Instant, [f32; 3])> = Vec::new();
        let mut client_samples: Vec<(Instant, [f32; 3])> = Vec::new();
        let mut seqs: BTreeSet<String> = BTreeSet::new();
        let mut codes: BTreeSet<u16> = BTreeSet::new();
        let mut hurt = None;
        let mut hits = 0;
        let mut fired = 0;
        let mut last_host = None;
        let mut next_health = Instant::now();
        let mut scripted = 0;
        while t0.elapsed() < Duration::from_secs(40) {
            let h = self.npc_info(0, id, step, opts)?;
            let c = self.npc_info(1, id, step, opts)?;
            let now = Instant::now();
            if let Some(a) = h.at {
                host_samples.push((now, a.pos));
            }
            if let Some(a) = c.pupat {
                client_samples.push((now, a.pos));
            }
            if c.pup && c.seq != "-" {
                seqs.insert(c.seq.clone());
            }
            codes.extend(c.anim);
            if h.chase != "-" {
                scripted += 1;
            }
            hits = h.hits;
            fired = h.fired;
            last_host = Some(h);
            if now >= next_health {
                next_health = now + Duration::from_millis(500);
                let (hp, hurts) = self.player_health(1, step, opts)?;
                if hurts > hurts0 {
                    if hurt.is_none() {
                        // HM-113: no more harm once it is shown (a grenade
                        // and its shots could kill the client's player).
                        self.players[1].app.command("sv_cheats 1;god");
                    }
                    hurt = Some((hp, hurts - hurts0));
                }
            }
            if hurt.is_some()
                && hits > 0
                && t0.elapsed() >= Duration::from_secs(8)
                && (codes.contains(&attack) || t0.elapsed() >= Duration::from_secs(30))
            {
                break;
            }
            self.run(step, Duration::from_millis(100))?;
        }
        let heard = self
            .npc_info(1, id, step, opts)?
            .fired
            .saturating_sub(fired0);
        let went = host_samples
            .iter()
            .map(|s| dist(&start, &s.1))
            .fold(0.0f32, f32::max);
        let errs = follow_errors(&host_samples, &client_samples);
        if errs.is_empty() {
            return Err(fail(step, "no samples of the grunt from both games"));
        }
        let worst = errs.iter().copied().fold(0.0f32, f32::max);
        let mean = errs.iter().sum::<f32>() / errs.len() as f32;
        if worst > GRUNT_WORST || mean > GRUNT_MEAN {
            return Err(fail(
                step,
                format!(
                    "the client's puppet followed the host's grunt within {mean:.1} units on average, {worst:.1} at worst ({} samples)",
                    errs.len()
                ),
            ));
        }
        if seqs.is_empty() || seqs.iter().any(|s| !GRUNT_SEQS.contains(&s.as_str())) {
            return Err(fail(
                step,
                format!(
                    "the client's puppet of the grunt played {seqs:?}, not only its kind's names {GRUNT_SEQS:?} (codes {codes:?})"
                ),
            ));
        }
        let Some((hp1, n_hurt)) = hurt else {
            return Err(fail(
                step,
                format!(
                    "the host's grunt never hurt the client's player ({hits} hits, {fired} shots reported by the host's game; it went {went:.0} units, by {}; last: {last_host:?})",
                    host_samples
                        .iter()
                        .step_by(10)
                        .map(|s| format!("{:.0},{:.0}", s.1[0], s.1[1]))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
            ));
        };
        if hits == 0 || !matches!((hp0, hp1), (Some(a), Some(b)) if b < a) {
            return Err(fail(
                step,
                format!(
                    "the client's player's health went {hp0:?} -> {hp1:?} after {n_hurt} hit(s) of the grunt; the host's game reported {hits}"
                ),
            ));
        }
        if !codes.contains(&attack) || heard == 0 {
            return Err(fail(
                step,
                format!(
                    "the client's puppet of the grunt never fired at the client's avatar: codes {codes:?}, its gun heard {heard} times"
                ),
            ));
        }
        // HM-322: its own AI alone, each bullet at the player's value (a
        // grenade it threw by itself meanwhile counts as a blast).
        if scripted > 0 {
            return Err(fail(
                step,
                format!(
                    "the host's addon sent its grunt after the client's avatar with the scripted chase in {scripted} looks: a soldier fights a client with its own AI (HM-322)"
                ),
            ));
        }
        let (_, dmgs) = self.hurt_dmgs(1, hurts0, step, opts)?;
        let bullets: Vec<&String> = dmgs.iter().filter(|d| !d.starts_with('b')).collect();
        if bullets.is_empty()
            || bullets
                .iter()
                .any(|d| !GRUNT_BULLETS.iter().any(|b| **d == b.to_string()))
        {
            return Err(fail(
                step,
                format!(
                    "the grunt's hits took {dmgs:?} from the client's player: its bullets should take {GRUNT_BULLETS:?} each (sk_npc_dmg_smg1, _ar2; b = a blast)"
                ),
            ));
        }
        said.push(format!(
            "with its own AI (never sent by the scripted chase) it went {went:.0} units and shot the client's stand-in ({hits} hits; the client's player took {dmgs:?}, {} -> {}), the puppet within {mean:.1} units of its path on average ({worst:.1} at worst, {} samples), playing {seqs:?} (codes {codes:?}), its gun heard {heard} times",
            hp0.unwrap_or(0),
            hp1.unwrap_or(0),
            errs.len()
        ));
        self.say(&format!("grunts: {}", said[1]));
        // 3b. HM-113: a grenade at the client's player: it lands by the
        // avatar, explodes in both games, and its blast hurts the client's
        // player once. First no grenade of its own still in the air.
        // HM-322: one its own AI throws at the client's stand-in, its blast
        // caught by the stand-in; only if none comes in NADE_OWN_WAIT s is
        // it made to throw (`hlamp_wnpcthrow` with no slot: aimed by its own
        // AI, at its enemy).
        let num = |s: &str, i: usize| -> u32 {
            s.split(',')
                .nth(i)
                .and_then(|x| x.parse().ok())
                .unwrap_or(0)
        };
        let until = Instant::now() + Duration::from_secs(12);
        loop {
            let h = self.npc_info(0, id, step, opts)?.nades;
            if num(&h, 0) <= num(&h, 1) || Instant::now() >= until {
                break;
            }
            self.run(step, Duration::from_millis(200))?;
        }
        // (`god` toggles: off here, so the blast can hurt. HM-322: 1000
        // health, as the grunt's own bullets keep coming while it waits for
        // its own grenade, at 7 each.) HM-322: the game's own blast, caught
        // by the stand-in, doesn't reach it from the rail's gutter (a
        // grenade rolled there twice, 90 units off, and hurt nobody), so up
        // to NADE_TRIES grenades; the first whose blast hurts the client's
        // player once passes, and the ones before are reported.
        self.players[1]
            .app
            .command("sv_cheats 1;god;hlamp_wsethealth 1000");
        self.run(step, Duration::from_millis(300))?;
        let mut missed: Vec<String> = Vec::new();
        let (g2, near, bdmg, before, after) = loop {
            // Made to throw only when none of its own comes: then at the
            // client's avatar (a throw with no target drops at its feet).
            let wait = if missed.is_empty() { NADE_OWN_WAIT } else { 10 };
            let g2 = self.grunt_nade(
                id,
                Some(slot),
                None,
                Some(Duration::from_secs(wait)),
                step,
                opts,
            )?;
            let near = dist(&g2.rest_at, &GRUNT_CLIENT);
            let blasts = num(&g2.client.1, 1).saturating_sub(num(&g2.client.0, 1));
            let last = g2.client.1.split(',').nth(2).unwrap_or("-").to_string();
            // id:dmg:before>after
            let mut parts = last.split(':');
            let bid = parts.next().and_then(|x| x.parse::<u32>().ok());
            let bdmg = parts
                .next()
                .and_then(|x| x.parse::<i32>().ok())
                .unwrap_or(0);
            let (before, after) = parts
                .next()
                .and_then(|x| x.split_once('>'))
                .map(|(a, b)| (a.parse::<i32>().ok(), b.parse::<i32>().ok()))
                .unwrap_or((None, None));
            let hurt_once = blasts == 1
                && bid == Some(g2.id)
                && bdmg > 0
                && matches!((before, after), (Some(a), Some(b)) if b < a);
            if near <= NADE_NEAR && hurt_once {
                break (g2, near, bdmg, before, after);
            }
            if blasts > 1 {
                return Err(fail(
                    step,
                    format!(
                        "grenade {} exploded {near:.0} units from the client's avatar; its blast hurt the client's player {blasts} times (last: {last}; grenades: the grunt's {} -> {})",
                        g2.id, g2.host.0, g2.host.1
                    ),
                ));
            }
            missed.push(format!(
                "grenade {} ({}) rested {near:.0} units from the avatar's feet at {:.0},{:.0},{:.0} and its blast hurt the client's player {blasts} time(s)",
                g2.id,
                if g2.forced { "made to throw" } else { "its own" },
                g2.rest_at[0],
                g2.rest_at[1],
                g2.rest_at[2]
            ));
            if missed.len() >= NADE_TRIES {
                self.players[1].app.command("sv_cheats 1;god");
                return Err(fail(
                    step,
                    format!(
                        "no grenade of the host's grunt hurt the client's player in {NADE_TRIES} tries: {}",
                        missed.join("; ")
                    ),
                ));
            }
            self.players[1].app.command("hlamp_wsethealth 1000");
        };
        self.players[1].app.command("sv_cheats 1;god");
        said.push(format!(
            "{}, grenade {} flew {:.0} units and rested {near:.0} from the avatar's feet, the client's copy within {:.1} units of the host's path on average ({:.1} at worst, {} samples, up to {} ms behind) and last seen {:.1} from it; it exploded {:.1} s after the throw began, shown in the client's game {:.1} units from where the host's did, and its blast hurt the client's player once: {bdmg} ({} -> {})",
            if g2.forced {
                format!("no grenade of its own in {NADE_OWN_WAIT} s, so made to throw one at the client's avatar (`hlamp_wnpcthrow {id} {slot}`; its blast still the game's, on the stand-in)")
            } else {
                "it threw one at the client's stand-in by itself (its own AI)".to_string()
            } + &if missed.is_empty() {
                String::new()
            } else {
                format!(" (after {} that didn't reach it: {})", missed.len(), missed.join("; "))
            },
            g2.id,
            g2.flew,
            g2.mean,
            g2.worst,
            g2.samples,
            g2.lag,
            g2.rest,
            g2.fuse_s,
            g2.boom,
            before.unwrap_or(0),
            after.unwrap_or(0)
        ));
        self.say(&format!("grunts: {}", said[2]));
        // 3c. HM-113: a grenade while a second zombie is near (after the
        // avatar's: thrown first, it moved the grunt from where step 3
        // needs it): shared once let go, on the same path in both games,
        // exploding in both.
        // HM-322: the grunt goes where its own AI takes it (once onto
        // GRUNT_ZOMBIE itself, where a zombie made there killed it): the
        // zombie goes to whichever of the two open spots is farther from it.
        let gat = self
            .npc_info(0, id, step, opts)?
            .at
            .map(|a| a.pos)
            .unwrap_or(GRUNT_AT);
        let z2_at = if dist(&gat, &GRUNT_ZOMBIE) >= dist(&gat, &GRUNT_AT) {
            GRUNT_ZOMBIE
        } else {
            GRUNT_AT
        };
        let _z2 = self.spawn_enemy_at("npc_zombie", "check_grunt_zombie2", z2_at, step, opts)?;
        self.run(step, Duration::from_millis(1500))?;
        // The zombie goes once the grenade is in the air (it could kill
        // the grunt before the rest of the check).
        let g1 = self.grunt_nade(
            id,
            None,
            Some("ent_fire check_grunt_zombie2 Kill"),
            None,
            step,
            opts,
        )?;
        said.push(format!(
            "fighting a second zombie it threw a grenade (made to, `hlamp_wnpcthrow`): grenade {} shared {:.1} s after, it flew {:.0} units, the client's copy within {:.1} units of the host's path on average ({:.1} at worst, {} samples, up to {} ms behind) and was last seen {:.1} from it; it exploded {:.1} s after the throw began and the client's game showed it {:.1} units from where the host's did (grenades: the grunt's {} -> {}, the client's {} -> {})",
            g1.id, g1.thrown_s, g1.flew, g1.mean, g1.worst, g1.samples, g1.lag, g1.rest, g1.fuse_s, g1.boom,
            g1.host.0, g1.host.1, g1.client.0, g1.client.1
        ));
        self.say(&format!("grunts: {}", said[3]));
        // 4. Killed by the client's shots; what it drops.
        self.run(step, Duration::from_millis(500))?;
        let items_before: BTreeSet<u32> = self.items_in(0);
        let mut hp = self.npc_info(0, id, step, opts)?.hp;
        // HM-113: from its health now (a grenade's blast may have hurt it).
        let full = hp.unwrap_or(full);
        let mut shots = 0u32;
        let mut hps = Vec::new();
        let mut misses = 0;
        let mut died_at = None;
        let mut shot_at = Instant::now();
        while shots < 20 {
            let Some(_) = self.shoot(id, "center", step, opts)? else {
                misses += 1;
                if misses >= 30 {
                    let c = self.npc_info(1, id, step, opts)?;
                    return Err(fail(
                        step,
                        format!(
                            "the client's shots at the grunt keep missing its puppet (the ray met: {}; {c:?})",
                            self.last_miss
                        ),
                    ));
                }
                // HM-322: on its own AI the grunt takes cover where the
                // world stands between it and the client's spot; the
                // client's player steps out to 120 units from it, on the
                // side of its spot, as a player would.
                if misses % 6 == 3 {
                    if let Some(g) = self.npc_info(0, id, step, opts)?.at.map(|a| a.pos) {
                        let (dx, dy) = (GRUNT_CLIENT[0] - g[0], GRUNT_CLIENT[1] - g[1]);
                        let len = (dx * dx + dy * dy).sqrt().max(1.0);
                        let to = [
                            g[0] + dx / len * 120.0,
                            g[1] + dy / len * 120.0,
                            g[2] + LIFT,
                        ];
                        self.put_client(step, to, opts)?;
                    }
                }
                self.run(step, Duration::from_millis(300))?;
                continue;
            };
            shot_at = Instant::now();
            shots += 1;
            let (took, h) = self.shot_applied(id, hp, step, opts)?;
            let dead = !h.valid
                || h.hp.is_some_and(|x| x <= 0)
                || self.players[0].app.world().state_of(id).has(flags::REMOVED);
            hps.push(if dead { 0 } else { h.hp.unwrap_or(0) });
            if dead {
                died_at = h.at.map(|a| a.pos).or(host_samples.last().map(|s| s.1));
                break;
            }
            if (took - SHOT_DMG as f32).abs() > 0.5 {
                return Err(fail(
                    step,
                    format!(
                        "a shot took {took} health in the host's game, not {SHOT_DMG} ({hps:?})"
                    ),
                ));
            }
            hp = h.hp;
            self.run(step, Duration::from_millis(250))?;
        }
        let want = (full as f32 / SHOT_DMG as f32).ceil() as u32;
        let Some(died_at) = died_at.filter(|_| shots == want) else {
            return Err(fail(
                step,
                format!(
                    "the grunt took {shots} shots ({hps:?}, dead: {}); one game's values ({full} health, {SHOT_DMG} a shot) give {want}",
                    died_at.is_some()
                ),
            ));
        };
        let until = Instant::now() + opts.reply;
        loop {
            let c = self.npc_info(1, id, step, opts)?;
            if !c.pup {
                break;
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!(
                        "the grunt died in the host's game but the client's still shows it: {c:?}"
                    ),
                ));
            }
            self.run(step, Duration::from_millis(20))?;
        }
        let shown = shot_at.elapsed().as_millis();
        self.run(step, Duration::from_secs(3))?;
        let c = self.npc_info(1, id, step, opts)?;
        if !c.rag {
            return Err(fail(
                step,
                format!("the dead grunt left no ragdoll in the client's game: {c:?}"),
            ));
        }
        let sent = self.players[1].app.world_stats().hits - hits0;
        if sent != shots as u64 {
            return Err(fail(
                step,
                format!("{shots} shots became {sent} request(s)"),
            ));
        }
        // Drops: items near where it died in the host's game that weren't
        // there before, each in the client's game near the same place.
        let mut drops = Vec::new();
        for item in self
            .items_in(0)
            .difference(&items_before)
            .copied()
            .collect::<Vec<_>>()
        {
            let h = self.prop_info(0, item, step, opts)?;
            let Some(ha) = h.at.filter(|_| h.valid) else {
                continue;
            };
            if dist(&ha.pos, &died_at) > 160.0 {
                continue;
            }
            let c = self.prop_info(1, item, step, opts)?;
            let class = self.players[0]
                .app
                .world()
                .class_of(item)
                .unwrap_or("-")
                .to_string();
            let apart = c.at.filter(|_| c.valid).map(|ca| dist(&ca.pos, &ha.pos));
            if !apart.is_some_and(|d| d < 24.0) {
                return Err(fail(
                    step,
                    format!(
                        "the grunt dropped {class} {item} at {:?} in the host's game; the client's game has it: {}, {apart:?} units away",
                        ha.pos, c.valid
                    ),
                ));
            }
            drops.push(format!(
                "{class} {item} ({:.1} apart)",
                apart.unwrap_or(0.0)
            ));
        }
        self.players[1].app.command("sv_cheats 1;god");
        self.players[0].app.command("sv_cheats 1;notarget");
        said.push(format!(
            "it died to {shots} shots, as one game's values give ({hps:?}), each one request; the client's puppet went {} ms after the killing shot ({shown} ms seen) and a ragdoll fell there; drops in both games: {}",
            c.deathms.unwrap_or(shown),
            if drops.is_empty() { "none".to_string() } else { drops.join(", ") }
        ));
        Ok(format!("grunts: {}", said.join("; ")))
    }

    /// HM-113: the host's grunt `id` throws a grenade (`hlamp_wnpcthrow`, at
    /// `slot`'s avatar when given). The grenade must be shared once let go
    /// (an id in both games; then `then` goes to the host's game), the
    /// client's copy must follow the host's
    /// path and rest where the host's did, and when the host's explodes the
    /// client's game must show it (its copy gone, an explosion shown).
    /// HM-322: with `own`, first waits that long for one the grunt's own AI
    /// throws, and only then makes it throw (`forced` in the result).
    /// Returns what was measured.
    fn grunt_nade(
        &mut self,
        id: u32,
        slot: Option<u8>,
        then: Option<&str>,
        own: Option<Duration>,
        step: &'static str,
        opts: &Options,
    ) -> Result<NadeRun, Failure> {
        let field =
            |s: &str, i: usize| -> String { s.split(',').nth(i).unwrap_or("-").to_string() };
        let num = |s: &str, i: usize| -> u32 { field(s, i).parse().unwrap_or(0) };
        let h0 = self.npc_info(0, id, step, opts)?.nades;
        let c0 = self.npc_info(1, id, step, opts)?.nades;
        let cmd = match slot {
            Some(s) => format!("hlamp_wnpcthrow {id} {s}"),
            None => format!("hlamp_wnpcthrow {id}"),
        };
        let mut forced = true;
        let mut t0 = Instant::now();
        if let Some(wait) = own {
            while t0.elapsed() < wait {
                let h = self.npc_info(0, id, step, opts)?.nades;
                if num(&h, 0) > num(&h0, 0) {
                    forced = false;
                    t0 = Instant::now();
                    break;
                }
                self.run(step, Duration::from_millis(100))?;
            }
        }
        if forced {
            let t = self.ask(0, &cmd, "WNPCTHROW", None, step, opts.reply)?;
            if t.get("ok") != Some("1") {
                return Err(fail(step, format!("the host's game refused `{cmd}`")));
            }
            t0 = Instant::now();
        }
        // Let go and shared: the host's count goes up and its id comes.
        let nid = loop {
            let h = self.npc_info(0, id, step, opts)?.nades;
            if num(&h, 0) > num(&h0, 0) {
                if let Ok(n) = field(&h, 3).parse::<u32>() {
                    if field(&h0, 3) != n.to_string() {
                        break n;
                    }
                }
            }
            if t0.elapsed() > Duration::from_secs(6) {
                return Err(fail(
                    step,
                    format!("the host's grunt threw no shared grenade within 6 s of `{cmd}` (its grenades: {h0} -> {h})"),
                ));
            }
            self.run(step, Duration::from_millis(50))?;
        };
        let thrown_s = t0.elapsed().as_secs_f32();
        if let Some(cmd) = then {
            self.players[0].app.command(cmd);
        }
        let mut host_samples: Vec<(Instant, [f32; 3])> = Vec::new();
        let mut client_samples: Vec<(Instant, [f32; 3])> = Vec::new();
        let mut host_gone = None;
        let mut client_seen = false;
        let t1 = Instant::now();
        while t1.elapsed() < Duration::from_secs(14) {
            let h = self.prop_info(0, nid, step, opts)?;
            let c = self.prop_info(1, nid, step, opts)?;
            let now = Instant::now();
            if let Some(a) = h.at.filter(|_| h.valid) {
                host_samples.push((now, a.pos));
            } else if host_gone.is_none() {
                host_gone = Some(now);
            }
            if let Some(a) = c.at.filter(|_| c.valid) {
                client_seen = true;
                client_samples.push((now, a.pos));
            }
            if host_gone.is_some()
                && (!c.valid || now.duration_since(host_gone.unwrap()) > opts.reply)
            {
                break;
            }
            self.run(step, Duration::from_millis(60))?;
        }
        let Some(gone_at) = host_gone else {
            return Err(fail(
                step,
                format!(
                    "the host's grenade {nid} never exploded in 14 s ({} samples)",
                    host_samples.len()
                ),
            ));
        };
        if !client_seen {
            return Err(fail(
                step,
                format!("the client's game never had the host's grenade {nid}"),
            ));
        }
        let c = self.prop_info(1, nid, step, opts)?;
        if c.valid {
            return Err(fail(
                step,
                format!(
                    "the host's grenade {nid} exploded but the client's copy is still there: {c:?}"
                ),
            ));
        }
        let dist = |a: &[f32; 3], b: &[f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        let lost = client_samples
            .last()
            .map(|s| s.0.saturating_duration_since(gone_at).as_millis())
            .unwrap_or(0);
        // From when the client's copy starts playing the host's motion: until
        // then it waits where it was made (the spawn and the first samples
        // come apart on a bad network), which is lateness, not a path.
        let first = client_samples.first().map(|s| s.1);
        let start = client_samples
            .iter()
            .position(|s| first.is_some_and(|f| dist(&f, &s.1) > 0.5))
            .map(|i| i.saturating_sub(1))
            .unwrap_or(0);
        let (errs, lag) = path_errors(&host_samples, &client_samples[start..]);
        if errs.is_empty() {
            return Err(fail(
                step,
                format!("no samples of grenade {nid} from both games"),
            ));
        }
        let worst = errs.iter().copied().fold(0.0f32, f32::max);
        let mean = errs.iter().sum::<f32>() / errs.len() as f32;
        let rest_h = host_samples.last().map(|s| s.1).unwrap_or([0.0; 3]);
        let rest_c = client_samples.last().map(|s| s.1).unwrap_or([0.0; 3]);
        let rest = dist(&rest_h, &rest_c);
        let flew = host_samples
            .first()
            .map(|s| dist(&s.1, &rest_h))
            .unwrap_or(0.0);
        if worst > NADE_WORST || mean > NADE_MEAN {
            let tail = |v: &[(Instant, [f32; 3])]| {
                v.iter()
                    .rev()
                    .take(4)
                    .map(|(t, p)| {
                        format!(
                            "{:+.2}s {:.1},{:.1},{:.1}",
                            t.saturating_duration_since(gone_at).as_secs_f32()
                                - gone_at.saturating_duration_since(*t).as_secs_f32(),
                            p[0],
                            p[1],
                            p[2]
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            return Err(fail(
                step,
                format!(
                    "the client's copy of grenade {nid} followed the host's path within {mean:.1} units on average, {worst:.1} at worst ({} samples, up to {lag} ms behind); last seen {rest:.1} from it (the host's last samples: {}; the client's: {}; the worst: {})",
                    errs.len(),
                    tail(&host_samples),
                    tail(&client_samples),
                    {
                        let k = errs
                            .iter()
                            .enumerate()
                            .fold((0, 0.0f32), |b, (i, e)| if *e > b.1 { (i, *e) } else { b })
                            .0;
                        let (tc, pc) = client_samples[start + k];
                        let near: Vec<String> = host_samples
                            .iter()
                            .filter(|(th, _)| {
                                th.saturating_duration_since(tc) < Duration::from_millis(400)
                                    && tc.saturating_duration_since(*th) < Duration::from_millis(1600)
                            })
                            .map(|(th, p)| {
                                format!(
                                    "{:+.2}s {:.0},{:.0},{:.0}",
                                    th.saturating_duration_since(tc).as_secs_f32()
                                        - tc.saturating_duration_since(*th).as_secs_f32(),
                                    p[0],
                                    p[1],
                                    p[2]
                                )
                            })
                            .collect();
                        format!(
                            "client sample {} of {} at {:.0},{:.0},{:.0}, {:.2} s after the first; the host's around it: {}",
                            start + k,
                            client_samples.len(),
                            pc[0],
                            pc[1],
                            pc[2],
                            tc.saturating_duration_since(t1).as_secs_f32(),
                            near.join("; ")
                        )
                    }
                ),
            ));
        }
        // Shown exploding in the client's game, and counted by the host.
        let until = Instant::now() + opts.reply;
        let (h1, c1) = loop {
            let h = self.npc_info(0, id, step, opts)?.nades;
            let c = self.npc_info(1, id, step, opts)?.nades;
            if num(&c, 0) > num(&c0, 0) && num(&h, 1) > num(&h0, 1) {
                break (h, c);
            }
            // (once both counted, where each exploded is compared below)
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!("grenade {nid} went in both games, but the explosion wasn't shared: the host's count {h0} -> {h}, the client's {c0} -> {c}"),
                ));
            }
            self.run(step, Duration::from_millis(100))?;
        };
        let place = |s: &str, i: usize| -> Option<[f32; 3]> {
            let p: Vec<f32> = field(s, i)
                .split(';')
                .filter_map(|x| x.parse().ok())
                .collect();
            (p.len() == 3).then(|| [p[0], p[1], p[2]])
        };
        let boom = match (place(&h1, 4), place(&c1, 3)) {
            (Some(a), Some(b)) => dist(&a, &b),
            _ => f32::INFINITY,
        };
        if boom > NADE_BOOM {
            return Err(fail(
                step,
                format!("grenade {nid} exploded {boom:.1} units apart in the two games (the host's grenades {h1}, the client's {c1})"),
            ));
        }
        Ok(NadeRun {
            boom,
            id: nid,
            thrown_s,
            flew,
            mean,
            worst,
            samples: errs.len(),
            lag,
            rest,
            rest_at: rest_h,
            fuse_s: gone_at.duration_since(t0).as_secs_f32(),
            lost_ms: lost,
            host: (h0, h1),
            client: (c0, c1),
            forced,
        })
    }

    /// HM-96: the ids of game `i`'s shared items (`item_*`) not removed.
    fn items_in(&self, i: usize) -> BTreeSet<u32> {
        let w = self.players[i].app.world();
        w.entries()
            .keys()
            .copied()
            .filter(|id| {
                w.class_of(*id).is_some_and(|c| c.starts_with("item_"))
                    && !w.state_of(*id).has(flags::REMOVED)
            })
            .collect()
    }

    /// HM-52 (`--shots`): pictures of up to three of the host's living
    /// enemies from the same place in both games. Returns how many were
    /// saved. HM-55: every enemy in a scripted pose comes first (and is
    /// pictured beyond the three), and `eyes.txt` beside the pictures
    /// gives each one's script and eye point in both games.
    fn enemy_shots(
        &mut self,
        ids: &[u32],
        from: &std::path::Path,
        to: &std::path::Path,
        step: &'static str,
        opts: &Options,
    ) -> Result<usize, Failure> {
        let _ = std::fs::create_dir_all(to);
        // The game writes a picture under its own folders (a relative
        // `screenshots\\` folder), so it is looked for by name.
        fn find(dir: &std::path::Path, name: &str, depth: u32) -> Option<std::path::PathBuf> {
            for e in std::fs::read_dir(dir).ok()?.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if depth > 0 {
                        if let Some(f) = find(&p, name, depth - 1) {
                            return Some(f);
                        }
                    }
                } else if p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(name))
                {
                    return Some(p);
                }
            }
            None
        }
        let mut saved = 0;
        let mut taken = 0;
        let mut order = Vec::new();
        for id in ids {
            let h = self.npc_info(0, *id, step, opts)?;
            if h.valid {
                order.push((h.script == "-", *id));
            }
        }
        order.sort();
        let mut eyes = String::new();
        for (plain, id) in &order {
            let id = &id;
            if taken >= 3 && *plain {
                break;
            }
            let h = self.npc_info(0, **id, step, opts)?;
            let Some(at) = h.at.filter(|_| h.valid) else {
                continue;
            };
            taken += 1;
            let c = self.npc_info(1, **id, step, opts)?;
            let gap = match (h.eyes, c.eyes) {
                (Some(a), Some(b)) => format!(
                    "{:.1}",
                    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
                ),
                _ => "-".to_string(),
            };
            eyes.push_str(&format!(
                "{id} host script {} eyes {:?}; client plays {} eyes {:?}; {gap} units apart\n",
                h.script, h.eyes, c.seq, c.eyes
            ));
            // 80 units in front of where it faces, looking back at it.
            let yaw = at.ang[1].to_radians();
            let eye = [
                at.pos[0] + 80.0 * yaw.cos(),
                at.pos[1] + 80.0 * yaw.sin(),
                at.pos[2],
            ];
            let back = at.ang[1] + 180.0;
            for (i, who) in [(0usize, "host"), (1usize, "client")] {
                self.players[i].app.command(&format!(
                    "{} {:.1} {:.1} {:.1};setang 15 {back:.1} 0",
                    opts.setpos, eye[0], eye[1], eye[2]
                ));
                self.run(step, Duration::from_millis(1500))?;
                let name = format!("hlamp_shot_{id}_{who}");
                self.players[i]
                    .app
                    .command(&format!("jpeg_screenshot {name}"));
                let until = Instant::now() + Duration::from_secs(5);
                let found = loop {
                    self.run(step, Duration::from_millis(250))?;
                    let f = find(from, &name, 4);
                    if f.is_some() || Instant::now() >= until {
                        break f;
                    }
                };
                if let Some(p) = found {
                    let ext = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("jpg")
                        .to_string();
                    let dest = to.join(format!("{}-{who}.{ext}", **id));
                    if std::fs::copy(&p, &dest).is_ok() {
                        let _ = std::fs::remove_file(&p);
                        saved += 1;
                    }
                }
            }
        }
        let _ = std::fs::write(to.join("eyes.txt"), eyes);
        Ok(saved)
    }

    /// The props step (HM-31): see [`Options::props`].
    fn check_props(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "props";
        // Both games set the rest's exact numbers and must end the same
        // (`hlamp_winfo` prints two decimals). A rest taken while a prop
        // still crept may relax a little in both games alike: within a unit
        // (or degree) of it is fine.
        const SAME: f32 = SAME_REST;
        const NEAR: f32 = 1.0;
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        let me = self.players[1]
            .app
            .slot()
            .ok_or_else(|| fail(step, "the client has no slot"))?;
        // Where the client player stands now (the step before may have just
        // moved it: its newest pose first).
        self.run(step, Duration::from_millis(1000))?;
        let start = self.players[1]
            .pose
            .ok_or_else(|| fail(step, "no pose from the client game"))?
            .pose
            .head
            .pos;
        let epoch = |r: &Rig, id: u32| r.players[0].app.world().state_of(id).epoch;
        let mut said = Vec::new();

        // Props both games have at the same place, nobody holding them.
        let list = self.players[0].app.world().list().to_vec();
        let mut props: Vec<Candidate> = Vec::new();
        for l in list.iter().filter(|l| l.class == "prop_physics").take(90) {
            let h = self.prop_info(0, l.id, step, opts)?;
            let c = self.prop_info(1, l.id, step, opts)?;
            if let (true, true, Some(a), Some(b)) = (h.valid, c.valid, h.at, c.at) {
                if apart(&a, &b) < 1.0 && h.mode == "mine" && c.mode == "host" {
                    props.push((l.id, a.pos, h.hp));
                }
            }
        }
        // Nearest first: some maps keep props in rooms a player can't reach,
        // where setpos doesn't take.
        let from_start = |p: &[f32; 3]| (p[0] - start[0]).powi(2) + (p[1] - start[1]).powi(2);
        props.sort_by(|a, b| from_start(&a.1).total_cmp(&from_start(&b.1)));
        if props.len() < 24 {
            return Err(fail(
                step,
                format!(
                    "only {} props both games have at the same place (24 needed)",
                    props.len()
                ),
            ));
        }
        let places: Vec<[f32; 3]> = props.iter().map(|p| p.1).collect();
        let flat =
            |a: &[f32; 3], b: &[f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        let mut used = std::collections::BTreeSet::new();
        let mut pick = |props: &[Candidate], ok: &dyn Fn(&Candidate) -> bool| {
            let p = props
                .iter()
                .find(|p| !used.contains(&p.0) && ok(p))
                .copied();
            if let Some(p) = p {
                used.insert(p.0);
            }
            p
        };

        // 1. The client's player picks a prop up and throws it.
        // Breakables are kept for step 5: thrown, one may break on landing.
        let whole = |p: &Candidate| !p.2.is_some_and(|h| h > 0);
        let (a, a_at, _) = pick(&props, &whole).ok_or_else(|| fail(step, "no unbreakable prop"))?;
        self.put_client_near(step, &a_at, opts)?;
        let e0 = epoch(self, a);
        self.players[1].app.command(&format!("hlamp_wgrab {a}"));
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the host never gave prop {a} to the client: {:?}",
                    r.players[0].app.world().state_of(a)
                )
            },
            &|r| r.players[0].app.world().state_of(a).owner == me,
        )?;
        let host_written = self.players[0].app.world_stats().prop_written;
        // The player steps away first: a player's body is solid only in its
        // own game, so a prop resting against it would rest differently in
        // the other (see docs/research/puzzles-and-physics.md).
        let away = self.step_away(step, &a_at, &places, opts)?;
        self.players[1]
            .app
            .command(&format!("hlamp_wthrow {a} 0 250 220"));
        let r = self.rested(&[(a, e0)], step, opts)?.remove(0);
        let flew = r.flew(&a_at);
        let followed = self.players[0].app.world_stats().prop_written - host_written;
        if r.same > SAME || r.off > NEAR || flew < 8.0 || followed == 0 {
            return Err(fail(
                step,
                format!(
                    "prop {a} thrown by the client: {flew:.1} units, the host's game played back {followed} samples; the games {:.2} apart, {:.2} from the rest",
                    r.same, r.off
                ),
            ));
        }
        said.push(format!(
            "prop {a} thrown in the client's game flew {flew:.0} units (the host's game followed with {followed} samples) and rests the same in both ({:.2} apart, {:.2} from the rest)",
            r.same, r.off
        ));

        // 2. A prop knocked in the host's game.
        let (b, b_at, _) = pick(&props, &|p| flat(&p.1, &away) > 300.0 && whole(p))
            .ok_or_else(|| fail(step, "no prop far from the client"))?;
        let e0 = epoch(self, b);
        let client_written = self.players[1].app.world_stats().prop_written;
        self.players[0]
            .app
            .command(&format!("hlamp_wpush {b} 0 180 260"));
        let r = self.rested(&[(b, e0)], step, opts)?.remove(0);
        let flew = r.flew(&b_at);
        let followed = self.players[1].app.world_stats().prop_written - client_written;
        if r.same > SAME || r.off > NEAR || followed == 0 {
            return Err(fail(
                step,
                format!(
                    "prop {b} knocked in the host's game: {flew:.1} units, the client's game played back {followed} samples; the games {:.2} apart, {:.2} from the rest",
                    r.same, r.off
                ),
            ));
        }
        said.push(format!(
            "prop {b} knocked in the host's game flew {flew:.0} units (the client's game followed with {followed} samples) and rests the same in both ({:.2} apart, {:.2} from the rest)",
            r.same, r.off
        ));

        // 3. Both games pick up one prop at the same moment.
        let (g, g_at, _) = pick(&props, &whole).ok_or_else(|| fail(step, "no unbreakable prop"))?;
        self.put_client_near(step, &g_at, opts)?;
        let lost0 = self.players[0].app.world_stats().lost_claims
            + self.players[1].app.world_stats().lost_claims;
        let e0 = epoch(self, g);
        let grab = format!("hlamp_wgrab {g}");
        self.players[0].app.command(&grab);
        self.players[1].app.command(&grab);
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "prop {g} picked up in both games: host's world {:?}, lost claims {} (host) and {} (client)",
                    r.players[0].app.world().state_of(g),
                    r.players[0].app.world_stats().lost_claims,
                    r.players[1].app.world_stats().lost_claims
                )
            },
            &|r| {
                r.players[0].app.world_stats().lost_claims + r.players[1].app.world_stats().lost_claims
                    == lost0 + 1
                    && r.players[0].app.world().state_of(g).owner != hlamp_net::world::NO_OWNER
            },
        )?;
        self.run(step, Duration::from_millis(500))?;
        let owner = self.players[0].app.world().state_of(g).owner;
        let (win, lose) = if owner == 0 { (0, 1) } else { (1, 0) };
        let wi = self.prop_info(win, g, step, opts)?;
        let li = self.prop_info(lose, g, step, opts)?;
        if wi.mode != "mine" || li.mode != "player" || !li.frozen {
            return Err(fail(
                step,
                format!(
                    "prop {g} after both picked it up: the {} has it {} and the {} {} (frozen {})",
                    self.players[win].label, wi.mode, self.players[lose].label, li.mode, li.frozen
                ),
            ));
        }
        let away = self.step_away(step, &g_at, &places, opts)?;
        self.players[win]
            .app
            .command(&format!("hlamp_wthrow {g} 0 0 0"));
        let r = self.rested(&[(g, e0)], step, opts)?.remove(0);
        if r.same > SAME || r.off > NEAR {
            return Err(fail(
                step,
                format!(
                    "prop {g} picked up by both: the games {:.2} apart, {:.2} from the rest",
                    r.same, r.off
                ),
            ));
        }
        said.push(format!(
            "prop {g} picked up in both games at once: the {} kept it, the other dropped it and followed; it rests the same in both ({:.2} apart)",
            self.players[win].label, r.same
        ));

        // 4. 20 props knocked at once in the host's game.
        let mut many = Vec::new();
        while many.len() < 20 {
            match pick(&props, &|p| flat(&p.1, &away) > 300.0 && whole(p)) {
                Some(p) => many.push(p.0),
                None => break,
            }
        }
        if many.len() < 20 {
            return Err(fail(
                step,
                format!("only {} props far from the client", many.len()),
            ));
        }
        let before: Vec<u16> = many.iter().map(|id| epoch(self, *id)).collect();
        let cmds: Vec<String> = many
            .iter()
            .enumerate()
            .map(|(k, id)| {
                format!(
                    "hlamp_wpush {id} {} {} 220",
                    (k as i32 % 5 - 2) * 40,
                    (k as i32 / 5 - 2) * 40
                )
            })
            .collect();
        self.players[0].app.command(&cmds.join(";"));
        let pairs: Vec<(u32, u16)> = many.iter().copied().zip(before.iter().copied()).collect();
        let all = self.rested(&pairs, step, opts)?;
        let (mut worst, mut far_off) = (0.0f32, Vec::new());
        for (id, r) in many.iter().zip(&all) {
            worst = worst.max(r.same);
            if r.same > SAME || r.off > NEAR {
                far_off.push(format!("{id}: {:.2} apart ({})", r.same, r.how));
            }
        }
        if !far_off.is_empty() {
            return Err(fail(
                step,
                format!("20 props knocked at once: {}", far_off.join("; ")),
            ));
        }
        said.push(format!(
            "20 props knocked at once in the host's game all rest the same in both games (at most {worst:.2} apart)"
        ));

        // 5. A breakable the client's player breaks.
        let breakables: Vec<(u32, [f32; 3])> = props
            .iter()
            .filter(|p| !used.contains(&p.0) && p.2.is_some_and(|h| h > 0))
            .map(|p| (p.0, p.1))
            .collect();
        let mut broke = None;
        for (id, at) in breakables.into_iter().take(3) {
            if self.put_client_near(step, &at, opts).is_ok() {
                broke = Some(id);
                break;
            }
        }
        match broke {
            Some(id) => {
                self.players[1]
                    .app
                    .command(&format!("hlamp_wbreak {id} player"));
                self.until(
                    step,
                    opts.reply,
                    &|r| {
                        format!(
                            "prop {id} broken in the client's game: the host's world has {:?}",
                            r.players[0].app.world().state_of(id)
                        )
                    },
                    &|r| {
                        let s = r.players[0].app.world().state_of(id);
                        s.has(flags::BROKEN) || s.has(flags::REMOVED)
                    },
                )?;
                self.run(step, Duration::from_millis(800))?;
                let h = self.prop_info(0, id, step, opts)?;
                if h.valid {
                    return Err(fail(
                        step,
                        format!("prop {id} broken in the client's game still stands in the host's"),
                    ));
                }
                said.push(format!(
                    "prop {id} broken by the client's player broke in the host's game"
                ));
            }
            None => said.push("no breakable prop among those checked".to_string()),
        }
        // Back where it stood (the steps after want it standing still on
        // the floor, not by a prop).
        self.put_client(step, [away[0], away[1], away[2] - EYE_HEIGHT + LIFT], opts)?;
        Ok(format!("props: {}", said.join("; ")))
    }

    /// Puts the client player next to `p` where it stays: 40 units to one
    /// side, then 1.5 s later its head must not have dropped more than 128
    /// units (a side over a ledge, or in a wall, drops it out of the map),
    /// trying each side in turn (HM-33).
    /// With `avoid`, the sides farthest from it come first (a wheel's
    /// roller door: our player's body is solid in its own game and stops
    /// the door it stands under).
    fn put_client_firm(
        &mut self,
        step: &'static str,
        p: &[f32; 3],
        avoid: Option<[f32; 3]>,
        opts: &Options,
    ) -> Result<(), Failure> {
        let mut last = None;
        let mut sides = vec![
            (40.0f32, 0.0f32),
            (-40.0, 0.0),
            (0.0, 40.0),
            (0.0, -40.0),
            (56.0, 56.0),
            (-56.0, -56.0),
        ];
        if let Some(a) = avoid {
            let d = |(dx, dy): &(f32, f32)| (p[0] + dx - a[0]).powi(2) + (p[1] + dy - a[1]).powi(2);
            sides.sort_by(|x, y| d(y).total_cmp(&d(x)));
        }
        for (dx, dy) in sides {
            let at = [p[0] + dx, p[1] + dy, p[2] + LIFT];
            match self.put_client(step, at, opts) {
                Ok(()) => {
                    self.run(step, Duration::from_millis(1500))?;
                    let z = self.players[1]
                        .pose
                        .map(|q| q.pose.head.pos[2])
                        .unwrap_or(f32::MIN);
                    if z >= at[2] + EYE_HEIGHT - 128.0 {
                        return Ok(());
                    }
                    last = Some(fail(
                        step,
                        format!("the client player fell from {at:?} (head at z {z:.0})"),
                    ));
                }
                Err(f) => last = Some(f),
            }
        }
        Err(last.expect("tried every side"))
    }

    /// Answers `hlamp_wnamed <name>` from game `i` (HM-33).
    fn named(
        &mut self,
        i: usize,
        name: &str,
        step: &'static str,
        timeout: Duration,
    ) -> Result<protocol::Tagged, Failure> {
        self.ask(
            i,
            &format!("hlamp_wnamed {name}"),
            "WNAMED",
            None,
            step,
            timeout,
        )
    }

    /// Waits until game `i`'s addon says `want` of puzzle `id`.
    fn until_puzzle(
        &mut self,
        i: usize,
        id: u32,
        what: &str,
        want: &dyn Fn(&protocol::Tagged) -> bool,
        step: &'static str,
        timeout: Duration,
    ) -> Result<protocol::Tagged, Failure> {
        let end = Instant::now() + timeout;
        loop {
            let t = self.winfo_all(i, id, step, timeout)?;
            if want(&t) {
                return Ok(t);
            }
            if Instant::now() >= end {
                return Err(fail(
                    step,
                    format!(
                        "the {}'s puzzle {id} never showed {what}: {}",
                        self.players[i].label,
                        t.fields
                            .iter()
                            .map(|(k, v)| format!("{k}={v}"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    ),
                ));
            }
            self.run(step, Duration::from_millis(300))?;
        }
    }

    /// The puzzles step (HM-33): every puzzle of the map both games share
    /// is solved in the solver's game (its steps fired by console: no hands
    /// without VR) and must be solved in the other, with what it opens the
    /// same in both. A client's solve must be one request, applied once.
    fn check_puzzles(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "puzzles";
        let solver = opts.puzzles.unwrap_or(Solver::Client);
        let (s, o) = match solver {
            Solver::Client => (1usize, 0usize),
            Solver::Host => (0, 1),
        };
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        let stats = |r: &Rig| {
            (
                r.players[1].app.world_stats(),
                r.players[0].app.world_stats(),
            )
        };
        let state = |r: &Rig, id: u32| {
            r.players[0]
                .app
                .world()
                .get(id)
                .map(|e| e.state.clone())
                .unwrap_or_default()
        };
        let list = self.players[0].app.world().list().to_vec();
        if s == 1 {
            // The client player is put next to each puzzle, some by
            // barnacles or drops: it must not die there (no POSE then).
            self.players[1].app.command("sv_cheats 1;god");
        }

        // What the puzzles open, before.
        let mut effects = Vec::new();
        for (name, eff) in PUZZLE_EFFECTS {
            let h = self.named(0, name, step, opts.reply)?;
            if h.get("valid") == Some("1") {
                effects.push((*name, *eff, h.get("at").unwrap_or("none").to_string()));
            }
        }

        // The puzzles both games share (a crafting station's plug is per
        // player: neither game shares it).
        let mut puzzles = Vec::new();
        let mut own = 0;
        for l in list
            .iter()
            .filter(|l| hlamp_check::world::puzzle_kind(&l.class).is_some())
        {
            let h = self.winfo_all(0, l.id, step, opts.reply)?;
            let c = self.winfo_all(1, l.id, step, opts.reply)?;
            if h.get("valid") != Some("1") || c.get("valid") != Some("1") {
                continue;
            }
            match (h.get("puz"), c.get("puz")) {
                (Some(a), Some(b)) if a != "-" && a == b => {
                    puzzles.push((l.clone(), a.to_string()))
                }
                (Some("-"), Some("-")) => own += 1,
                (a, b) => {
                    return Err(fail(
                        step,
                        format!(
                            "{} {} is puzzle {a:?} on the host, {b:?} on the client",
                            l.class, l.name
                        ),
                    ))
                }
            }
        }
        let rank = |k: &str| match k {
            "hack" => 0,
            "console" => 1,
            "path" => 2,
            _ => 3,
        };
        puzzles.sort_by(|a, b| (rank(&a.1), &a.0.name).cmp(&(rank(&b.1), &b.0.name)));
        let port = list
            .iter()
            // The port's own plug: where a player stands to open the wire
            // puzzle (setpos at the port itself drops the player out of
            // the map).
            .find(|l| l.name == "toner_port_plug")
            .and_then(|l| self.players[0].app.world().place_of(l.id));

        let mut solved = Vec::new();
        let mut trace: Vec<String> = Vec::new();
        for (l, kind) in &puzzles {
            // Wheels are driven; other handles (train doors, the bell) only
            // compared at the end.
            if kind == "handle" && !l.name.contains("wheel") {
                continue;
            }
            let place = self.players[0]
                .app
                .world()
                .place_of(l.id)
                .unwrap_or([0.0; 3]);
            if s == 1 {
                let near = if kind == "path" {
                    port.unwrap_or(place)
                } else {
                    place
                };
                let mut avoid = None;
                if kind == "handle" {
                    for (name, eff, _) in &effects {
                        if matches!(eff, Effect::Moves) && name.contains("verticaldoor") {
                            let t = self.named(0, name, step, opts.reply)?;
                            avoid = protocol::parse_transform(t.get("at").unwrap_or("none"))
                                .ok()
                                .flatten()
                                .map(|t| t.pos);
                        }
                    }
                }
                self.put_client_firm(step, &near, avoid, opts)?;
            }
            let before = stats(self);
            let id = l.id;
            let ver0 = self.players[0].app.world().get(id).map_or(0, |e| e.ver);
            let fire = |r: &mut Rig, cmd: String| r.players[s].app.command(&cmd);
            let done: String = match kind.as_str() {
                "path" => {
                    fire(self, format!("hlamp_wtest {id} OnPowerOn player"));
                    self.until(
                        step,
                        opts.reply,
                        &|r| {
                            format!(
                                "the host never had wire path {} powered: {:?}",
                                l.name,
                                state(r, id)
                            )
                        },
                        &|r| state(r, id).has(flags::ON),
                    )?;
                    self.until_puzzle(
                        o,
                        id,
                        "power",
                        &|t| t.get("on") == Some("1"),
                        step,
                        opts.reply,
                    )?;
                    "powered".into()
                }
                "handle" => {
                    fire(self, format!("hlamp_wturn {id} 0.5 player"));
                    self.until(
                        step,
                        opts.reply,
                        &|r| {
                            format!(
                                "the host's wheel {} never turned half way: {:?}",
                                l.name,
                                state(r, id)
                            )
                        },
                        &|r| state(r, id).count.abs_diff(500) <= 10,
                    )?;
                    let t = self.until_puzzle(
                        o,
                        id,
                        "a half turn",
                        &|t| {
                            t.get("prog")
                                .and_then(|p| p.parse::<u32>().ok())
                                .is_some_and(|p| p.abs_diff(500) <= 10)
                        },
                        step,
                        opts.reply,
                    )?;
                    // Watched: what the wheel drives is at the same place
                    // half way.
                    self.run(step, Duration::from_secs(3))?;
                    let mut half = String::new();
                    for (name, eff, _) in &effects {
                        if matches!(eff, Effect::Moves) && name.contains("verticaldoor") {
                            let a = self.named(0, name, step, opts.reply)?;
                            let b = self.named(1, name, step, opts.reply)?;
                            let za = protocol::parse_transform(a.get("at").unwrap_or("none"))
                                .ok()
                                .flatten();
                            let zb = protocol::parse_transform(b.get("at").unwrap_or("none"))
                                .ok()
                                .flatten();
                            if let (Some(za), Some(zb)) = (za, zb) {
                                half = format!(
                                    ", {name} half way at z {:.1} (host) and {:.1} (client)",
                                    za.pos[2], zb.pos[2]
                                );
                            }
                        }
                    }
                    let _ = t;
                    trace.push(half.clone());
                    for v in ["0.95", "1"] {
                        fire(self, format!("hlamp_wturn {id} {v} player"));
                        self.run(step, Duration::from_millis(400))?;
                        for (name, eff, _) in &effects {
                            if matches!(eff, Effect::Moves) && name.contains("verticaldoor") {
                                let b = self.named(s, name, step, opts.reply)?;
                                trace.push(format!("after {v}: solver's {:?}", b.get("at")));
                            }
                        }
                    }
                    fire(self, format!("hlamp_wtest {id} OnCompletionA player"));
                    for k in 0..4 {
                        self.run(step, Duration::from_millis(500))?;
                        for (name, eff, _) in &effects {
                            if matches!(eff, Effect::Moves) && name.contains("verticaldoor") {
                                let a = self.named(0, name, step, opts.reply)?;
                                let b = self.named(1, name, step, opts.reply)?;
                                trace.push(format!(
                                    "{k}: host {:?} client {:?}",
                                    a.get("at"),
                                    b.get("at")
                                ));
                            }
                        }
                    }
                    self.until(
                        step,
                        opts.reply,
                        &|r| {
                            format!(
                                "the host's wheel {} was never done: {:?}",
                                l.name,
                                state(r, id)
                            )
                        },
                        &|r| state(r, id).has(flags::SOLVED),
                    )?;
                    self.until_puzzle(
                        o,
                        id,
                        "done",
                        &|t| t.get("solved") == Some("1"),
                        step,
                        opts.reply,
                    )?;
                    format!("turned half way (watched in the other game){half}, then all the way")
                }
                _ => {
                    let out = if kind == "console" {
                        "OnCompleted"
                    } else {
                        "OnHackSuccess"
                    };
                    fire(self, format!("hlamp_wtest {id} {out} player"));
                    self.until(
                        step,
                        opts.reply,
                        &|r| {
                            format!(
                                "the host never had {} {} solved: {:?}",
                                l.class,
                                l.name,
                                state(r, id)
                            )
                        },
                        &|r| state(r, id).has(flags::SOLVED),
                    )?;
                    self.until_puzzle(
                        o,
                        id,
                        "solved",
                        &|t| t.get("solved") == Some("1"),
                        step,
                        opts.reply,
                    )?;
                    "solved".into()
                }
            };
            self.run(step, Duration::from_secs(1))?;
            let after = stats(self);
            let req = after.0.requests - before.0.requests;
            // The host's state of it changed once per step: a solve once, a
            // wheel's turn a few times (each look while it turned) and done.
            let changes = self.players[0].app.world().get(id).map_or(0, |e| e.ver) - ver0;
            let want = if kind == "handle" { 2..=8 } else { 1..=1 };
            if !want.contains(&changes) || (s == 1 && req == 0) {
                return Err(fail(
                    step,
                    format!(
                        "{} {} solved in the {}'s game changed the host's state {changes} time(s) (want {want:?}); the client sent {req} request(s)",
                        l.class, l.name, self.players[s].label
                    ),
                ));
            }
            let mut note = format!(", {changes} change(s) of the host's state");
            if s == 1 {
                note.push_str(&format!(" from {req} client request(s)"));
            }
            if kind == "hack" {
                let t = self.winfo_all(o, id, step, opts.reply)?;
                note.push_str(&format!(
                    ", the plug's trigger {} in the {}",
                    if t.get("stopped") == Some("1") {
                        "removed"
                    } else {
                        "not found"
                    },
                    self.players[o].label
                ));
            }
            solved.push(format!("{kind} {} {done}{note}", l.name));
        }

        // The winch panel: its two right buttons, pressed in the solver's game.
        let mut pressed = Vec::new();
        for name in WINCH_SOLUTION {
            if let Some(l) = list.iter().find(|l| l.name == *name) {
                if s == 1 {
                    let place = self.players[0]
                        .app
                        .world()
                        .place_of(l.id)
                        .unwrap_or([0.0; 3]);
                    self.put_client_firm(step, &place, None, opts)?;
                }
                let id = l.id;
                self.players[s]
                    .app
                    .command(&format!("hlamp_wtest {id} OnIn player"));
                self.until(
                    step,
                    opts.reply,
                    &|r| {
                        format!(
                            "the host never counted the press of {name}: {:?}",
                            state(r, id)
                        )
                    },
                    &|r| state(r, id).count >= 1,
                )?;
                pressed.push(l.clone());
                self.run(step, Duration::from_secs(1))?;
            }
        }
        if !pressed.is_empty() {
            self.run(step, Duration::from_secs(3))?;
            for l in list
                .iter()
                .filter(|l| l.name.starts_with("8271_winch_buttons"))
            {
                let c = self.winfo_all(1, l.id, step, opts.reply)?;
                let host_count = state(self, l.id).count;
                if c.get("count") != Some(&host_count.to_string()) {
                    return Err(fail(
                        step,
                        format!(
                            "winch button {} counts {host_count} on the host, {:?} on the client",
                            l.name,
                            c.get("count")
                        ),
                    ));
                }
            }
            solved.push(format!(
                "winch panel: {} pressed, every button's count the same in both games",
                pressed
                    .iter()
                    .map(|l| l.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" and ")
            ));
        }
        if solved.is_empty() {
            return Err(fail(
                step,
                format!("{} has no puzzle both games share", opts.map),
            ));
        }

        // Every shared puzzle ends the same in both games.
        self.run(step, Duration::from_secs(4))?;
        for (l, _) in &puzzles {
            let h = self.winfo_all(0, l.id, step, opts.reply)?;
            let c = self.winfo_all(1, l.id, step, opts.reply)?;
            let prog = |t: &protocol::Tagged| {
                t.get("prog")
                    .and_then(|p| p.parse::<u32>().ok())
                    .unwrap_or(0)
            };
            if h.get("solved") != c.get("solved")
                || h.get("on") != c.get("on")
                || prog(&h).abs_diff(prog(&c)) > 10
            {
                return Err(fail(
                    step,
                    format!(
                        "{} {} differs: host solved {:?} on {:?} turn {}, client solved {:?} on {:?} turn {}",
                        l.class, l.name, h.get("solved"), h.get("on"), prog(&h), c.get("solved"), c.get("on"), prog(&c)
                    ),
                ));
            }
        }

        // What they open is open in both.
        let mut opened = Vec::new();
        for (name, eff, at0) in &effects {
            let h = self.named(0, name, step, opts.reply)?;
            let c = self.named(1, name, step, opts.reply)?;
            let pos = |t: &protocol::Tagged| {
                protocol::parse_transform(t.get("at").unwrap_or("none"))
                    .ok()
                    .flatten()
            };
            let ok = match eff {
                Effect::Gone => h.get("valid") == Some("0") && c.get("valid") == Some("0"),
                Effect::Plays(what) => {
                    let (a, b) = (h.get("seq").unwrap_or("-"), c.get("seq").unwrap_or("-"));
                    a.contains(what) && b.contains(what)
                }
                Effect::Moves => {
                    let before = protocol::parse_transform(at0).ok().flatten();
                    match (before, pos(&h), pos(&c)) {
                        (Some(b0), Some(a), Some(b)) => apart(&b0, &a) > 4.0 && apart(&a, &b) < 2.0,
                        _ => false,
                    }
                }
            };
            if !ok {
                let wheels: Vec<String> = puzzles
                    .iter()
                    .filter(|(l, _)| l.name.contains("wheel"))
                    .map(|(l, _)| l.id)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .map(|id| {
                        let t = self.winfo_all(1, id, step, opts.reply);
                        format!(
                            "client wheel {id}: {:?}",
                            t.ok().map(|t| (
                                t.get("prog").map(str::to_string),
                                t.get("turns").map(str::to_string)
                            ))
                        )
                    })
                    .collect();
                return Err(fail(
                    step,
                    format!(
                        "{name} isn't opened the same in both games ({}; trace {trace:?}): before {at0}; host valid {:?} at {:?} playing {:?}; client valid {:?} at {:?} playing {:?}",
                        wheels.join(", "), h.get("valid"), h.get("at"), h.get("seq"), c.get("valid"), c.get("at"), c.get("seq")
                    ),
                ));
            }
            opened.push(match eff {
                Effect::Gone => format!("{name} gone"),
                Effect::Plays(_) => format!("{name} playing {}", h.get("seq").unwrap_or("-")),
                Effect::Moves => format!("{name} moved, the same place in both"),
            });
        }
        let by = match solver {
            Solver::Client => "client",
            Solver::Host => "host",
        };
        // The client player stays where it last stood (setpos back to
        // where it started can land in a teleport trigger there).
        self.until_still(step, opts.reply)?;
        let after = stats(self);
        Ok(format!(
            "puzzles solved in the {by}'s game: {}; {} shared puzzles end the same in both games ({own} per player); opened in both: {}; client drift {}, host refused {}",
            solved.join("; "),
            puzzles.len(),
            if opened.is_empty() { "-".to_string() } else { opened.join(", ") },
            after.0.drift,
            after.1.refused
        ))
    }

    /// The doors step (HM-30): see [`Options::doors`].
    fn check_doors(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "doors";
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        let stats = |r: &Rig| {
            (
                r.players[1].app.world_stats(),
                r.players[0].app.world_stats(),
            )
        };
        let state = |r: &Rig, id: u32| {
            r.players[0]
                .app
                .world()
                .get(id)
                .map(|e| (e.ver, e.state.clone()))
                .unwrap_or_default()
        };
        let list = self.players[0].app.world().list().to_vec();
        let start_at = self.players[1]
            .pose
            .ok_or_else(|| fail(step, "no pose from the client game"))?
            .pose
            .head
            .pos;
        let mut said = Vec::new();

        // Entities of a kind both games have.
        let both = |r: &mut Rig, pick: &dyn Fn(&hlamp_net::Listed) -> bool, n: usize| {
            let mut out = Vec::new();
            for l in list.iter().filter(|l| pick(l)) {
                let h = r.winfo_all(0, l.id, step, opts.reply)?;
                let c = r.winfo_all(1, l.id, step, opts.reply)?;
                if h.get("valid") == Some("1") && c.get("valid") == Some("1") {
                    out.push(l.clone());
                    if out.len() >= n {
                        break;
                    }
                }
            }
            Ok::<_, Failure>(out)
        };
        let buttons = both(
            self,
            &|l| hlamp_check::world::press_output(&l.class).is_some(),
            2,
        )?;
        if buttons.len() < 2 {
            return Err(fail(
                step,
                format!(
                    "{} map has fewer than two buttons both games have",
                    opts.map
                ),
            ));
        }

        // 1. The client's player presses a button: one press, everywhere.
        let (b1, b2) = (buttons[0].clone(), buttons[1].clone());
        let press = hlamp_check::world::press_output(&b1.class).unwrap();
        let at = self.players[0]
            .app
            .world()
            .place_of(b1.id)
            .unwrap_or([0.0; 3]);
        self.put_client(step, [at[0] + 40.0, at[1], at[2] - 40.0], opts)?;
        let before = stats(self);
        self.players[1]
            .app
            .command(&format!("hlamp_wtest {} {press} player", b1.id));
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the host never counted the client's press: client {:?}, host {:?}",
                    stats(r).0,
                    stats(r).1
                )
            },
            &|r| state(r, b1.id).1.count >= 1,
        )?;
        self.run(step, Duration::from_secs(2))?;
        let after = stats(self);
        let c = self.winfo_all(1, b1.id, step, opts.reply)?;
        let (ver, st) = state(self, b1.id);
        if st.count != 1 || c.get("count") != Some("1") || after.1.applied - before.1.applied != 1 {
            return Err(fail(
                step,
                format!(
                    "the client's press of {} {} was not one press: host count {} (version {ver}), client count {:?}, host applied {}",
                    b1.class, b1.name, st.count, c.get("count"), after.1.applied - before.1.applied
                ),
            ));
        }
        said.push(format!(
            "{} {} pressed by the client's player: 1 request, applied once, count 1 in both games",
            b1.class, b1.name
        ));

        // 2. Both players press another button at the same moment.
        let before = stats(self);
        for p in &mut self.players {
            p.inbox.clear();
        }
        let cmd = format!("hlamp_wtest {} {press} player", b2.id);
        self.players[0].app.command(&cmd);
        self.players[1].app.command(&cmd);
        self.until(
            step,
            opts.reply,
            &|r| {
                let w: Vec<&String> = r.players.iter().flat_map(|p| p.inbox.iter()).filter(|l| l.contains(" W") && !l.contains("WMOVE")).collect();
                format!("the host never counted a press of {}: client {:?}, host {:?}; world lines: {w:?}", b2.id, stats(r).0, stats(r).1)
            },
            &|r| state(r, b2.id).1.count >= 1 && stats(r).0.requests > before.0.requests,
        )?;
        self.run(step, Duration::from_secs(3))?;
        let after = stats(self);
        let c = self.winfo_all(1, b2.id, step, opts.reply)?;
        let st = state(self, b2.id).1;
        if st.count != 1 || c.get("count") != Some("1") {
            return Err(fail(
                step,
                format!(
                    "two presses at once of {} {} were not one: host count {}, client count {:?} (host applied {}, refused {})",
                    b2.class, b2.name, st.count, c.get("count"),
                    after.1.applied - before.1.applied, after.1.refused - before.1.refused
                ),
            ));
        }
        said.push(format!(
            "{} {} pressed in both games at once: count 1 in both (the host's app refused {} and its addon merged {} as the same press)",
            b2.class,
            b2.name,
            after.1.refused - before.1.refused,
            after.1.applied - before.1.applied
        ));

        // 3. The client's player opens a door with ent_fire.
        let doors: Vec<hlamp_net::Listed> = list
            .iter()
            .filter(|l| hlamp_check::world::is_door(&l.class) && !l.name.is_empty())
            .filter(|l| list.iter().filter(|o| o.name == l.name).count() == 1)
            .cloned()
            .collect();
        let mut opened = None;
        for d in doors.iter().take(4) {
            let h = self.winfo_all(0, d.id, step, opts.reply)?;
            let c = self.winfo_all(1, d.id, step, opts.reply)?;
            if h.get("valid") == Some("1")
                && c.get("valid") == Some("1")
                && h.get("door").is_some_and(|s| s.starts_with("closed"))
                && c.get("door").is_some_and(|s| s.starts_with("closed"))
            {
                opened = Some((d.clone(), c.get("opens").unwrap_or("0").to_string()));
                break;
            }
        }
        let (door, opens0) =
            opened.ok_or_else(|| fail(step, "no closed, named door both games have"))?;
        let at = self.players[0]
            .app
            .world()
            .place_of(door.id)
            .unwrap_or([0.0; 3]);
        self.put_client(step, [at[0] + 32.0, at[1] + 32.0, at[2]], opts)?;
        let before = stats(self);
        self.players[1]
            .app
            .command(&format!("ent_fire {} Open", door.name));
        self.until(
            step,
            Duration::from_secs(20),
            &|r| {
                format!(
                    "the host's door {} never opened: {:?}; client {:?}, host {:?}",
                    door.name,
                    state(r, door.id),
                    stats(r).0,
                    stats(r).1
                )
            },
            &|r| {
                let s = state(r, door.id).1;
                s.has(flags::OPEN) && !s.has(flags::MOVING) && s.rest.is_some()
            },
        )?;
        self.run(step, Duration::from_secs(3))?;
        let after = stats(self);
        let h = self.winfo_all(0, door.id, step, opts.reply)?;
        let c = self.winfo_all(1, door.id, step, opts.reply)?;
        let opens0: u32 = opens0.parse().unwrap_or(0);
        let opens1: u32 = c.get("opens").and_then(|o| o.parse().ok()).unwrap_or(0);
        let requests = after.0.requests - before.0.requests;
        let applied = after.1.applied - before.1.applied;
        if requests != 1 || applied != 1 {
            return Err(fail(
                step,
                format!("the door push was {requests} request(s), {applied} applied, not one"),
            ));
        }
        if opens1 != opens0 + 1 {
            return Err(fail(
                step,
                format!("the client's door {} opened {} times (its own Open, then the host's state should do nothing)", door.name, opens1 - opens0),
            ));
        }
        said.push(format!(
            "door {} opened by the client's player: 1 request, opened by the host's game, the client's door opened once (the host's open state did nothing to it)",
            door.name
        ));
        let _ = h;

        // 4. The client's player walks into a trigger.
        let triggers: Vec<hlamp_net::Listed> = list
            .iter()
            .filter(|l| l.class == "trigger_once")
            .cloned()
            .collect();
        let mut touched = None;
        for t in triggers.iter() {
            if touched.is_some() {
                break;
            }
            if self.players[0].app.world().get(t.id).is_some() {
                continue; // already fired
            }
            let c = self.winfo_all(1, t.id, step, opts.reply)?;
            if c.get("valid") != Some("1") {
                continue;
            }
            let p = self.players[0]
                .app
                .world()
                .place_of(t.id)
                .unwrap_or([0.0; 3]);
            let before = stats(self);
            self.put_client(step, [p[0], p[1], p[2] - 40.0], opts)?;
            let end = Instant::now() + Duration::from_secs(4);
            while Instant::now() < end {
                self.run(step, Duration::from_millis(200))?;
                if state(self, t.id).1.has(flags::FIRED) {
                    touched = Some((t.clone(), before));
                    break;
                }
            }
        }
        let (trig, before) =
            touched.ok_or_else(|| fail(step, "no trigger_once fired for the client's player"))?;
        self.run(step, Duration::from_secs(2))?;
        let after = stats(self);
        let c = self.winfo_all(1, trig.id, step, opts.reply)?;
        let (ver, st) = state(self, trig.id);
        let applied = after.1.applied - before.1.applied;
        if applied != 1 || c.get("valid") != Some("0") {
            return Err(fail(
                step,
                format!(
                    "the touch of {} was applied {applied} time(s); the client still has it: {}",
                    trig.name,
                    c.get("valid") == Some("1")
                ),
            ));
        }
        said.push(format!(
            "trigger_once {} ({}) touched by the client's player: 1 request applied, fired in the host's game and gone from both (state version {ver}, flags {})",
            if trig.name.is_empty() { "-" } else { &trig.name },
            trig.id,
            st.flags
        ));

        // 5. Every door and button ends the same in both games.
        let mut compared = 0;
        for l in list.iter().filter(|l| {
            hlamp_check::world::is_door(&l.class)
                || hlamp_check::world::press_output(&l.class).is_some()
        }) {
            let h = self.winfo_all(0, l.id, step, opts.reply)?;
            let c = self.winfo_all(1, l.id, step, opts.reply)?;
            if h.get("valid") != c.get("valid") {
                return Err(fail(
                    step,
                    format!("{} {} is in one game only", l.class, l.name),
                ));
            }
            if hlamp_check::world::is_door(&l.class) {
                let (hd, cd) = (h.get("door").unwrap_or("-"), c.get("door").unwrap_or("-"));
                let ang = |t: &protocol::Tagged| {
                    protocol::parse_transform(t.get("at").unwrap_or("none"))
                        .ok()
                        .flatten()
                };
                let off = match (ang(&h), ang(&c)) {
                    (Some(a), Some(b)) => (0..3)
                        .map(|k| {
                            let d = (a.ang[k] - b.ang[k]).rem_euclid(360.0);
                            d.min(360.0 - d)
                        })
                        .fold(0.0f32, f32::max),
                    _ => 0.0,
                };
                let same = hd.split('+').next() == cd.split('+').next();
                if !same || off > 3.0 {
                    return Err(fail(
                        step,
                        format!(
                            "door {} {} differs: host {hd} at {:?}, client {cd} at {:?}",
                            l.class,
                            l.name,
                            h.get("at"),
                            c.get("at")
                        ),
                    ));
                }
            } else {
                let host_count = state(self, l.id).1.count;
                if c.get("count") != Some(&host_count.to_string()) {
                    return Err(fail(
                        step,
                        format!(
                            "button {} counts {host_count} presses on the host, {:?} on the client",
                            l.name,
                            c.get("count")
                        ),
                    ));
                }
            }
            compared += 1;
        }
        said.push(format!(
            "{compared} doors and buttons end the same in both games"
        ));

        // Back where the client player started.
        self.players[1].app.command(&format!(
            "{} {:.2} {:.2} {:.2}",
            opts.setpos,
            start_at[0],
            start_at[1],
            start_at[2] - EYE_HEIGHT + LIFT
        ));
        self.run(step, Duration::from_millis(300))?;
        self.until_still(step, opts.reply)?;
        Ok(format!("doors: {}", said.join("; ")))
    }

    /// The world step: both games list and match the shared entities; an
    /// entity removed in the host's game goes from the client's, and nothing
    /// comes back.
    /// Sends `hlamp_winfo` for every id to game `i`, as many to a command
    /// line as fit, and returns each answer by id (HM-35).
    fn winfo_many(
        &mut self,
        i: usize,
        ids: &[u32],
        step: &'static str,
        timeout: Duration,
    ) -> Result<BTreeMap<u32, protocol::Tagged>, Failure> {
        Ok(self.winfo_in(&[i], ids, step, timeout)?.remove(0))
    }

    /// [`Rig::winfo_many`] in several games at once (HM-54: both games
    /// asked together, as many ids a command as fit, so a compare of 1,000
    /// entities takes a third of the time). One answer map per game.
    fn winfo_in(
        &mut self,
        games: &[usize],
        ids: &[u32],
        step: &'static str,
        timeout: Duration,
    ) -> Result<Vec<BTreeMap<u32, protocol::Tagged>>, Failure> {
        let mut out = vec![BTreeMap::new(); games.len()];
        for &i in games {
            self.players[i].inbox.clear();
        }
        // HM-212: up to WINFO_IN_FLIGHT commands out at once, not one
        // round trip through the console and a game frame per command.
        let mut asking = Asking::new(info_chunks(ids), games.len());
        while !asking.done() {
            for chunk in asking.send_more(Instant::now()) {
                let cmd: Vec<String> = chunk
                    .iter()
                    .map(|id| hlamp_check::world::info_command(*id))
                    .collect();
                let cmd = cmd.join(";");
                for &i in games {
                    if let Some(t) = self.players[i].app.playback_now() {
                        for id in chunk.iter() {
                            self.asked_at.insert((i, *id), t);
                        }
                    }
                    self.players[i].app.command(&cmd);
                }
            }
            self.once(step)?;
            for (k, &i) in games.iter().enumerate() {
                for line in std::mem::take(&mut self.players[i].inbox) {
                    let Some(t) = protocol::parse(&line) else {
                        continue;
                    };
                    if !t.is("WINFO") {
                        continue;
                    }
                    if let Some(id) = t.get("id").and_then(|v| v.parse::<u32>().ok()) {
                        if asking.answer(k, id) {
                            out[k].insert(id, t);
                        }
                    }
                }
            }
            if let Some((k, left)) = asking.overdue(Instant::now(), timeout) {
                return Err(fail(
                    step,
                    format!(
                        "no hlamp_winfo answer from the {} for {:?}",
                        self.players[games[k]].label, left
                    ),
                ));
            }
        }
        Ok(out)
    }

    /// The late-join step's first half (HM-35, [`Options::late`]): with only
    /// the host's game running, its player fires one-shot logic, opens a
    /// door, solves the crank wheel, knocks a prop to a new rest, breaks a
    /// breakable, kills an enemy and makes a zombie, each seen in the host's
    /// world.
    fn late_play(&mut self, opts: &Options) -> Result<LatePlay, Failure> {
        let step = "late: the host plays";
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the host's world is not ready: {:?}",
                    r.players[0].app.world_stats()
                )
            },
            &|r| r.players[0].app.world_stats().ready && r.players[0].pose.is_some(),
        )?;
        // HM-54: only the host's game is here, nobody to follow it: all of
        // this in game time, sped up.
        if opts.fast > 1.0 {
            self.speed(opts.fast);
        }
        self.wait_game(step, Duration::from_millis(1500))?;
        let list = self.players[0].app.world().list().to_vec();
        let state = |r: &Rig, id: u32| r.players[0].app.world().state_of(id);
        let named = |l: &hlamp_net::Listed| {
            if l.name.is_empty() {
                "-".to_string()
            } else {
                l.name.clone()
            }
        };
        let put_host = |r: &mut Rig, at: [f32; 3]| {
            r.players[0].app.command(&format!(
                "{} {:.2} {:.2} {:.2}",
                opts.setpos, at[0], at[1], at[2]
            ))
        };
        let start = self.players[0]
            .pose
            .map(|p| p.pose.head.pos)
            .expect("waited for it");
        let mut play = LatePlay::default();

        // 1. One-shot logic: the host's player walks into a trigger_once.
        for t in list.iter().filter(|l| l.class == "trigger_once").take(8) {
            if self.players[0].app.world().get(t.id).is_some() {
                continue; // already fired
            }
            let p = self.players[0]
                .app
                .world()
                .place_of(t.id)
                .unwrap_or([0.0; 3]);
            put_host(self, [p[0], p[1], p[2] - 40.0]);
            let end = Instant::now() + Duration::from_secs(4);
            while Instant::now() < end {
                self.run(step, Duration::from_millis(200))?;
                let s = state(self, t.id);
                if s.has(flags::FIRED) || s.has(flags::REMOVED) {
                    play.trigger = Some(t.id);
                    break;
                }
            }
            if play.trigger.is_some() {
                play.said.push(format!(
                    "trigger_once {} ({}) fired by the host's player",
                    named(t),
                    t.id
                ));
                break;
            }
        }
        if play.trigger.is_none() {
            play.said
                .push("no trigger_once fired for the host's player".into());
        }
        put_host(self, [start[0], start[1], start[2] - EYE_HEIGHT + LIFT]);
        self.wait_game(step, Duration::from_secs(1))?;

        // 2. A door opens.
        let doors: Vec<hlamp_net::Listed> = list
            .iter()
            .filter(|l| {
                l.class.starts_with("prop_door_rotating") || l.class.starts_with("func_door")
            })
            .cloned()
            .collect();
        for d in doors.iter().take(12) {
            let h = self.winfo_all(0, d.id, step, opts.reply)?;
            if h.get("valid") != Some("1") || h.get("door") != Some("closed") {
                continue;
            }
            self.players[0].app.command(&hlamp_check::world::do_command(
                d.id,
                &hlamp_net::Action::Event("OnOpen".into()),
                None,
            ));
            let id = d.id;
            let opened = self.until(step, opts.reply, &|_| String::new(), &|r| {
                let s = state(r, id);
                s.has(flags::OPEN) && !s.has(flags::MOVING)
            });
            if opened.is_ok() {
                play.door = Some(id);
                play.said
                    .push(format!("{} {} ({id}) opened", d.class, named(d)));
                break;
            }
        }
        if play.door.is_none() {
            return Err(fail(step, "no closed door the host's game could open"));
        }

        // 3. A puzzle: the crank wheel turned all the way.
        let wheel = list
            .iter()
            .find(|l| l.class == "prop_animinteractable" && l.name.contains("interactive_wheel"))
            .cloned()
            .ok_or_else(|| fail(step, "no crank wheel in this map (use --map a2_pistol)"))?;
        let id = wheel.id;
        self.players[0]
            .app
            .command(&format!("hlamp_wturn {id} 0.5 player"));
        self.until(
            step,
            opts.reply,
            &|r| format!("the host's wheel never turned half way: {:?}", state(r, id)),
            &|r| state(r, id).count.abs_diff(500) <= 10,
        )?;
        self.wait_game(step, Duration::from_secs(2))?;
        for v in ["0.95", "1"] {
            self.players[0]
                .app
                .command(&format!("hlamp_wturn {id} {v} player"));
            self.wait_game(step, Duration::from_millis(400))?;
        }
        self.players[0]
            .app
            .command(&format!("hlamp_wtest {id} OnCompletionA player"));
        self.until(
            step,
            opts.reply,
            &|r| format!("the host's wheel was never done: {:?}", state(r, id)),
            &|r| state(r, id).has(flags::SOLVED),
        )?;
        play.wheel = Some(id);
        play.said
            .push(format!("the crank wheel {} ({id}) solved", wheel.name));

        // 4. Props: one knocked to a new rest, one breakable broken.
        let props: Vec<u32> = list
            .iter()
            .filter(|l| l.class.starts_with("prop_physics"))
            .map(|l| l.id)
            .collect();
        let info = self.winfo_many(0, &props, step, opts.reply)?;
        let hp = |id: &u32| info[id].get("hp").and_then(|h| h.parse::<i32>().ok());
        let live: Vec<u32> = props
            .iter()
            .copied()
            .filter(|id| info[id].get("valid") == Some("1") && info[id].get("mode") != Some("-"))
            .collect();
        for id in live
            .iter()
            .copied()
            .filter(|id| !hp(id).is_some_and(|h| h > 0))
            .take(3)
        {
            let epoch = state(self, id).epoch;
            self.players[0]
                .app
                .command(&format!("hlamp_wpush {id} 0 0 220"));
            let rested = self.until(step, Duration::from_secs(30), &|_| String::new(), &|r| {
                let s = state(r, id);
                s.owner == hlamp_net::world::NO_OWNER
                    && s.rest.is_some()
                    && s.epoch.wrapping_sub(epoch) as i16 > 0
            });
            if rested.is_ok() {
                play.pushed = Some(id);
                play.said.push(format!("prop {id} knocked to a new rest"));
                break;
            }
        }
        if play.pushed.is_none() {
            return Err(fail(step, "no prop came to a new rest in the host's world"));
        }
        for id in live
            .iter()
            .copied()
            .filter(|id| hp(id).is_some_and(|h| h > 0))
            .take(3)
        {
            self.players[0]
                .app
                .command(&format!("hlamp_wbreak {id} player"));
            let broke = self.until(step, opts.reply, &|_| String::new(), &|r| {
                let s = state(r, id);
                s.has(flags::BROKEN) || s.has(flags::REMOVED)
            });
            if broke.is_ok() {
                play.broken = Some(id);
                play.said.push(format!("breakable prop {id} broken"));
                break;
            }
        }
        if play.broken.is_none() {
            return Err(fail(step, "no breakable prop broke in the host's world"));
        }

        // 5. Enemies: one killed, one made.
        let enemies: Vec<hlamp_net::Listed> = list
            .iter()
            .filter(|l| hlamp_net::enemies::is_enemy(&l.class))
            .cloned()
            .collect();
        for e in &enemies {
            let n = self.npc_info(0, e.id, step, opts)?;
            if !n.valid || e.name == LATE_SCRIPTED.1 {
                continue; // HM-55: that one plays its scripted action
            }
            let id = e.id;
            self.players[0].app.command(&hlamp_check::world::do_command(
                id,
                &hlamp_net::Action::Damage(10_000),
                None,
            ));
            let died = self.until(step, opts.reply, &|_| String::new(), &|r| {
                let s = state(r, id);
                s.has(flags::REMOVED) || s.health.is_some_and(|h| h <= 0)
            });
            if died.is_ok() {
                play.killed = Some(id);
                play.said
                    .push(format!("{} {} ({id}) killed", e.class, named(e)));
                break;
            }
        }
        if play.killed.is_none() {
            return Err(fail(step, "no enemy of the host's game could be killed"));
        }
        self.players[0].app.command(&format!(
            "hlamp_wnpcspawn npc_zombie {} {} {} 0 late_zombie",
            ZOMBIE_AT[0], ZOMBIE_AT[1], ZOMBIE_AT[2]
        ));
        let find = |r: &Rig| {
            r.players[0]
                .app
                .world()
                .entries()
                .iter()
                .find(|(_, e)| {
                    e.state
                        .spawn
                        .as_ref()
                        .is_some_and(|s| s.name == "late_zombie")
                })
                .map(|(id, _)| *id)
        };
        self.until(
            step,
            opts.reply,
            &|_| "the zombie the host's game made never got an id".to_string(),
            &|r| find(r).is_some(),
        )?;
        let z = find(self).expect("found");
        play.zombie = Some(z);
        play.said.push(format!("a zombie made ({z})"));
        // HM-45: the broken prop's pieces and the dead enemy's ragdoll are
        // each game's own, never among the host's spawns.
        let mut spawns = 0;
        for (id, e) in self.players[0].app.world().entries() {
            if let Some(s) = &e.state.spawn {
                spawns += 1;
                if !hlamp_net::digest::spawn_shared(&s.class, &s.model) {
                    return Err(fail(
                        step,
                        format!("the host shared {} {} ({id}) as a spawn", s.class, s.model),
                    ));
                }
            }
        }
        play.said.push(format!(
            "{spawns} spawn(s) shared, no break pieces or ragdolls"
        ));
        // HM-55: an enemy begins a scripted action that loops until it is
        // cancelled: the joiner comes in mid-way through it.
        if let Some(id) = enemies
            .iter()
            .find(|l| l.name == LATE_SCRIPTED.1)
            .map(|l| l.id)
        {
            self.players[0]
                .app
                .command(&format!("ent_fire {} BeginSequence", LATE_SCRIPTED.0));
            let until = Instant::now() + opts.reply;
            loop {
                let h = self.npc_info(0, id, step, opts)?;
                if let Some(s) = hlamp_net::enemies::Script::parse(&h.script).filter(|s| s.act) {
                    play.said.push(format!(
                        "{} ({id}) began its scripted action {}",
                        LATE_SCRIPTED.1,
                        s.anims
                            .iter()
                            .filter(|a| !a.is_empty())
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(" then ")
                    ));
                    play.scripted = Some((id, s));
                    break;
                }
                if Instant::now() >= until {
                    return Err(fail(
                        step,
                        format!(
                            "{} began, but the host's game reports no action ({h:?})",
                            LATE_SCRIPTED.0
                        ),
                    ));
                }
                self.run(step, Duration::from_millis(100))?;
            }
        }
        put_host(self, [start[0], start[1], start[2] - EYE_HEIGHT + LIFT]);
        self.wait_game(step, Duration::from_secs(2))?;
        if self.scale != 1.0 {
            self.speed(1.0);
        }
        Ok(play)
    }

    /// Where the client's copy of the host's world differs from the host's
    /// (versions and states), for a failure message.
    fn world_copies_differ(&self) -> String {
        let h = self.players[0].app.world();
        let c = self.players[1].app.world();
        let mut out = Vec::new();
        let ids: std::collections::BTreeSet<u32> = h
            .entries()
            .keys()
            .chain(c.entries().keys())
            .copied()
            .collect();
        for id in ids {
            let (a, b) = (h.get(id), c.get(id));
            if a != b {
                out.push(format!("{id}: host {a:?}, client {b:?}"));
            }
        }
        if out.is_empty() {
            "the client's copy of the host's world is the host's".to_string()
        } else {
            let n = out.len();
            out.truncate(6);
            format!(
                "{n} entities differ in the client's copy of the host's world: {}",
                out.join(" | ")
            )
        }
    }

    /// The desync repair (HM-40, [`Options::desync`]).
    fn check_desync(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "desync";
        let state = |r: &Rig, id: u32| r.players[0].app.world().state_of(id);
        self.until(
            step,
            opts.reply,
            &|_| "the world is not ready in both games".to_string(),
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        let list = self.players[0].app.world().list().to_vec();
        let props: Vec<u32> = list
            .iter()
            .filter(|l| l.class.starts_with("prop_physics"))
            .map(|l| l.id)
            .collect();
        let info = self.winfo_many(1, &props, step, opts.reply)?;
        let hinfo = self.winfo_many(0, &props, step, opts.reply)?;
        let whole = |t: &protocol::Tagged| {
            t.get("hp")
                .and_then(|h| h.parse::<i32>().ok())
                .map_or(true, |h| h <= 0)
        };
        let live: Vec<u32> = props
            .iter()
            .copied()
            .filter(|id| {
                info[id].get("valid") == Some("1")
                    && info[id].get("mode") == Some("host")
                    && hinfo[id].get("valid") == Some("1")
                    && whole(&info[id])
            })
            .collect();
        // 1. A prop knocked to a rest in the host's game: the host's state
        // says where it rests. HM-54: its flight and rest, and the grace
        // below, in game time, sped up; the repair itself at real time.
        if opts.fast > 1.0 {
            self.speed(opts.fast);
        }
        let mut pushed = None;
        for id in live.iter().copied().take(6) {
            let epoch = state(self, id).epoch;
            self.players[0]
                .app
                .command(&format!("hlamp_wpush {id} 0 0 220"));
            let rested = self.until(step, Duration::from_secs(30), &|_| String::new(), &|r| {
                let s = state(r, id);
                s.owner == hlamp_net::world::NO_OWNER
                    && s.rest.is_some()
                    && s.epoch.wrapping_sub(epoch) as i16 > 0
            });
            if rested.is_ok() {
                pushed = Some(id);
                break;
            }
        }
        let moved = pushed.ok_or_else(|| fail(step, "no prop came to rest in the host's world"))?;
        let lost = live
            .iter()
            .copied()
            .find(|id| *id != moved)
            .ok_or_else(|| fail(step, "no second prop to lose"))?;
        // 2. A door shut and settled in both games.
        let doors: Vec<u32> = list
            .iter()
            .filter(|l| hlamp_check::world::is_door(&l.class))
            .map(|l| l.id)
            .filter(|id| {
                let s = state(self, *id);
                !s.has(flags::OPEN) && !s.has(flags::MOVING) && !s.has(flags::LOCKED)
            })
            .collect();
        let dinfo = self.winfo_many(1, &doors, step, opts.reply)?;
        let shut: Vec<u32> = doors
            .iter()
            .copied()
            .filter(|id| {
                dinfo[id].get("valid") == Some("1")
                    && dinfo[id]
                        .get("door")
                        .is_some_and(|d| d.starts_with("closed"))
            })
            .collect();
        if shut.is_empty() {
            return Err(fail(step, "no shut door in the client's game"));
        }
        // Past the grace after the rest was written to the client's game.
        self.wait_game(step, Duration::from_secs(4))?;
        if self.scale != 1.0 {
            self.speed(1.0);
        }
        let rest = state(self, moved).rest.expect("rested").to_transform();
        let before = self.players[1].app.world_stats().clone();
        let host_before = self.players[0].app.world_stats().clone();
        // 3. Behind the sync's back, in the client's game. HM-71: a door
        // shut in both games may start late (a2_pistol's physics doors) or
        // never open on Open, so each shut door is given time and tried in
        // turn until one does.
        let named = |r: &Rig, id: u32| {
            r.players[0]
                .app
                .world()
                .list()
                .iter()
                .find(|l| l.id == id)
                .map_or(format!("{id}"), |l| {
                    format!("{} {} ({id})", l.class, l.name)
                })
        };
        let mut door = None;
        let mut refused = Vec::new();
        for id in shut.iter().copied().take(DESYNC_DOOR_TRIES) {
            let sent = Instant::now();
            self.players[1]
                .app
                .command(&format!("hlamp_wdesync {id} open"));
            // A physics door (prop_door_rotating_physics) can take over a
            // second to start.
            let mut opened = false;
            while !opened && sent.elapsed() < DESYNC_DOOR_START {
                self.run(step, Duration::from_millis(250))?;
                let c = self.winfo_many(1, &[id], step, opts.reply)?;
                opened = c[&id].get("door").is_some_and(|d| d.starts_with("open"));
            }
            if opened {
                door = Some(id);
                break;
            }
            refused.push(named(self, id));
        }
        if !refused.is_empty() {
            let text = format!(
                "doors that didn't open on hlamp_wdesync in the client's game, passed over: {}",
                refused.join(", ")
            );
            self.say(&text);
        }
        let door = door.ok_or_else(|| {
            fail(
                step,
                format!(
                    "hlamp_wdesync opened none of {} shut doors in the client's game: {}",
                    refused.len(),
                    refused.join(", ")
                ),
            )
        })?;
        // Timed from here: the door is open by now.
        let at = rest.pos;
        let t0 = Instant::now();
        self.players[1].app.command(&format!(
            "hlamp_wdesync {moved} move 40 0 0;hlamp_wdesync {lost} remove;hlamp_wdesync 0 spawn npc_headcrab - {} {} {}",
            at[0], at[1], at[2] + 48.0
        ));
        self.run(step, Duration::from_millis(300))?;
        let c = self.winfo_many(1, &[door, moved, lost], step, opts.reply)?;
        if c[&lost].get("valid") != Some("0") {
            return Err(fail(
                step,
                format!(
                    "hlamp_wdesync didn't change the client's game: door {:?}, lost prop valid {:?}",
                    c[&door].get("door"),
                    c[&lost].get("valid")
                ),
            ));
        }
        // 4. Within DESYNC_WITHIN, all put back.
        let mut last;
        let took = loop {
            let c = self.winfo_many(1, &[door, moved, lost], step, opts.reply)?;
            let h = self.winfo_many(0, &[door], step, opts.reply)?;
            let s = self.players[1].app.world_stats().clone();
            let place = c[&moved]
                .get("at")
                .and_then(|a| protocol::parse_transform(a).ok().flatten())
                .map(|t| apart(&t, &rest));
            let door_ok = c[&door].get("door").map(door_word)
                == h[&door].get("door").map(door_word)
                && c[&door]
                    .get("door")
                    .is_some_and(|d| d.starts_with("closed"));
            let ok = door_ok
                && place.is_some_and(|d| d <= 1.0)
                && c[&lost].get("valid") == Some("1")
                && s.unknown_removed > before.unknown_removed;
            last = format!(
                "door {door}: client {:?}, host {:?}; prop {moved}: {} from the host's rest; prop {lost} there: {:?}; unknown removed {}; repaired {}",
                c[&door].get("door"),
                h[&door].get("door"),
                place.map_or("nowhere".to_string(), |d| format!("{d:.2} units")),
                c[&lost].get("valid"),
                s.unknown_removed - before.unknown_removed,
                s.repaired - before.repaired
            );
            if ok {
                break t0.elapsed();
            }
            if t0.elapsed() > DESYNC_WITHIN + Duration::from_secs(10) {
                return Err(fail(
                    step,
                    format!(
                        "the client's game was not put back: {last}; {}",
                        self.world_copies_differ()
                    ),
                ));
            }
            self.run(step, Duration::from_millis(250))?;
        };
        // The client's copy of the host's world must be the host's (a
        // digest that keeps differing means a state never arrives): up to
        // 5 s (HM-54: over as soon as it is).
        let same = self.until(step, Duration::from_secs(5), &|_| String::new(), &|r| {
            r.world_copies_differ().ends_with("is the host's")
        });
        match same {
            // A game closed, a Lua error: not the deadline.
            Err(f) if !f.reason.is_empty() => return Err(f),
            _ => {}
        }
        let copies = self.world_copies_differ();
        if !copies.ends_with("is the host's") {
            return Err(fail(step, copies));
        }
        let s = self.players[1].app.world_stats().clone();
        let host_after = self.players[0].app.world_stats().clone();
        for id in [door, moved, lost] {
            if !s.repairs.contains_key(&id) {
                return Err(fail(
                    step,
                    format!("entity {id} came back, but not by the repair ({last})"),
                ));
            }
        }
        if took > DESYNC_WITHIN {
            return Err(fail(
                step,
                format!(
                    "the repair took {:.1} s, more than {} s ({last})",
                    took.as_secs_f32(),
                    DESYNC_WITHIN.as_secs()
                ),
            ));
        }
        Ok(format!(
            "desync repair: a door opened, a prop moved 40 units, one removed and a headcrab made in the client's game behind the sync's back were all put back within {:.1} s ({} found, {} repaired, {} made again, {} unknown removed; the host answered {} digest replies with {} states)",
            took.as_secs_f32(),
            s.desyncs - before.desyncs,
            s.repaired - before.repaired,
            s.revived - before.revived,
            s.unknown_removed - before.unknown_removed,
            host_after.repair_asks - host_before.repair_asks,
            host_after.repair_sent - host_before.repair_sent,
        ))
    }

    /// Compares every shared entity of the two games once (HM-35, HM-36):
    /// there or gone, a door's state and place, presses, a puzzle's state, a
    /// prop's place, the flags the client has from the host, and every
    /// living enemy drawn by a puppet where the host's stands. `exact` is a
    /// prop that must rest at exactly the host's numbers ([`SAME_REST`]).
    fn compare_world(
        &mut self,
        step: &'static str,
        opts: &Options,
        exact: Option<u32>,
    ) -> Result<Compared, Failure> {
        let host = self.players[0].app.world().clone();
        let mut ids: Vec<u32> = host.list().iter().map(|l| l.id).collect();
        ids.extend(
            host.entries()
                .iter()
                .filter(|(_, e)| e.state.spawn.is_some())
                .map(|(id, _)| *id),
        );
        let name_of = |id: u32| {
            host.list()
                .iter()
                .find(|l| l.id == id)
                .map(|l| l.name.clone())
                .or_else(|| host.state_of(id).spawn.map(|s| s.name))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "-".into())
        };
        let mut both = self.winfo_in(&[0, 1], &ids, step, opts.reply)?;
        let (h, c) = (both.remove(0), both.remove(0));
        let tr = |t: &protocol::Tagged| {
            t.get("at")
                .and_then(|a| protocol::parse_transform(a).ok().flatten())
        };
        let lost = self.players[1].app.world_stats().lost;
        let mut bad = Vec::new();
        let mut drift = Vec::new();
        let mut enemies = Vec::new();
        let (mut same, mut skipped, mut placed) = (0usize, 0usize, 0usize);
        let (mut worst_prop, mut worst_door) = (0.0f32, 0.0f32);
        let mut settling = 0usize;
        let (mut followed, mut worst_followed) = (0usize, 0.0f32);
        for id in &ids {
            let class = host.class_of(*id).unwrap_or("-").to_string();
            if hlamp_net::enemies::is_enemy(&class) {
                enemies.push(*id);
                continue;
            }
            // HM-63: also what the client's addon says it removed at load
            // (the random pickers it names by map).
            if CLIENT_REMOVES.contains(&class.as_str()) || c[id].get("stripped") == Some("1") {
                skipped += 1;
                continue;
            }
            let (a, b) = (&h[id], &c[id]);
            // HM-79: whether a prop hangs or came loose is told to a
            // client's game by `hlamp_wown`, `hlamp_wpark` and
            // `hlamp_wloose`, never as known flags (`hlamp_wset`).
            let props_own = flags::TIED | flags::LOOSE;
            let want = host.state_of(*id).flags & !props_own;
            let known: u16 = b
                .get("known")
                .and_then(|k| k.parse::<u16>().ok())
                .unwrap_or(0)
                & !props_own;
            // Gone in the client's game by its own logic (the host never
            // said so; the client app saw it go and logged it as local
            // drift, [`WorldStats::lost`]): what the
            // desync repair (HM-40) is for. Not the snapshot's doing:
            // listed apart, so a joiner's game is still compared whole.
            if b.get("valid") == Some("0")
                && a.get("valid") == Some("1")
                && want & flags::REMOVED == 0
                && lost.contains(id)
            {
                drift.push((class.clone(), name_of(*id), *id));
                continue;
            }
            let mut diff = Vec::new();
            // A button's presses: the host's addon keeps no count of its
            // own (its `count` is only what the host's state told it, and
            // the host's state is never written back into the host's game),
            // so the client's count is compared with the host's state.
            let button = hlamp_check::world::press_output(&class).is_some();
            if button {
                let want = host.state_of(*id).count.to_string();
                if b.get("count") != Some(want.as_str()) {
                    diff.push(format!(
                        "count {want} (host's state) / {} (client)",
                        b.get("count").unwrap_or("?")
                    ));
                }
            }
            for k in ["valid", "door", "count", "solved", "on"] {
                if k == "count" && button {
                    continue;
                }
                if a.get(k) != b.get(k) {
                    diff.push(format!(
                        "{k} {} (host) / {} (client)",
                        a.get(k).unwrap_or("?"),
                        b.get(k).unwrap_or("?")
                    ));
                }
            }
            // HM-119: every shared prop_animinteractable's turn, whether
            // or not either addon keeps a puzzle for it; a turn one game
            // can't give is a difference too.
            let handle = class == "prop_animinteractable";
            if handle || a.get("puz") != Some("-") {
                let prog = |t: &protocol::Tagged| t.get("prog").and_then(|p| p.parse::<u32>().ok());
                match (prog(a), prog(b)) {
                    (Some(x), Some(y)) if x.abs_diff(y) > 10 => {
                        diff.push(format!("turned {x} (host) / {y} (client)"));
                    }
                    (Some(_), Some(_)) => {}
                    _ if handle && a.get("valid") == Some("1") && b.get("valid") == Some("1") => {
                        diff.push(format!(
                            "turned {} (host) / {} (client)",
                            a.get("prog").unwrap_or("?"),
                            b.get("prog").unwrap_or("?")
                        ));
                    }
                    _ => {}
                }
            }
            // Something the host made and lost before the client came
            // (a breakable's pieces) is never made there: nothing known.
            let never_here = want & flags::REMOVED != 0
                && host.state_of(*id).spawn.is_some()
                && b.get("valid") == Some("0")
                && b.get("class") == Some("-");
            if known != want && !never_here {
                diff.push(format!(
                    "the client knows flags {known}, the host's state has {want}"
                ));
            }
            let prop = class.starts_with("prop_physics");
            let door = class.starts_with("prop_door_rotating")
                || class.starts_with("func_door")
                || class == "func_movelinear";
            if (prop || door) && a.get("valid") == Some("1") && b.get("valid") == Some("1") {
                if let (Some(x), Some(y)) = (tr(a), tr(b)) {
                    let mut d = apart(&x, &y);
                    placed += 1;
                    let tied = prop && a.get("tied") == Some("1") && b.get("tied") == Some("1");
                    let host_rest = a
                        .get("rest")
                        .and_then(|r| protocol::parse_transform(r).ok().flatten());
                    // HM-109: a tied prop has no slack of its own. At its
                    // rest in the host's game (within SAME_REST of it), the
                    // client's copy must be at that rest within SAME_REST
                    // too: each game holds it there to 0.1 units and
                    // degrees (HM-104's REST_TOL), and resends or sets it
                    // when further off. Moving, the host's samples drive it
                    // (HM-107), so it is compared as any moving prop.
                    // HM-105: nor does a prop an enemy holds (HM-77's
                    // bottle): the host sends its hand's motion.
                    let tied_rest = host_rest.filter(|r| tied && apart(&x, r) <= SAME_REST);
                    if let Some(r) = &tied_rest {
                        d = apart(r, &y);
                    }
                    let limit = if Some(*id) == exact || tied_rest.is_some() {
                        SAME_REST
                    } else {
                        LATE_SAME
                    };
                    // HM-76: a prop the client's game plays back from the
                    // host's samples is DELAY_MS behind: compared with the
                    // host's place at the client's playback time. HM-107:
                    // a tied one too (a turning carousel plays the host's
                    // samples). HM-105: and one an enemy holds (its hand's
                    // motion is the host's).
                    let mut then = None;
                    if prop && d > limit && Some(*id) != exact && tied_rest.is_none() {
                        if let Some((dp, want)) = self.at_playback(*id, &y) {
                            followed += 1;
                            worst_followed = worst_followed.max(dp);
                            d = dp;
                            then = Some(want);
                        }
                    }
                    if prop {
                        worst_prop = worst_prop.max(d);
                    } else {
                        worst_door = worst_door.max(d);
                    }
                    if d > limit {
                        diff.push(match (then, &tied_rest) {
                            (_, Some(r)) => format!(
                                "{d:.2} from the host's rest (host's rest {:?} {:?}, client {:?} {:?})",
                                r.pos, r.ang, y.pos, y.ang
                            ),
                            (Some(w), None) => format!(
                                "{d:.2} apart at the client's playback time (host's then {:?} {:?}, client {:?} {:?})",
                                w.pos, w.ang, y.pos, y.ang
                            ),
                            // HM-122: with the angles, since a door differs
                            // by its turn alone.
                            (None, None) => format!(
                                "{d:.2} apart (host {:?} {:?}, client {:?} {:?}{})",
                                x.pos,
                                x.ang,
                                y.pos,
                                y.ang,
                                // HM-376: which game is off the host's rest.
                                host_rest.map_or(String::new(), |r| format!(
                                    "; host's rest {:?} {:?}: host {:.2}, client {:.2} from it",
                                    r.pos,
                                    r.ang,
                                    apart(&x, &r),
                                    apart(&r, &y)
                                ))
                            ),
                        });
                        if prop && host_rest.is_some_and(|r| apart(&x, &r) > LATE_SAME) {
                            settling += 1;
                        }
                    }
                }
            }
            if diff.is_empty() {
                same += 1;
            } else {
                bad.push(format!(
                    "{class} {} ({id}): {}",
                    name_of(*id),
                    diff.join(", ")
                ));
            }
        }

        // Enemies: alive in the host's game, drawn by a puppet where it
        // stands; dead there, gone here.
        let (mut alive, mut dead, mut worst_npc) = (0usize, 0usize, 0.0f32);
        let mut living = Vec::new();
        let dist = |a: &[f32; 3], b: &[f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        for id in &enemies {
            let a = self.npc_info(0, *id, step, opts)?;
            let b = self.npc_info(1, *id, step, opts)?;
            let class = host.class_of(*id).unwrap_or("-").to_string();
            if !a.valid {
                dead += 1;
                if b.valid || b.pup {
                    bad.push(format!(
                        "{class} {} ({id}): dead in the host's game, still there in the client's ({b:?})",
                        name_of(*id)
                    ));
                }
                continue;
            }
            alive += 1;
            living.push(*id);
            match (a.at, b.pupat) {
                (Some(x), Some(y)) if b.valid => {
                    let mut d = dist(&x.pos, &y.pos);
                    if d > LATE_NPC_STILL {
                        // Walking? Then the puppet is a little behind.
                        self.run(step, Duration::from_millis(500))?;
                        let a2 = self.npc_info(0, *id, step, opts)?;
                        let b2 = self.npc_info(1, *id, step, opts)?;
                        let walked = a2.at.map_or(0.0, |p| dist(&p.pos, &x.pos));
                        d = match (a2.at, b2.pupat) {
                            (Some(p), Some(q)) => dist(&p.pos, &q.pos),
                            _ => f32::INFINITY,
                        };
                        let limit = if walked > 1.0 { LATE_NPC_MOVING } else { LATE_NPC_STILL };
                        if d > limit {
                            bad.push(format!(
                                "{class} {} ({id}): its puppet is {d:.1} units from the host's enemy",
                                name_of(*id)
                            ));
                        }
                    }
                    worst_npc = worst_npc.max(d);
                }
                _ => bad.push(format!(
                    "{class} {} ({id}): alive in the host's game, no puppet in the client's ({b:?})",
                    name_of(*id)
                )),
            }
        }
        // HM-65: and each living one's puppet wears the host's enemy's look
        // (material group, which also hides a headcrab zombie's head, body
        // parts and clothing), its copy the same material group and body
        // parts, as in step 1b.
        match self.looks_match(&living, step, opts) {
            Ok((looked, clothed)) => self.say(&format!(
                "enemies: {looked} living enemies' puppets look like the host's ({clothed} with clothing)"
            )),
            Err(f) if !(self.alive)() => return Err(f),
            Err(f) => bad.push(f.reason),
        }

        Ok(Compared {
            ids: ids.len(),
            bad,
            drift,
            same,
            skipped,
            placed,
            worst_prop,
            worst_door,
            alive,
            dead,
            worst_npc,
            settling,
            followed,
            worst_followed,
        })
    }

    /// HM-76: how far the client's copy of prop `id`, at `y`, is from the
    /// host's place at the client's playback time, and that place. The
    /// client's game shows the last place its app wrote before it was asked
    /// (the console runs in order); that write's playback time picks the
    /// host's sample (its trail of sent samples, by tick). None when the
    /// client isn't playing the prop back (no write within a playback's
    /// life before it was asked), or its game doesn't show that write
    /// (its own physics moved it): then it is compared as at rest.
    fn at_playback(
        &self,
        id: u32,
        y: &hlamp_net::Transform,
    ) -> Option<(f32, hlamp_net::Transform)> {
        let asked = *self.asked_at.get(&(1, id))?;
        let (t, shown) = self.players[1].app.prop_trail(id)?.last_at(asked)?;
        if asked - t > hlamp_net::props::PLAYBACK_DONE_MS || apart(&shown, y) > LATE_SAME {
            return None;
        }
        let want = self.players[0].app.prop_trail(id)?.at(t)?;
        Some((apart(&want, y), want))
    }

    /// The late-join step's second half (HM-35): the second game joined
    /// after [`Rig::late_play`]; every shared entity must be the same in
    /// both games: there or gone, a door's state and place, a button's
    /// presses, a puzzle's state, a prop's place, the client's copy of the
    /// host's state, and every living enemy drawn where the host's stands.
    fn check_late(&mut self, opts: &Options, play: &LatePlay) -> Result<String, Failure> {
        let step = "late: the joiner's world";
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the world is not ready in both games: host {:?}, client {:?}",
                    r.players[0].app.world_stats(),
                    r.players[1].app.world_stats()
                )
            },
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        let m = self.players[1]
            .app
            .world_stats()
            .matched
            .ok_or_else(|| fail(step, "the client never matched its entities"))?;
        // Doors swing and the roller door rolls in the joiner's game.
        self.run(step, Duration::from_secs(5))?;

        let mut tries = 0;
        loop {
            tries += 1;
            let Compared {
                ids,
                mut bad,
                drift,
                same,
                skipped,
                placed,
                worst_prop,
                worst_door,
                alive,
                dead,
                worst_npc,
                ..
            } = self.compare_world(step, opts, play.pushed)?;
            // What the wheel opened: the roller door at the same height.
            let mut roller = String::new();
            for (name, eff) in PUZZLE_EFFECTS {
                if matches!(eff, Effect::Moves) && name.contains("verticaldoor") {
                    let a = self.named(0, name, step, opts.reply)?;
                    let b = self.named(1, name, step, opts.reply)?;
                    let za = protocol::parse_transform(a.get("at").unwrap_or("none"))
                        .ok()
                        .flatten();
                    let zb = protocol::parse_transform(b.get("at").unwrap_or("none"))
                        .ok()
                        .flatten();
                    if let (Some(za), Some(zb)) = (za, zb) {
                        if (za.pos[2] - zb.pos[2]).abs() > LATE_SAME {
                            bad.push(format!(
                                "{name}: at z {:.1} in the host's game, {:.1} in the client's",
                                za.pos[2], zb.pos[2]
                            ));
                        }
                        roller =
                            format!(", the roller door it opens at z {:.1} in both", zb.pos[2]);
                    }
                }
            }

            if !bad.is_empty() && tries < 3 {
                self.say(&format!(
                    "late join: {} entities differ, looking again in 3 s (first: {})",
                    bad.len(),
                    bad[0]
                ));
                self.run(step, Duration::from_secs(3))?;
                continue;
            }
            if !bad.is_empty() {
                let n = bad.len();
                bad.truncate(12);
                return Err(fail(
                    step,
                    format!(
                        "{n} shared entities differ between the games after the late join: {}",
                        bad.join("; ")
                    ),
                ));
            }
            // HM-44: nothing may be gone from the client's game by its own
            // doing (the nailed boards by the train fell there by themselves).
            if !drift.is_empty() {
                return Err(fail(
                    step,
                    format!(
                        "{} removed by the client's own game after it joined (local drift, logged by its app, not from the snapshot): {}",
                        drift.len(),
                        drift
                            .iter()
                            .map(|(class, name, id)| format!("{class} {name} ({id})"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ));
            }
            let tied = self.late_ties(step, opts)?;
            let random = self.late_random(step, opts)?;
            let tied = format!("{tied}; {random}");
            let scripted = self.late_script(step, opts, play)?;
            return Ok(format!(
                "late join: before the second game started, {}; the joiner matched {} entities ({} of its own and {} of the host's left over), and all {} shared entities are the same in both games ({same} compared, {skipped} removed in a client by design, {placed} doors and props at most {:.2} and {:.2} units apart, {alive} living enemies drawn within {worst_npc:.2} units, {dead} dead in both){roller}, nothing removed by the client's own game; {tied}{scripted}",
                play.said.join(", "),
                m.matched,
                m.client_left,
                m.host_left,
                ids,
                worst_door,
                worst_prop,
            ));
        }
    }

    /// HM-55: the enemy that was mid-way through its looping scripted
    /// action when the second game joined: the joiner's puppet plays the
    /// host's action where the host's enemy is in it (past the entry, in
    /// the loop), facing the same way.
    /// HM-44: a nailed board by the train hangs on constraints that break
    /// when one of its props is frozen, set a fraction of a unit off and let
    /// go, and then the board falls in that game only. In the client's game,
    /// the board group's nail is given a host's rest 0.2 units off (what a
    /// late joiner's snapshot or a host's settle does) and the board is
    /// parked 0.2 units off (the desync repair): both must leave it hanging,
    /// with its board, nails and `relay_removed_board` (which fires, and is
    /// gone, when it falls) still there after 3 s.
    fn late_ties(&mut self, step: &'static str, opts: &Options) -> Result<String, Failure> {
        let group = LATE_TIED;
        let parts = ["wooden_board", "nail_01", "nail_02"].map(|p| format!("{group}_{p}"));
        let world = self.players[0].app.world().clone();
        let mut ids = Vec::new();
        for name in &parts {
            let id = world
                .list()
                .iter()
                .find(|l| &l.name == name)
                .map(|l| l.id)
                .ok_or_else(|| fail(step, format!("the host's list has no {name}")))?;
            ids.push(id);
        }
        let c = self.winfo_many(1, &ids, step, opts.reply)?;
        for (name, id) in parts.iter().zip(&ids) {
            if c[id].get("valid") != Some("1") || c[id].get("tied") != Some("1") {
                return Err(fail(
                    step,
                    format!(
                        "{name} ({id}) isn't there and held by its constraints in the client's game: valid {:?}, tied {:?}",
                        c[id].get("valid"),
                        c[id].get("tied")
                    ),
                ));
            }
        }
        let off = |t: &protocol::Tagged| {
            protocol::parse_transform(t.get("at").unwrap_or("none"))
                .ok()
                .flatten()
                .map(|mut x| {
                    x.pos[0] += 0.2;
                    protocol::format_transform(Some(&x)).replace(',', " ")
                })
        };
        let (board, nail) = (ids[0], ids[1]);
        let (Some(nail_at), Some(board_at)) = (off(&c[&nail]), off(&c[&board])) else {
            return Err(fail(
                step,
                "no place for the nailed board's props in the client's game",
            ));
        };
        self.players[1].app.command(&format!(
            "hlamp_wown {nail} host {nail_at};hlamp_wpark {board} {board_at}"
        ));
        self.run(step, Duration::from_secs(3))?;
        let c = self.winfo_many(1, &ids, step, opts.reply)?;
        let relay = format!("{group}_relay_removed_board");
        let r = self.named(1, &relay, step, opts.reply)?;
        let gone: Vec<&String> = parts
            .iter()
            .zip(&ids)
            .filter(|(_, id)| c[id].get("valid") != Some("1"))
            .map(|(n, _)| n)
            .collect();
        // Frozen is what breaks them (not every time: a nail frozen for a
        // few seconds and let go broke two of eight groups in a plain game),
        // so neither may be frozen.
        let frozen: Vec<&String> = parts
            .iter()
            .zip(&ids)
            .filter(|(_, id)| c[id].get("frozen") != Some("0"))
            .map(|(n, _)| n)
            .collect();
        if !gone.is_empty()
            || !frozen.is_empty()
            || r.get("valid") != Some("1")
            || c[&board].get("tied") != Some("1")
        {
            return Err(fail(
                step,
                format!(
                    "the nailed board {group} wasn't left hanging in the client's game after its props were given places 0.2 units off: gone {gone:?}, frozen {frozen:?}, {relay} valid {:?}, board tied {:?}",
                    r.get("valid"),
                    c[&board].get("tied")
                ),
            ));
        }
        // HM-79: the desync repair of a tied copy far from the host's rest,
        // with no word that the host's came loose (no `tied`, no LOOSE),
        // must put it back on its constraints, never break them: a nail
        // knocked 40 units off in the client's game only.
        let nail2 = ids[2];
        let at2 = protocol::parse_transform(c[&nail2].get("at").unwrap_or("none"))
            .ok()
            .flatten()
            .ok_or_else(|| fail(step, "no place for the nailed board's second nail"))?;
        let mut far = at2;
        far.pos[2] += FAR_REPAIR;
        let args = |t: &hlamp_net::Transform| protocol::format_transform(Some(t)).replace(',', " ");
        self.players[1]
            .app
            .command(&format!("hlamp_wpark {nail2} {}", args(&far)));
        self.run(step, Duration::from_secs(3))?;
        let c = self.winfo_many(1, &ids, step, opts.reply)?;
        let r = self.named(1, &relay, step, opts.reply)?;
        let untied: Vec<&String> = parts
            .iter()
            .zip(&ids)
            .filter(|(_, id)| c[id].get("valid") != Some("1") || c[id].get("tied") != Some("1"))
            .map(|(n, _)| n)
            .collect();
        // Back where the host's rests, for the steps after.
        self.players[1]
            .app
            .command(&format!("hlamp_wown {nail2} host {}", args(&at2)));
        if !untied.is_empty() || r.get("valid") != Some("1") {
            return Err(fail(
                step,
                format!(
                    "the nailed board {group} was broken loose in the client's game by the repair of its nail given a host's rest {FAR_REPAIR} units off without LOOSE: gone or untied {untied:?}, {relay} valid {:?}",
                    r.get("valid")
                ),
            ));
        }
        Ok(format!(
            "the nailed board {group} (board and two nails held by constraints) still hangs, unfrozen, in the client's game 3 s after its nail was given a host's rest and the board parked 0.2 units off, and still hangs after its other nail was repaired to a place {FAR_REPAIR} units off (HM-79: only the host's LOOSE unties)"
        ))
    }

    /// HM-63: a nailed board's `OnTakeDamage` makes its `relay_break_or_fall`
    /// (a `logic_case`) pick at random: break the board, or drop it. Only the
    /// host's game may pick: the client's game has no such picker, and the
    /// host's result reaches it as state. Three board groups are hurt
    /// (`hlamp_wdamage`): one in the client's game only by the world (a
    /// puppet's shove: nothing happens anywhere), one in the host's game
    /// only (the host picks; the client follows), and one by the client's
    /// player (a shot: the client asks, the host's game picks, the client
    /// follows). Each board must end the same in both games: hanging in
    /// both, gone in both, or fallen (no constraint left) in both, resting
    /// within [`RANDOM_FALL_APART`] units.
    fn late_random(&mut self, step: &'static str, opts: &Options) -> Result<String, Failure> {
        let world = self.players[0].app.world().clone();
        let board = |g: &str| {
            let name = format!("{g}_wooden_board");
            world
                .list()
                .iter()
                .find(|l| l.name == name)
                .map(|l| l.id)
                .ok_or_else(|| fail(step, format!("the host's list has no {name}")))
        };
        let (g_client, g_host, g_shot) = LATE_RANDOM;
        let ids = [board(g_client)?, board(g_host)?, board(g_shot)?];
        // The client's game has no random picker; the host's has.
        let picker = format!("{g_client}_relay_break_or_fall");
        let h = self.named(0, &picker, step, opts.reply)?;
        let c = self.named(1, &picker, step, opts.reply)?;
        if h.get("valid") != Some("1") || c.get("valid") != Some("0") {
            return Err(fail(
                step,
                format!(
                    "{picker} should be in the host's game only: host valid {:?}, client valid {:?}",
                    h.get("valid"),
                    c.get("valid")
                ),
            ));
        }
        for (i, cmd) in [
            (1, format!("hlamp_wdamage {} 5", ids[0])),
            (0, format!("hlamp_wdamage {} 5", ids[1])),
            (1, format!("hlamp_wdamage {} 5 player", ids[2])),
        ] {
            let t = self.ask(i, &cmd, "WDAMAGE", None, step, opts.reply)?;
            if t.get("ok") != Some("1") {
                return Err(fail(step, format!("`{cmd}` did nothing: {t:?}")));
            }
        }
        self.run(step, Duration::from_secs(8))?;
        let both = self.winfo_in(&[0, 1], &ids, step, opts.reply)?;
        let (h, c) = (&both[0], &both[1]);
        let state = |t: &protocol::Tagged| {
            if t.get("valid") != Some("1") {
                "gone"
            } else if t.get("tied") == Some("1") {
                "hanging"
            } else {
                "fallen"
            }
        };
        let mut said = Vec::new();
        let mut bad = Vec::new();
        for (what, g, id) in [
            ("hurt in the client's game by the world", g_client, ids[0]),
            ("hurt in the host's game", g_host, ids[1]),
            ("shot by the client's player", g_shot, ids[2]),
        ] {
            let (hs, cs) = (state(&h[&id]), state(&c[&id]));
            let at = |t: &protocol::Tagged| {
                protocol::parse_transform(t.get("at").unwrap_or("none"))
                    .ok()
                    .flatten()
            };
            let apart = match (at(&h[&id]), at(&c[&id])) {
                (Some(a), Some(b)) => Some(
                    (0..3)
                        .map(|k| (a.pos[k] - b.pos[k]).powi(2))
                        .sum::<f32>()
                        .sqrt(),
                ),
                _ => None,
            };
            // Hurt in the client's game by the world: nobody picks. Asked
            // for by the host or the client's player: the host's game picks
            // (break or fall, never hang).
            let want_hang = g == g_client;
            if hs != cs
                || (hs == "hanging") != want_hang
                || (hs == "fallen" && apart.map_or(true, |d| d > RANDOM_FALL_APART))
            {
                bad.push(format!(
                    "board {g} ({id}), {what}: host {hs}, client {cs}, apart {apart:?}"
                ));
            }
            said.push(format!("{g} {what}: {hs} in both"));
        }
        if !bad.is_empty() {
            return Err(fail(
                step,
                format!(
                    "a nailed board's random break-or-fall wasn't the host's alone: {}",
                    bad.join("; ")
                ),
            ));
        }
        Ok(format!(
            "the nailed boards' random pick is the host's alone ({picker} only in the host's game): {}",
            said.join(", ")
        ))
    }

    fn late_script(
        &mut self,
        step: &'static str,
        opts: &Options,
        play: &LatePlay,
    ) -> Result<String, Failure> {
        let Some((id, s)) = &play.scripted else {
            return Ok(String::new());
        };
        let id = *id;
        let h = self.npc_info(0, id, step, opts)?;
        let hs = hlamp_net::enemies::Script::parse(&h.script).filter(|x| x.act);
        if hs.is_none() {
            return Err(fail(
                step,
                format!(
                    "{} ({id}) no longer plays its scripted action in the host's game ({h:?})",
                    LATE_SCRIPTED.1
                ),
            ));
        }
        // Past the entry by now: the action's loop.
        let want = s.anims[1].clone();
        let until = Instant::now() + opts.reply;
        let c = loop {
            let c = self.npc_info(1, id, step, opts)?;
            if c.script == want {
                break c;
            }
            if Instant::now() >= until {
                return Err(fail(
                    step,
                    format!(
                        "{} ({id}) plays {want} in the host's game; the joiner's puppet plays {:?} ({c:?})",
                        LATE_SCRIPTED.1, c.script
                    ),
                ));
            }
            self.run(step, Duration::from_millis(200))?;
        };
        let h = self.npc_info(0, id, step, opts)?;
        let yaw = match (h.at, c.pupat) {
            (Some(a), Some(b)) => {
                let d = (a.ang[1] - b.ang[1]).rem_euclid(360.0);
                d.min(360.0 - d)
            }
            _ => f32::MAX,
        };
        if yaw > SCRIPT_YAW {
            return Err(fail(
                step,
                format!("{} ({id}): the joiner's puppet is turned {yaw:.1} degrees from the host's enemy", LATE_SCRIPTED.1),
            ));
        }
        let eyes = match (h.eyes, c.eyes) {
            (Some(a), Some(b)) => format!(
                ", eyes {:.1} units apart",
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
            ),
            _ => String::new(),
        };
        // Stop it, so the run leaves the map as it found it.
        self.players[0]
            .app
            .command(&format!("ent_fire {} CancelSequence", LATE_SCRIPTED.0));
        Ok(format!(
            "; {} ({id}), mid-way through its scripted action when the second game joined, plays {want} in the joiner's game too ({} ms into it when the joiner began it, turned {yaw:.1} degrees from the host's{eyes})",
            LATE_SCRIPTED.1,
            c.slag.map_or("-".to_string(), |l| l.to_string())
        ))
    }

    fn check_world(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "world";
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the world is not ready in both games: host {:?}, client {:?}",
                    r.players[0].app.world_stats(),
                    r.players[1].app.world_stats()
                )
            },
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;
        let listed = self.players[0].app.world().list().len();
        let m = self.players[1]
            .app
            .world_stats()
            .matched
            .ok_or_else(|| fail(step, "the client never matched its entities"))?;
        if listed == 0 || m.matched == 0 {
            return Err(fail(
                step,
                format!("nothing to share: {listed} listed, {} matched", m.matched),
            ));
        }
        self.say(&format!(
            "both games share the world: the host listed {listed}, the client matched {} ({} of its own and {} of the host's left over, {} ties)",
            m.matched, m.client_left, m.host_left, m.ties
        ));

        // HM-370: every physics prop the host's game made after load and
        // shared as a spawn (a template's, like a2_headcrabs_tunnel's
        // shotgun bar in a misc_debris folder) must be in the client's game.
        let spawned: Vec<(u32, String, String)> = self.players[0]
            .app
            .world()
            .entries()
            .iter()
            .filter(|(_, e)| !e.state.has(flags::REMOVED))
            .filter_map(|(id, e)| {
                e.state
                    .spawn
                    .as_ref()
                    .filter(|s| s.class.starts_with("prop_physics"))
                    .map(|s| (*id, s.name.clone(), s.model.clone()))
            })
            .collect();
        let mut seen = Vec::new();
        for (id, name, model) in &spawned {
            let until = Instant::now() + opts.reply;
            loop {
                let (has, known) = self.winfo(1, *id, step, opts.reply)?;
                if has || known & flags::REMOVED != 0 {
                    break;
                }
                if Instant::now() >= until {
                    return Err(fail(
                        step,
                        format!("the host shared prop {id} {name} ({model}) as a spawn, but the client's game never made it"),
                    ));
                }
                self.run(step, Duration::from_millis(200))?;
            }
            seen.push(format!(
                "{id} {}",
                if name.is_empty() {
                    model.as_str()
                } else {
                    name
                }
            ));
        }
        self.say(&format!(
            "spawned props the host shared, all in the client's game: {}",
            if seen.is_empty() {
                "none".to_string()
            } else {
                seen.join(", ")
            }
        ));

        // A prop both games have, best with a name only it has, so the host
        // game can remove it the way a map does (`ent_fire <name> kill`).
        let list = self.players[0].app.world().list().to_vec();
        let unique =
            |name: &str| !name.is_empty() && list.iter().filter(|l| l.name == name).count() == 1;
        let mut picks: Vec<&hlamp_net::Listed> = list
            .iter()
            .filter(|l| l.class.starts_with("prop_physics"))
            .collect();
        picks.sort_by_key(|l| (!unique(&l.name), l.id));
        picks.extend(
            list.iter()
                .filter(|l| l.class.starts_with("prop_") && !l.class.starts_with("prop_physics")),
        );
        let mut target = None;
        for l in picks.into_iter().take(12) {
            let (host_has, _) = self.winfo(0, l.id, step, opts.reply)?;
            let (client_has, _) = self.winfo(1, l.id, step, opts.reply)?;
            if host_has && client_has {
                target = Some(l.clone());
                break;
            }
        }
        let target = target.ok_or_else(|| fail(step, "no prop that both games have"))?;
        let before = (
            self.players[1].app.world_stats(),
            self.players[0].app.world_stats(),
        );
        let how = if unique(&target.name) {
            self.players[0]
                .app
                .command(&format!("ent_fire {} kill", target.name));
            format!("ent_fire {} kill", target.name)
        } else {
            // No name to fire at: the addon removes it in the host's game.
            self.players[0].app.command(&hlamp_check::world::do_command(
                target.id,
                &hlamp_net::Action::Remove,
                None,
            ));
            "hlamp_wdo remove".to_string()
        };
        let id = target.id;
        // A prop has a first rest already (HM-73): count from there.
        let ver0 = self.players[0].app.world().get(id).map_or(0, |e| e.ver);
        self.say(&format!(
            "removing {} {} (id {id}) in the host game with {how}",
            target.class,
            if target.name.is_empty() {
                "-"
            } else {
                &target.name
            }
        ));
        self.until(
            step,
            opts.reply,
            &|_| format!("the host's world never marked entity {id} removed"),
            &|r| {
                r.players[0]
                    .app
                    .world()
                    .get(id)
                    .is_some_and(|e| e.state.has(flags::REMOVED))
            },
        )?;
        let until = Instant::now() + opts.reply;
        loop {
            let (has, known) = self.winfo(1, id, step, opts.reply)?;
            if !has && known & flags::REMOVED != 0 {
                break;
            }
            if Instant::now() >= until {
                return Err(fail(step, format!("the client game still has entity {id}")));
            }
            self.run(step, Duration::from_millis(200))?;
        }
        // Give anything coming back time to arrive.
        self.run(step, Duration::from_secs(2))?;
        let after = (
            self.players[1].app.world_stats(),
            self.players[0].app.world_stats(),
        );
        let ver = self.players[0].app.world().get(id).map_or(0, |e| e.ver);
        // HM-185 (as HM-59): only requests for the removed entity count. The
        // map keeps playing meanwhile: on a2_quarantine_entrance the host
        // reaches its first checkpoint about now, the client's player is
        // moved into a trigger there and its touch goes to the host as a
        // request of its own. Anything the host applied to the removed
        // entity shows in its version, checked below.
        let asked = after.0.asked_for(id) - before.0.asked_for(id);
        if asked != 0 {
            return Err(fail(
                step,
                format!(
                    "something came back: the client sent {asked} request(s) for entity {id} ({})",
                    after.0.asked.get(&id).map_or("", |a| a.1.as_str())
                ),
            ));
        }
        let others: Vec<String> = after
            .0
            .asked
            .iter()
            .filter(|(k, a)| **k != id && a.0 > before.0.asked_for(**k))
            .map(|(k, a)| format!("{k} ({})", a.1))
            .collect();
        if ver != ver0 + 1 {
            return Err(fail(
                step,
                format!(
                    "entity {id} changed {} times in the host's world, not once",
                    ver - ver0
                ),
            ));
        }
        let echoes = after.0.echoes - before.0.echoes;
        let others = if others.is_empty() {
            String::new()
        } else {
            format!(
                "; the client's player asked about other things meanwhile: {}",
                others.join(", ")
            )
        };
        Ok(format!(
            "world: {listed} listed, {} matched; entity {id} removed in the host game was removed in the client game, nothing came back ({echoes} echo(es) stopped by the client app{others})",
            m.matched
        ))
    }

    /// The authority step (HM-41): an output fired in the client's game by
    /// its own logic (no player activator) is local drift: no request, the
    /// host's world doesn't change. The same output fired by the client's
    /// player from too far is refused by the host and put back; fired next
    /// to the entity, the host's game does it.
    fn check_authority(&mut self, opts: &Options) -> Result<String, Failure> {
        let step = "authority";
        let out = "OnUser1";
        let client_at = self.players[1]
            .pose
            .ok_or_else(|| fail(step, "no pose from the client game"))?
            .pose
            .head
            .pos;
        let dist =
            |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt();
        // A prop both games have, well out of a press's reach of the client
        // player, that nothing has changed yet.
        let world = self.players[0].app.world().clone();
        let mut picks: Vec<(u32, [f32; 3], String)> = world
            .list()
            .iter()
            // (Since HM-73 a prop's first rest is a state: version 1 at most.)
            .filter(|l| {
                l.class.starts_with("prop_physics") && world.get(l.id).is_none_or(|e| e.ver <= 1)
            })
            .filter_map(|l| {
                let p = world.place_of(l.id)?;
                (dist(p, client_at) > 2.0 * hlamp_app::world::REACH_USE)
                    .then(|| (l.id, p, l.class.clone()))
            })
            .collect();
        picks.sort_by(|a, b| {
            dist(a.1, client_at)
                .partial_cmp(&dist(b.1, client_at))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut target = None;
        for (id, p, class) in picks.into_iter().take(12) {
            let (host_has, _) = self.winfo(0, id, step, opts.reply)?;
            let (client_has, _) = self.winfo(1, id, step, opts.reply)?;
            if host_has && client_has {
                target = Some((id, p, class));
                break;
            }
        }
        let (id, at, class) =
            target.ok_or_else(|| fail(step, "no far prop that both games have"))?;
        for i in 0..2 {
            self.players[i]
                .app
                .command(&format!("hlamp_whook {id} {out}"));
        }
        self.run(step, Duration::from_millis(500))?;
        let stats = |r: &Rig| {
            (
                r.players[1].app.world_stats(),
                r.players[0].app.world_stats(),
            )
        };
        let ver0 = self.players[0].app.world().get(id).map_or(0, |e| e.ver);
        // Changes since the step began (a first rest, HM-73, isn't one).
        let ver = |r: &Rig| r.players[0].app.world().get(id).map_or(0, |e| e.ver) - ver0;
        // HM-81: what the output itself does in the host's world. The host's
        // own physics may still write the prop a new rest (it settles or is
        // nudged) at any time, which bumps `ver` without any request; only
        // FIRED is what a fired OnUser1 changes, so that is what is checked.
        let fired_now = |r: &Rig| {
            r.players[0]
                .app
                .world()
                .get(id)
                .is_some_and(|e| e.state.has(flags::FIRED))
        };
        let fired0 = fired_now(self);
        if fired0 {
            return Err(fail(
                step,
                format!("entity {id} was already fired in the host's world"),
            ));
        }

        // 1. The client's own logic fires it: drift, nothing sent.
        let before = stats(self);
        self.players[1]
            .app
            .command(&format!("hlamp_wtest {id} {out} world"));
        self.until(
            step,
            opts.reply,
            &|r| format!("the client never counted local drift: {:?}", stats(r).0),
            &|r| stats(r).0.drift > before.0.drift,
        )?;
        self.run(step, Duration::from_secs(2))?;
        let after = stats(self);
        // HM-59: only requests for this prop count; the client's player may
        // ask about other things meanwhile (it is still playing the map).
        let asked = after.0.asked_for(id) - before.0.asked_for(id);
        if asked != 0 || fired_now(self) {
            return Err(fail(
                step,
                format!(
                    "the client's own logic reached the host: {asked} request(s) for entity {id}, \
                     which the host's world {} fired ({} change(s) since the step began)",
                    if fired_now(self) { "has" } else { "hasn't" },
                    ver(self)
                ),
            ));
        }
        let others: Vec<String> = after
            .0
            .asked
            .iter()
            .filter(|(k, a)| **k != id && a.0 > before.0.asked_for(**k))
            .map(|(k, a)| format!("{k} ({})", a.1))
            .collect();
        let drift = after.0.drift - before.0.drift;

        // 2. The client's player, too far away: refused, put back.
        let before = stats(self);
        self.players[1]
            .app
            .command(&format!("hlamp_wtest {id} {out} player"));
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the host never refused the far request: client {:?}, host {:?}",
                    stats(r).0,
                    stats(r).1
                )
            },
            &|r| {
                let (c, h) = stats(r);
                h.refused > before.1.refused && c.restored > before.0.restored
            },
        )?;
        let applied = stats(self).1.applied - before.1.applied;
        if fired_now(self) || applied != 0 {
            return Err(fail(
                step,
                format!(
                    "the far request changed entity {id}: the host applied {applied} request(s), \
                     the host's world {} it fired ({} change(s) since the step began)",
                    if fired_now(self) { "has" } else { "hasn't" },
                    ver(self)
                ),
            ));
        }
        let settled = ver(self);
        let far = dist(at, client_at);

        // 3. Next to it: the host's game does it. The player is put next to
        // the prop and the press sent once it is there (a player can slide
        // or drop after `setpos`, so it is not waited on to stand still); a
        // press the host still finds too far is tried again, up to 3 times.
        let before = stats(self);
        let fired = |r: &Rig| {
            r.players[0]
                .app
                .world()
                .get(id)
                .is_some_and(|e| e.state.has(flags::FIRED))
        };
        let mut tries = 0;
        let mut now = client_at;
        while !fired(self) {
            tries += 1;
            if tries > 3 {
                return Err(fail(
                    step,
                    format!(
                        "the host's world never took the near request (the player was {:.0} units away): client {:?}, host {:?}",
                        dist(at, now),
                        stats(self).0,
                        stats(self).1
                    ),
                ));
            }
            let at = self.players[0].app.world().place_of(id).unwrap_or(at);
            let near = |r: &Rig| {
                r.players[1]
                    .pose
                    .is_some_and(|p| dist(at, p.pose.head.pos) < 0.6 * hlamp_app::world::REACH_USE)
            };
            // HM-59: the host's checkpoint can move the client player away
            // again (`hlamp_tp`) just after `setpos`: put it there again,
            // up to 3 times, until it stays next to the prop.
            let mut moves = 0;
            loop {
                moves += 1;
                self.players[1].app.command(&format!(
                    "{} {:.2} {:.2} {:.2}",
                    opts.setpos,
                    at[0] + 48.0,
                    at[1],
                    at[2] + LIFT
                ));
                let wait = if moves < 3 {
                    Duration::from_secs(5).min(opts.reply)
                } else {
                    opts.reply
                };
                let placed = self.until(
                    step,
                    wait,
                    &|_| {
                        format!(
                            "`{}` never put the client player next to entity {id} ({moves} tries)",
                            opts.setpos
                        )
                    },
                    &near,
                );
                if placed.is_ok() {
                    // Let the host hear the new place (poses go every
                    // 1/30 s); still there after it, or put it back.
                    self.run(step, Duration::from_millis(400))?;
                    if near(self) {
                        break;
                    }
                }
                if moves >= 3 {
                    placed?;
                    return Err(fail(
                        step,
                        format!(
                            "the client player didn't stay next to entity {id} ({moves} tries)"
                        ),
                    ));
                }
            }
            now = self.players[1].pose.map(|p| p.pose.head.pos).unwrap_or(now);
            let refused = stats(self).1.refused;
            self.players[1]
                .app
                .command(&format!("hlamp_wtest {id} {out} player"));
            self.until(
                step,
                opts.reply,
                &|r| {
                    format!(
                        "no answer to the near request: client {:?}, host {:?}",
                        stats(r).0,
                        stats(r).1
                    )
                },
                &|r| fired(r) || stats(r).1.refused > refused,
            )?;
        }
        let after = stats(self);
        // Back where the client player started, for the steps that follow.
        self.players[1].app.command(&format!(
            "{} {:.2} {:.2} {:.2}",
            opts.setpos,
            client_at[0],
            client_at[1],
            client_at[2] - EYE_HEIGHT + LIFT
        ));
        self.run(step, Duration::from_millis(300))?;
        self.until_still(step, opts.reply)?;
        Ok(format!(
            "authority: {class} {id}: fired by the client's own logic, {drift} local drift and no request{}; \
             by its player {far:.0} units away, refused by the host and put back \
             (the host's own physics wrote it {settled} new state(s) meanwhile); \
             by its player {:.0} units away, {} request(s) in {tries} tr{}, done by the host's game",
            if others.is_empty() {
                String::new()
            } else {
                format!(" (meanwhile its player asked about {})", others.join(", "))
            },
            dist(at, now),
            after.0.asked_for(id) - before.0.asked_for(id),
            if tries == 1 { "y" } else { "ies" }
        ))
    }

    /// Dumps both games; each must draw exactly the other players, the
    /// other real player where its `POSE` says it stands, and each bot near
    /// its pattern. Returns (worst player distance, worst bot distance).
    /// Puts game `i`'s player at `at` (its feet) and waits until its eyes
    /// are near there, then a moment more.
    fn put(
        &mut self,
        i: usize,
        step: &'static str,
        at: [f32; 3],
        opts: &Options,
    ) -> Result<(), Failure> {
        self.players[i].app.command(&format!(
            "{} {:.2} {:.2} {:.2}",
            opts.setpos, at[0], at[1], at[2]
        ));
        let want = [at[0], at[1]];
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "`{}` never moved the {} player to {:.0} {:.0} {:.0} (its head is at {:?})",
                    opts.setpos,
                    r.players[i].label,
                    at[0],
                    at[1],
                    at[2],
                    r.players[i].pose.map(|p| p.pose.head.pos)
                )
            },
            &|r| {
                r.players[i].pose.is_some_and(|p| {
                    let h = p.pose.head.pos;
                    ((h[0] - want[0]).powi(2) + (h[1] - want[1]).powi(2)).sqrt() < 64.0
                })
            },
        )?;
        // The fall to the floor, in game time.
        self.wait_game(step, Duration::from_millis(500))
    }

    /// How far apart the two players' heads are: across the floor, and up.
    fn heads_apart(&self) -> Option<(f32, f32)> {
        let a = self.players[0].pose?.pose.head.pos;
        let b = self.players[1].pose?.pose.head.pos;
        Some((
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt(),
            (a[2] - b[2]).abs(),
        ))
    }

    /// HM-46: after the host's level change its game, once it has loaded
    /// and listed the new map, is held still until the client's game has
    /// loaded it too: the host's game time and a test enemy made there
    /// stand still meanwhile, and both games are let go within a second of
    /// each other. Returns what it saw.
    fn check_hold(&mut self, step: &'static str, opts: &Options) -> Result<String, Failure> {
        // A test enemy this far beside the host's player, on the floor.
        const NPC_OFF: [f32; 3] = [160.0, 0.0, 2.0];
        // `host_timescale 0` is taken as 0.001 (HM-46 runs): a held game
        // runs one frame (1/90 s) about every 11 s. Allowed: one frame, and
        // game time at most 1/500 of the time held.
        const FRAME: f32 = 0.012;
        const RATE: f32 = 1.0 / 500.0;
        // What the enemy may move in a few such frames.
        const NPC_SLACK: f32 = 4.0;
        self.until(
            step,
            opts.load,
            &|r| {
                format!(
                    "the host's game was never held after the level change: host {:?}, client {:?}",
                    r.players[0].app.state(),
                    r.players[1].app.state()
                )
            },
            &|r| r.players[0].app.is_held(),
        )?;
        let (Some(held_at), _) = self.players[0].app.last_hold() else {
            return Err(fail(
                step,
                "the host's game is held but says not since when",
            ));
        };
        let num = |t: &protocol::Tagged, k: &str| t.get(k).and_then(|v| v.parse::<f32>().ok());
        let npc_at = |t: &protocol::Tagged| -> Option<[f32; 3]> {
            let v: Vec<f32> = t
                .get("npc")?
                .split(',')
                .map(|x| x.parse().ok())
                .collect::<Option<Vec<f32>>>()?;
            (v.len() == 3).then(|| [v[0], v[1], v[2]])
        };
        let dist = |a: [f32; 3], b: [f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        let spot = self.ask(0, "hlamp_spot hold", "SPOT", None, step, opts.reply)?;
        let at = spot
            .get("at")
            .and_then(|v| protocol::parse_transform(v).ok().flatten())
            .ok_or_else(|| fail(step, "the host's game did not say where its player is"))?;
        let p = [
            at.pos[0] + NPC_OFF[0],
            at.pos[1] + NPC_OFF[1],
            at.pos[2] + NPC_OFF[2],
        ];
        let made = self.ask(
            0,
            &format!(
                "hlamp_testnpc npc_headcrab {:.1} {:.1} {:.1}",
                p[0], p[1], p[2]
            ),
            "TESTNPC",
            None,
            step,
            opts.reply,
        )?;
        if made.get("ok") != Some("1") {
            return Err(fail(step, "the host's game could not make the test enemy"));
        }
        // The first look is a moment later: a new enemy drops to the floor
        // as it is made, and the hold may let one frame by as it begins.
        self.run(step, Duration::from_millis(500))?;
        let first = self.ask(0, "hlamp_time", "TIME", None, step, opts.reply)?;
        let (Some(t0), Some(n0)) = (num(&first, "t"), npc_at(&first)) else {
            return Err(fail(step, format!("unreadable TIME line: {first:?}")));
        };
        if !self.players[0].app.is_held() {
            return Err(fail(
                step,
                "the host's game was let go before the client's game had loaded",
            ));
        }
        let thinks0 = num(&first, "thinks").unwrap_or(0.0);
        let first_at = Instant::now();
        let mut looks = 0;
        let (mut worst_t, mut worst_n, mut worst_thinks) = (0.0f32, 0.0f32, 0.0f32);
        while self.players[0].app.is_held() {
            if held_at.elapsed() > opts.load {
                return Err(fail(
                    step,
                    format!(
                        "the host's game was still held {}s after the level change",
                        opts.load.as_secs()
                    ),
                ));
            }
            self.run(step, Duration::from_millis(1000))?;
            if !self.players[0].app.is_held() {
                break;
            }
            // Sent while held: the game answers before any let-go after it.
            let t = self.ask(0, "hlamp_time", "TIME", None, step, opts.reply)?;
            let (Some(tt), Some(nn)) = (num(&t, "t"), npc_at(&t)) else {
                return Err(fail(step, format!("unreadable TIME line: {t:?}")));
            };
            let allowed = FRAME + first_at.elapsed().as_secs_f32() * RATE;
            worst_t = worst_t.max((tt - t0).abs());
            worst_n = worst_n.max(dist(nn, n0));
            worst_thinks = worst_thinks.max(num(&t, "thinks").unwrap_or(0.0) - thinks0);
            looks += 1;
            if (tt - t0).abs() > allowed || worst_n > NPC_SLACK {
                return Err(fail(
                    step,
                    format!(
                        "the host's game went on while held: game time {t0:.3} -> {tt:.3} (at most {allowed:.3} allowed), the test enemy moved {:.1} units",
                        dist(nn, n0)
                    ),
                ));
            }
        }
        // The client's game, held while it waited for the go, is let go too.
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the client's game was not let go after the host's: {:?}",
                    r.players[1].app.last_hold()
                )
            },
            &|r| {
                matches!(r.players[1].app.last_hold(), (_, Some(rel)) if rel >= held_at)
                    && !r.players[1].app.is_held()
            },
        )?;
        let (_, Some(host_go)) = self.players[0].app.last_hold() else {
            return Err(fail(step, "the host's game was let go but says not when"));
        };
        let (client_held, Some(client_go)) = self.players[1].app.last_hold() else {
            return Err(fail(step, "the client's game says not when it was let go"));
        };
        let apart = if host_go > client_go {
            host_go - client_go
        } else {
            client_go - host_go
        };
        if apart > Duration::from_secs(1) {
            return Err(fail(
                step,
                format!("the games were let go {:.2}s apart", apart.as_secs_f32()),
            ));
        }
        let held_for = host_go.duration_since(held_at).as_secs_f32();
        let client_held = client_held
            .filter(|t| *t >= held_at)
            .map(|t| format!("{:.1}s", client_go.duration_since(t).as_secs_f32()))
            .unwrap_or_else(|| "not at all".into());
        // Afterwards game time goes on, and the enemy with it.
        self.run(step, Duration::from_millis(1500))?;
        let after = self.ask(0, "hlamp_time", "TIME", None, step, opts.reply)?;
        let t1 = num(&after, "t").unwrap_or(t0);
        let moved = npc_at(&after).map(|n| dist(n, n0));
        self.players[0].app.command("ent_fire hlamp_testnpc Kill");
        if t1 < t0 + 0.5 {
            return Err(fail(
                step,
                format!("the host's game time did not go on after the hold: {t0:.3} -> {t1:.3}"),
            ));
        }
        let line = format!(
            "hold: the host's game was held still {held_for:.1}s after loading until the client's had loaded (the client's game held {client_held}); in {looks} looks over {:.1}s its game time stayed at {t0:.2} (moved at most {worst_t:.3}s, the script's think ran {worst_thinks:.0} times) and the test enemy stood still (at most {worst_n:.2} units); both were let go {} ms apart; then game time went on ({t1:.2}) and the enemy moved {}",
            first_at.elapsed().as_secs_f32(),
            apart.as_millis(),
            moved.map_or("(gone)".to_string(), |m| format!("{m:.0} units"))
        );
        self.say(&line);
        Ok(line)
    }

    /// HM-34: level changes, checkpoints and respawn (see the module doc).
    fn check_levels(&mut self, opts: &Options) -> Result<String, Failure> {
        // The forward level change of a2_quarantine_entrance and where it
        // leads (docs/research/chapter.md; HM-34's runs).
        const TO_TUNNELS: [f32; 3] = [-3413.0, 3196.0, 28.0];
        const NEXT: &str = "a2_pistol";
        // Open floor in a2_pistol (HM-32's runs): where the host stands at
        // the checkpoint, and where the client waits.
        const HOST_AT: [f32; 3] = [450.0, 650.0, 336.0];
        const CLIENT_AT: [f32; 3] = [600.0, 650.0, 336.0];
        // A player's eyes after a move or a teleport may differ this much
        // from the other's (the floor under them, standing up).
        const SAME_SPOT: f32 = 16.0;
        // How far a door or prop may shift in the client's game around the
        // respawn: resting props still follow the host's small settles.
        const MOVED_MAX: f32 = 16.0;
        if !opts.world {
            return Err(fail("level change", "--levels needs --world"));
        }

        // 1. The client's player is hurt a little, so each game's health
        // is its own.
        let step = "level change";
        self.players[1].app.command("hlamp_whurt 11 0");
        self.run(step, Duration::from_millis(500))?;
        let (hp_host, _) = self.player_health(0, step, opts)?;
        let (hp_client, _) = self.player_health(1, step, opts)?;
        let gen0 = self.players[0].app.world().gen();
        self.say(&format!(
            "health before the level change: host {hp_host:?}, client {hp_client:?}; map generation {gen0}"
        ));

        // 2. The host's player walks into the level change.
        let t0 = Instant::now();
        self.players[0].app.command(&format!(
            "{} {:.2} {:.2} {:.2}",
            opts.setpos, TO_TUNNELS[0], TO_TUNNELS[1], TO_TUNNELS[2]
        ));
        // HM-46: the host's game waits, held still, for the client's.
        let hold = self.check_hold(step, opts)?;
        self.until(
            step,
            opts.load,
            &|r| {
                let s: Vec<String> = r
                    .players
                    .iter()
                    .map(|p| format!("the {} is {:?}", p.label, p.app.state()))
                    .collect();
                format!("the games did not both go to {NEXT}: {}", s.join(", "))
            },
            &|r| r.players.iter().all(|p| p.running(NEXT)),
        )?;
        let took = t0.elapsed().as_secs_f32();
        self.until(
            step,
            opts.load,
            &|r| {
                format!(
                    "the world did not come back in {NEXT}: host {:?}, client {:?}",
                    r.players[0].app.world_stats().ready,
                    r.players[1].app.world_stats().ready
                )
            },
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().gen() == r.players[0].app.world().gen()
            },
        )?;
        let gen1 = self.players[0].app.world().gen();
        if gen1 <= gen0 {
            return Err(fail(
                step,
                format!("the host's map generation stayed {gen0} after the level change"),
            ));
        }
        self.run(step, opts.join_after)?;
        self.until_drawn(step, opts.reply)?;
        self.until_still(step, opts.reply)?;
        self.run(step, check::SETTLE)?;
        let (worst, _) = self.check_drawn(step, opts.reply)?;
        let (hp_host1, _) = self.player_health(0, step, opts)?;
        let (hp_client1, _) = self.player_health(1, step, opts)?;
        if hp_host1 != hp_host || hp_client1 != hp_client {
            return Err(fail(
                step,
                format!(
                    "health changed across the level change: host {hp_host:?} -> {hp_host1:?}, client {hp_client:?} -> {hp_client1:?}"
                ),
            ));
        }
        let (flat, up) = self.heads_apart().unwrap_or((f32::INFINITY, 0.0));
        if flat > SAME_SPOT * 4.0 {
            return Err(fail(
                step,
                format!("the client's player arrived {flat:.0} units from the host's"),
            ));
        }
        let first = format!(
            "level change: both games went to {NEXT} in {took:.0}s (map generation {gen0} -> {gen1}), each player kept its health ({hp_host:?} and {hp_client:?}), the client arrived {flat:.1} units from the host ({up:.1} up), each drew the other within {worst:.2} units; {hold}"
        );
        self.say(&first);

        // 3. A checkpoint: the host's game autosaves where its player
        // stands, and the client's player is moved there.
        let step = "checkpoint";
        self.put(0, step, HOST_AT, opts)?;
        self.put(1, step, CLIENT_AT, opts)?;
        self.until_still(step, opts.reply)?;
        let cp_before = self.players[0]
            .app
            .world()
            .checkpoint()
            .map(|c| c.ver)
            .unwrap_or(0);
        self.players[0].app.command("ent_fire @autosave Save");
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the client's player was not moved to the host's (heads {:?} apart; host checkpoint {:?})",
                    r.heads_apart(),
                    r.players[0].app.world().checkpoint().map(|c| c.name.clone())
                )
            },
            &|r| {
                r.players[0]
                    .app
                    .world()
                    .checkpoint()
                    .is_some_and(|c| c.ver != cp_before)
                    && r
                        .heads_apart()
                        .is_some_and(|(flat, up)| flat < SAME_SPOT && up < SAME_SPOT)
            },
        )?;
        self.run(step, Duration::from_secs(1))?;
        let cp = self.players[0].app.world().checkpoint().cloned();
        let (flat, up) = self.heads_apart().unwrap_or((0.0, 0.0));
        let second = format!(
            "checkpoint: {} reached in the host's game moved the client's player to {flat:.1} units from the host's ({up:.1} up)",
            cp.as_ref().map_or("?", |c| c.name.as_str())
        );
        self.say(&second);

        // 4. The client's player is killed: it comes back at the checkpoint
        // with full health, and nothing loads in either game.
        let step = "respawn";
        self.put(1, step, CLIENT_AT, opts)?;
        self.until_still(step, opts.reply)?;
        // Doors and props in the client's game, to compare afterwards.
        let ids: Vec<u32> = self.players[1]
            .app
            .world()
            .list()
            .iter()
            .filter(|l| {
                l.class.starts_with("prop_door_rotating")
                    || l.class.starts_with("func_door")
                    || l.class == "prop_physics"
            })
            .map(|l| l.id)
            .take(12)
            .collect();
        let mut before = Vec::new();
        for id in &ids {
            before.push(self.winfo_all(1, *id, step, opts.reply)?);
        }
        let joins = (self.players[0].joins, self.players[1].joins);
        let gens = (
            self.players[0].app.world().gen(),
            self.players[1].app.world().gen(),
        );
        self.players[1].app.command("hlamp_whurt 500 0");
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the client's player did not come back at the checkpoint (heads {:?} apart)",
                    r.heads_apart()
                )
            },
            &|r| {
                r.heads_apart()
                    .is_some_and(|(flat, up)| flat < SAME_SPOT && up < SAME_SPOT)
            },
        )?;
        self.run(step, Duration::from_secs(2))?;
        let (hp, _) = self.player_health(1, step, opts)?;
        if hp != Some(100) {
            return Err(fail(
                step,
                format!("the client's player came back with {hp:?} health, not 100"),
            ));
        }
        let joins_after = (self.players[0].joins, self.players[1].joins);
        if joins_after != joins {
            return Err(fail(
                step,
                format!(
                    "a game loaded a map when the client's player died: loads {joins:?} -> {joins_after:?}"
                ),
            ));
        }
        for p in &self.players {
            if !p.running(NEXT) {
                return Err(fail(
                    step,
                    format!("the {} is {:?} after the respawn", p.label, p.app.state()),
                ));
            }
        }
        let gens_after = (
            self.players[0].app.world().gen(),
            self.players[1].app.world().gen(),
        );
        if gens_after != gens {
            return Err(fail(
                step,
                format!("the map generation changed with the respawn: {gens:?} -> {gens_after:?}"),
            ));
        }
        let mut same = 0;
        for (id, b) in ids.iter().zip(&before) {
            let a = self.winfo_all(1, *id, step, opts.reply)?;
            let at = |t: &protocol::Tagged| {
                t.get("at")
                    .and_then(|v| protocol::parse_transform(v).ok().flatten())
            };
            let moved = match (at(b), at(&a)) {
                (Some(x), Some(y)) => apart(&x, &y),
                (None, None) => 0.0,
                _ => f32::INFINITY,
            };
            if a.get("valid") != b.get("valid")
                || a.get("known") != b.get("known")
                || a.get("door") != b.get("door")
                || moved > MOVED_MAX
            {
                return Err(fail(
                    step,
                    format!(
                        "entity {id} changed in the client's game with the respawn (moved {moved:.2}): {:?} -> {:?}",
                        b.get("at"),
                        a.get("at")
                    ),
                ));
            }
            same += 1;
        }
        let third = format!(
            "respawn: the client's player killed by console came back with {hp:?} health at the checkpoint, no game loaded anything, map generation stayed {}, and {same} doors and props in the client's game were unchanged",
            gens.0
        );
        self.say(&third);
        Ok(format!("{first}; {second}; {third}"))
    }

    /// A route's soft failure (HM-36): a game that closed ends the run; any
    /// other failure (a player that couldn't be put somewhere, a puzzle the
    /// host never had solved) becomes one of the step's problems and the
    /// route goes on.
    fn soft(&mut self, r: Result<(), Failure>, problems: &mut Vec<String>) -> Result<(), Failure> {
        match r {
            Ok(()) => Ok(()),
            Err(f) if !(self.alive)() => Err(f),
            Err(f) => {
                problems.push(f.reason);
                Ok(())
            }
        }
    }

    /// HM-102: [`Self::soft`] for a result with a value: `None` when the
    /// failure became one of the step's problems.
    fn soft_get<T>(
        &mut self,
        r: Result<T, Failure>,
        problems: &mut Vec<String>,
    ) -> Result<Option<T>, Failure> {
        match r {
            Ok(v) => Ok(Some(v)),
            Err(f) => self.soft(Err(f), problems).map(|()| None),
        }
    }

    /// Puts game `i`'s player at `at` (its feet) for a route, trying a few
    /// spots around it when one doesn't take (a wall, a drop).
    fn route_put(&mut self, i: usize, at: [f32; 3], opts: &Options) -> Result<(), Failure> {
        let step = "chapter";
        let mut last = None;
        for (dx, dy) in [
            (0.0f32, 0.0f32),
            (40.0, 0.0),
            (-40.0, 0.0),
            (0.0, 40.0),
            (0.0, -40.0),
        ] {
            let p = [at[0] + dx, at[1] + dy, at[2] + LIFT];
            match self.put(i, step, p, opts) {
                Ok(()) => {
                    let z = self.players[i]
                        .pose
                        .map(|q| q.pose.head.pos[2])
                        .unwrap_or(f32::MIN);
                    if z >= p[2] + EYE_HEIGHT - 160.0 {
                        return Ok(());
                    }
                    last = Some(fail(
                        step,
                        format!(
                            "the {} player fell from {:.0} {:.0} {:.0} (head at z {z:.0})",
                            self.players[i].label, p[0], p[1], p[2]
                        ),
                    ));
                }
                Err(f) if !(self.alive)() => return Err(f),
                Err(f) => last = Some(f),
            }
        }
        Err(last.expect("tried every spot"))
    }

    /// Moves the bots' patterns to the host player's head.
    fn bots_follow(&mut self) {
        if let Some(head) = self.players[0].pose.map(|p| p.pose.head.pos) {
            for b in &mut self.bots {
                b.set_anchor(head);
            }
        }
    }

    /// Solves the shared puzzles named `pattern` in `who`'s game, as its
    /// player (HM-33's console steps), or with `press` presses the shared
    /// buttons of that name (HM-30), and waits for the host's state. The
    /// player is put next to each one first when it is more than 200 units
    /// away (the host checks a client's request against its player's place).
    fn route_solve(
        &mut self,
        who: Who,
        pattern: &str,
        press: bool,
        opts: &Options,
        problems: &mut Vec<String>,
    ) -> Result<Vec<String>, Failure> {
        let step = "chapter";
        let s = who.index();
        // The map's entities, and what the host's game made (a template's
        // wheel, spawned when the map loads after a level change).
        let world = self.players[0].app.world();
        let list: Vec<hlamp_net::world::Listed> = world
            .list()
            .iter()
            .cloned()
            .chain(world.entries().iter().filter_map(|(id, e)| {
                e.state.spawn.as_ref().map(|sp| hlamp_net::world::Listed {
                    id: *id,
                    class: sp.class.clone(),
                    name: sp.name.clone(),
                    pos: [0; 3],
                })
            }))
            .filter(|l| {
                let kind = if press {
                    hlamp_check::world::press_output(&l.class)
                } else {
                    hlamp_check::world::puzzle_kind(&l.class)
                };
                kind.is_some() && route::name_matches(pattern, &l.name)
            })
            .collect();
        if list.is_empty() {
            let what = if press { "button" } else { "puzzle" };
            problems.push(format!("no shared {what} named {pattern} in this map"));
            return Ok(Vec::new());
        }
        let state = |r: &Rig, id: u32| {
            r.players[0]
                .app
                .world()
                .get(id)
                .map(|e| e.state.clone())
                .unwrap_or_default()
        };
        let mut done = Vec::new();
        for l in list {
            let id = l.id;
            let kind = if press {
                "press"
            } else {
                hlamp_check::world::puzzle_kind(&l.class).unwrap_or("-")
            };
            // Wire paths are checked within 2,048 units of the player.
            if kind != "path" {
                if let Some(at) = self.players[0].app.world().place_of(id) {
                    let far = self.players[s].pose.map_or(f32::INFINITY, |p| {
                        let h = p.pose.head.pos;
                        ((h[0] - at[0]).powi(2) + (h[1] - at[1]).powi(2)).sqrt()
                    });
                    if far > 200.0 {
                        let r = self.route_put(s, [at[0] + 40.0, at[1], at[2]], opts);
                        self.soft(r, problems)?;
                    }
                }
            }
            let fire = |r: &mut Rig, cmd: String| r.players[s].app.command(&cmd);
            let r = match kind {
                "press" => {
                    let out = hlamp_check::world::press_output(&l.class).unwrap_or("OnIn");
                    let count0 = state(self, id).count;
                    fire(self, format!("hlamp_wtest {id} {out} player"));
                    self.until(
                        step,
                        opts.reply,
                        &|r| {
                            format!(
                                "the host never counted a press of {}: {:?}",
                                l.name,
                                state(r, id)
                            )
                        },
                        &|r| state(r, id).count != count0,
                    )
                }
                "path" => {
                    if state(self, id).has(flags::ON) {
                        continue;
                    }
                    fire(self, format!("hlamp_wtest {id} OnPowerOn player"));
                    self.until(
                        step,
                        opts.reply,
                        &|r| {
                            format!(
                                "the host never had wire path {} powered: {:?}",
                                l.name,
                                state(r, id)
                            )
                        },
                        &|r| state(r, id).has(flags::ON),
                    )
                }
                "handle" => {
                    if state(self, id).has(flags::SOLVED) {
                        continue;
                    }
                    fire(self, format!("hlamp_wturn {id} 0.5 player"));
                    self.wait_game(step, Duration::from_secs(2))?;
                    for v in ["0.95", "1"] {
                        fire(self, format!("hlamp_wturn {id} {v} player"));
                        self.wait_game(step, Duration::from_millis(400))?;
                    }
                    fire(self, format!("hlamp_wtest {id} OnCompletionA player"));
                    self.until(
                        step,
                        opts.reply,
                        &|r| format!("the host's {} was never done: {:?}", l.name, state(r, id)),
                        &|r| state(r, id).has(flags::SOLVED),
                    )
                }
                _ => {
                    if state(self, id).has(flags::SOLVED) {
                        continue;
                    }
                    let out = if kind == "console" {
                        "OnCompleted"
                    } else {
                        "OnHackSuccess"
                    };
                    fire(self, format!("hlamp_wtest {id} {out} player"));
                    self.until(
                        step,
                        opts.reply,
                        &|r| {
                            format!(
                                "the host never had {} {} solved: {:?}",
                                l.class,
                                l.name,
                                state(r, id)
                            )
                        },
                        &|r| state(r, id).has(flags::SOLVED),
                    )
                }
            };
            let before = problems.len();
            self.soft(r, problems)?;
            if problems.len() == before {
                done.push(format!("{} ({id})", l.name));
            }
        }
        Ok(done)
    }

    /// HM-102: `who`'s player shoots the living shared enemies named
    /// `pattern` until each is dead, at part `aim` for `dmg` a shot. A
    /// client's shot is `hlamp_wshoot` (a gun's ray from its player's eyes
    /// on the enemy's puppet; the host's game applies it, and this waits
    /// until it did); the host's player's is `hlamp_wdamage ID DMG player`
    /// in its own game. Before each shot the player is put next to it when
    /// it is more than 200 units away. An enemy still alive after
    /// [`ROUTE_SHOTS`] shots, or after [`ROUTE_MISSES`] misses in a row (a
    /// wall or another enemy in the way), is one of the step's problems.
    fn route_shoot(
        &mut self,
        who: Who,
        pattern: &str,
        aim: &str,
        dmg: u32,
        opts: &Options,
        problems: &mut Vec<String>,
    ) -> Result<Vec<String>, Failure> {
        let step = "chapter";
        let s = who.index();
        let world = self.players[0].app.world();
        let mut list: Vec<(u32, String)> = world
            .list()
            .iter()
            .map(|l| (l.id, l.name.clone()))
            .chain(
                world
                    .entries()
                    .iter()
                    .filter_map(|(id, e)| e.state.spawn.as_ref().map(|sp| (*id, sp.name.clone()))),
            )
            .filter(|(id, name)| {
                route::name_matches(pattern, name) && !world.state_of(*id).has(flags::REMOVED)
            })
            .collect();
        list.sort();
        list.dedup();
        let dead = |h: &NpcInfo| !h.valid || h.hp.is_some_and(|x| x <= 0);
        let mut alive = Vec::new();
        for (id, name) in list {
            let h = self.npc_info(0, id, step, opts)?;
            if h.npc && !dead(&h) {
                alive.push((id, name, h.hp));
            }
        }
        if alive.is_empty() {
            problems.push(format!(
                "no living shared enemy named {pattern} in the host's game: the {who}'s player has nothing to shoot"
            ));
            return Ok(Vec::new());
        }
        let mut done = Vec::new();
        for (id, name, mut hp) in alive {
            let (mut shots, mut misses) = (0u32, 0u32);
            let killed = loop {
                // Next to it first, and again after a miss: the enemy walks,
                // and a player it killed comes back at the checkpoint
                // (chapter2.route, seed 201: every ray from there met a wall).
                if let Some(at) = self.players[0].app.world().place_of(id) {
                    let far = self.players[s].pose.map_or(f32::INFINITY, |p| {
                        let h = p.pose.head.pos;
                        ((h[0] - at[0]).powi(2) + (h[1] - at[1]).powi(2)).sqrt()
                    });
                    if far > 200.0 {
                        let r = self.route_put(s, [at[0] + 40.0, at[1], at[2]], opts);
                        self.soft(r, problems)?;
                    }
                }
                if shots >= ROUTE_SHOTS {
                    problems.push(format!(
                        "enemy {name} ({id}) still lives after the {who}'s {shots} shots at its {aim} (health {hp:?})"
                    ));
                    break false;
                }
                if misses >= ROUTE_MISSES {
                    problems.push(format!(
                        "the {who}'s shots at enemy {name} ({id})'s {aim} keep missing it (the last ray met: {})",
                        self.last_miss
                    ));
                    break false;
                }
                if who == Who::Host {
                    let t = self.ask(
                        0,
                        &format!("hlamp_wdamage {id} {dmg} player"),
                        "WDAMAGE",
                        Some(id),
                        step,
                        opts.reply,
                    );
                    if self.soft_get(t, problems)?.is_none() {
                        break false;
                    }
                    shots += 1;
                    self.wait_game(step, Duration::from_millis(200))?;
                    let h = self.npc_info(0, id, step, opts)?;
                    hp = h.hp;
                    if dead(&h) || self.players[0].app.world().state_of(id).has(flags::REMOVED) {
                        break true;
                    }
                    continue;
                }
                let t = self.ask(
                    1,
                    &format!("hlamp_wshoot {id} {aim} {dmg}"),
                    "WSHOT",
                    Some(id),
                    step,
                    opts.reply,
                );
                let Some(t) = self.soft_get(t, problems)? else {
                    break false;
                };
                if t.get("ok") != Some("1") {
                    misses += 1;
                    self.last_miss = format!(
                        "{} at {} (from {} to {})",
                        t.get("ent").unwrap_or("-"),
                        t.get("at").unwrap_or("-"),
                        t.get("from").unwrap_or("-"),
                        t.get("to").unwrap_or("-")
                    );
                    self.wait_game(step, Duration::from_millis(300))?;
                    continue;
                }
                misses = 0;
                shots += 1;
                let r = self.shot_applied(id, hp, step, opts);
                let Some((_, h)) = self.soft_get(r, problems)? else {
                    break false;
                };
                hp = h.hp;
                if dead(&h) || self.players[0].app.world().state_of(id).has(flags::REMOVED) {
                    break true;
                }
                // The flinch plays out before the next shot.
                self.wait_game(step, Duration::from_millis(300))?;
            };
            if killed {
                let n = if shots == 1 { "shot" } else { "shots" };
                done.push(format!("{name} ({id}) dead after {shots} {n} at its {aim}"));
            }
        }
        Ok(done)
    }

    /// HM-93: `who`'s player sets off output `out` of the shared entities
    /// named `pattern`, as a hand would (`hlamp_wout`): the host's game
    /// fires it with its player as the activator; a client's game asks the
    /// host as its player's doing does, and this waits until the host took
    /// or refused it. The player is put next to each one first when it is
    /// more than 200 units away (the host checks a client's reach). The
    /// host's player may name an entity that isn't shared (one exact name).
    fn route_output(
        &mut self,
        who: Who,
        pattern: &str,
        out: &str,
        opts: &Options,
        problems: &mut Vec<String>,
    ) -> Result<Vec<String>, Failure> {
        let step = "chapter";
        let s = who.index();
        let world = self.players[0].app.world();
        let list: Vec<(u32, String)> = world
            .list()
            .iter()
            .map(|l| (l.id, l.name.clone()))
            .chain(
                world
                    .entries()
                    .iter()
                    .filter_map(|(id, e)| e.state.spawn.as_ref().map(|sp| (*id, sp.name.clone()))),
            )
            .filter(|(_, name)| route::name_matches(pattern, name))
            .collect();
        if list.is_empty() {
            if who == Who::Host && !pattern.contains('*') {
                // Not shared: the host's game fires it by name.
                self.players[0]
                    .app
                    .command(&format!("hlamp_wout {pattern} {out}"));
                self.wait_game(step, Duration::from_millis(500))?;
                return Ok(vec![format!("{pattern} (not shared)")]);
            }
            problems.push(format!(
                "no shared entity named {pattern} in this map: the {who}'s {out} can't reach the host"
            ));
            return Ok(Vec::new());
        }
        let counts = |r: &Rig| {
            let st = r.players[0].app.world_stats();
            (st.applied, st.refused)
        };
        let mut done = Vec::new();
        for (id, name) in list {
            if let Some(at) = self.players[0].app.world().place_of(id) {
                let far = self.players[s].pose.map_or(f32::INFINITY, |p| {
                    let h = p.pose.head.pos;
                    ((h[0] - at[0]).powi(2) + (h[1] - at[1]).powi(2)).sqrt()
                });
                if far > 200.0 {
                    let r = self.route_put(s, [at[0] + 40.0, at[1], at[2]], opts);
                    self.soft(r, problems)?;
                }
            }
            let before = counts(self);
            self.players[s]
                .app
                .command(&format!("hlamp_wout {id} {out}"));
            if who == Who::Host {
                self.wait_game(step, Duration::from_millis(500))?;
                done.push(format!("{name} ({id})"));
                continue;
            }
            let r = self.until(
                step,
                opts.reply,
                &|_| format!("the host never took or refused the client's {out} of {name} ({id})"),
                &|r| counts(r) != before,
            );
            let had = problems.len();
            self.soft(r, problems)?;
            let after = counts(self);
            if problems.len() == had && after.0 == before.0 {
                problems.push(format!(
                    "the host refused the client's {out} of {name} ({id}) (its log says why)"
                ));
            } else if problems.len() == had {
                done.push(format!("{name} ({id})"));
            }
        }
        Ok(done)
    }

    /// The chapter run (HM-36, [`Options::chapter`]): both games and the
    /// bots go through the route step by step; after each step the two
    /// games' shared worlds are compared (map, map generation, avatars,
    /// every shared entity, enemies). Differences don't stop the run: every
    /// step is reported, and the run fails at the end if any step had one.
    /// The chapter run. Ok with its summary and, when it passed with only
    /// known differences (HM-215), their tickets; a new difference fails it.
    fn chapter(&mut self, route: &Route, opts: &Options) -> Result<(String, Vec<String>), Failure> {
        let step = "chapter";
        let t0 = Instant::now();
        let mut map = route.map.clone();
        let mut differ: Vec<StepDiffer> = Vec::new();
        // Gone in the client's game by its own logic, by class and name:
        // the steps it was first seen in, and how many.
        let mut drift: BTreeMap<String, (String, usize)> = BTreeMap::new();
        let mut seen_drift: std::collections::BTreeSet<(u32, u32)> = Default::default();
        // HM-40: what the desync repair put back in the client's game, and
        // what it removed there, by class and name: (first step, how many).
        let mut repaired: BTreeMap<String, (String, u32)> = BTreeMap::new();
        let mut unknown: BTreeMap<String, (String, u32)> = BTreeMap::new();
        let (mut compared, mut worst_prop, mut worst_door, mut worst_npc) =
            (0usize, 0.0f32, 0.0f32, 0.0f32);
        let mut changes = Vec::new();
        // HM-54: the differences the last step ended with. Looking again
        // can't mend one that a whole step (and its re-looks) left exactly
        // as it was, so a step with only those doesn't look again.
        let mut stuck: std::collections::BTreeSet<String> = Default::default();
        // HM-51: the story cues of the whole run.
        let mut cue_total = CueCheck::default();
        // HM-85: the repairs of the whole run, for the results file.
        let mut totals = crate::runs::Repairs::default();
        // HM-119: entities stuck in the client's game (the repair gave up,
        // or its game could not make them again), `step: line`, and how
        // many of the client's stuck lines were already counted.
        let mut stuck_ents: Vec<String> = Vec::new();
        let mut stuck_seen = 0usize;
        self.until(
            step,
            opts.reply,
            &|r| {
                format!(
                    "the world is not ready in both games: host {:?}, client {:?}",
                    r.players[0].app.world_stats(),
                    r.players[1].app.world_stats()
                )
            },
            &|r| {
                r.players.iter().all(|p| p.app.world_stats().ready)
                    && r.players[1].app.world().is_listed()
            },
        )?;

        for (n, st) in route.steps.iter().enumerate() {
            let ts = Instant::now();
            let label = format!(
                "step {}/{} \"{}\" (line {})",
                n + 1,
                route.steps.len(),
                st.name,
                st.line
            );
            self.say(&format!("{label}: in {map}"));
            let mut problems: Vec<String> = Vec::new();
            let mut did: Vec<String> = Vec::new();
            let before = self.players[1].app.world_stats();
            let stir_at = self.stir_log.len();
            let gen_before = self.players[1].app.world().gen();
            // HM-90: a `load` the step set off earlier may already be under way.
            let host_gen_before = self.players[0].app.world().gen();
            let host_before = self.players[0].app.world_stats();
            // HM-54: the step's doings and settling in game time, sped up;
            // the comparing below at real time.
            if opts.fast > 1.0 {
                self.speed(opts.fast);
            }
            // HM-263: record every visible entity's track in both games
            // through the step and its settling.
            self.track_log = [Vec::new(), Vec::new()];
            if opts.tracks {
                self.track_start(&format!("s{}", n + 1));
            }
            for a in &st.actions {
                match a {
                    Action::Go(at) => {
                        self.part = "walking";
                        for i in 0..2 {
                            let r = self.route_put(i, *at, opts);
                            self.soft(r, &mut problems)?;
                        }
                        self.bots_follow();
                    }
                    Action::Put(w, at) => {
                        self.part = "walking";
                        let r = self.route_put(w.index(), *at, opts);
                        self.soft(r, &mut problems)?;
                        if *w == Who::Host {
                            self.bots_follow();
                        }
                    }
                    Action::Fire(w, target, input, param) => {
                        self.part = "console actions";
                        let cmd = match param {
                            Some(p) => format!("ent_fire {target} {input} {p}"),
                            None => format!("ent_fire {target} {input}"),
                        };
                        self.players[w.index()].app.command(&cmd);
                        self.wait_game(step, Duration::from_millis(500))?;
                        did.push(format!("{w}: {cmd}"));
                    }
                    Action::Solve(w, name) => {
                        self.part = "puzzles";
                        let solved = self.route_solve(*w, name, false, opts, &mut problems)?;
                        if !solved.is_empty() {
                            did.push(format!("{w} solved {}", solved.join(", ")));
                        }
                    }
                    Action::Press(w, name) => {
                        self.part = "puzzles";
                        let pressed = self.route_solve(*w, name, true, opts, &mut problems)?;
                        if !pressed.is_empty() {
                            did.push(format!("{w} pressed {}", pressed.join(", ")));
                        }
                    }
                    Action::Output(w, name, out) => {
                        self.part = "console actions";
                        let set_off = self.route_output(*w, name, out, opts, &mut problems)?;
                        if !set_off.is_empty() {
                            did.push(format!("{w} set off {out} of {}", set_off.join(", ")));
                        }
                    }
                    Action::Shoot(w, name, aim, dmg) => {
                        self.part = "fights";
                        let killed = self.route_shoot(*w, name, aim, *dmg, opts, &mut problems)?;
                        if !killed.is_empty() {
                            did.push(format!("{w} shot {}", killed.join(", ")));
                        }
                    }
                    Action::Cmd(w, cmd) => {
                        self.part = "console actions";
                        self.players[w.index()].app.command(cmd);
                        self.wait_game(step, Duration::from_millis(500))?;
                    }
                    Action::Wait(s) => {
                        self.part = "route waits";
                        self.wait_game(step, Duration::from_secs_f32(*s))?
                    }
                    Action::Change(next, _, _) | Action::Load(next) => {
                        self.part = "level change";
                        // HM-90: `load` waits for a map the host's own map
                        // logic loads (a `map` command); `change` sets one off.
                        let kind = match a {
                            Action::Load(_) => "map load",
                            _ => "level change",
                        };
                        let gen0 = match a {
                            Action::Load(_) => host_gen_before,
                            _ => self.players[0].app.world().gen(),
                        };
                        let tc = Instant::now();
                        if let Action::Change(_, at, trigger) = a {
                            match trigger {
                                Some(t) => {
                                    let r = self.route_put(0, *at, opts);
                                    self.soft(r, &mut problems)?;
                                    self.players[0]
                                        .app
                                        .command(&format!("ent_fire {t} ChangeLevel"));
                                }
                                None => self.players[0].app.command(&format!(
                                    "{} {:.2} {:.2} {:.2}",
                                    opts.setpos, at[0], at[1], at[2]
                                )),
                            }
                        }
                        self.until(
                            step,
                            opts.load,
                            &|r| {
                                let s: Vec<String> = r
                                    .players
                                    .iter()
                                    .map(|p| format!("the {} is {:?}", p.label, p.app.state()))
                                    .collect();
                                format!(
                                    "{label}: the games did not both go to {next}: {}",
                                    s.join(", ")
                                )
                            },
                            &|r| r.players.iter().all(|p| p.running(next)),
                        )?;
                        self.until(
                            step,
                            opts.load,
                            &|r| {
                                format!(
                                    "{label}: the world did not come back in {next}: host {:?}, client {:?}",
                                    r.players[0].app.world_stats().ready,
                                    r.players[1].app.world_stats().ready
                                )
                            },
                            &|r| {
                                r.players.iter().all(|p| p.app.world_stats().ready)
                                    && r.players[1].app.world().is_listed()
                                    && r.players[1].app.world().gen() == r.players[0].app.world().gen()
                            },
                        )?;
                        let gen1 = self.players[0].app.world().gen();
                        if gen1 <= gen0 {
                            problems.push(format!(
                                "the host's map generation stayed {gen0} after the {kind}"
                            ));
                        }
                        map = next.clone();
                        self.run(step, opts.join_after)?;
                        if opts.fast > 1.0 {
                            // The new map's games, sped up again.
                            self.speed(opts.fast);
                        }
                        // HM-263: the recorder starts again in the new map.
                        if opts.tracks {
                            self.track_start(&format!("s{}", n + 1));
                        }
                        self.bots_follow();
                        let r = self.until_drawn(step, opts.reply);
                        self.soft(r, &mut problems)?;
                        let took = tc.elapsed().as_secs_f32();
                        changes.push(format!("{next} in {took:.0}s"));
                        did.push(format!(
                            "{kind} to {next} ({took:.0}s, map generation {gen0} -> {gen1})"
                        ));
                    }
                    // HM-51: checked once the step is compared.
                    Action::Near(..) | Action::Same(_) | Action::On(..) => {}
                }
            }

            // Let what the step started settle, then compare.
            self.part = "settle";
            self.wait_game(step, Duration::from_secs(2))?;
            let r = self.until_still(step, opts.reply);
            self.soft(r, &mut problems)?;
            for p in &self.players {
                if !p.running(&map) {
                    problems.push(format!(
                        "the {} is {:?}, not running {map}",
                        p.label,
                        p.app.state()
                    ));
                }
            }
            if problems.iter().any(|p| p.contains("not running")) {
                let moves = self.stir_summary(stir_at);
                differ.push(StepDiffer::new(
                    label.clone(),
                    &st.name,
                    problems,
                    moves,
                    &opts.known,
                ));
                note_chapter(
                    opts,
                    n,
                    &differ,
                    &stuck_ents,
                    &totals,
                    &repaired,
                    &cue_total,
                );
                return Err(fail(
                    step,
                    format!(
                        "{label}: a game left the route: {:?}",
                        differ.last().map(|d| &d.problems)
                    ),
                ));
            }
            let (g0, g1) = (
                self.players[0].app.world().gen(),
                self.players[1].app.world().gen(),
            );
            if g0 != g1 {
                problems.push(format!(
                    "map generation {g0} in the host's world, {g1} in the client's"
                ));
            }
            // HM-263: the step's tracks, compared in both games over time.
            if opts.tracks {
                self.part = "track compare";
                let tc = self.track_finish(step, ts, opts)?;
                let mut summary = Vec::new();
                for (m, rep) in &tc.reports {
                    for (i, l) in rep.summary(&opts.expected).into_iter().enumerate() {
                        let l = if i == 0 && tc.reports.len() > 1 {
                            format!("{l} (in {m})")
                        } else {
                            l
                        };
                        self.say(&format!("  {l}"));
                        summary.push(l);
                    }
                }
                let lines = tc.differences();
                let labels = crate::known::label(&opts.known, &st.name, &lines);
                let mut diffs = Vec::new();
                let mut k = 0;
                for (m, rep) in &tc.reports {
                    for d in &rep.found {
                        diffs.push(crate::runs::TrackDiff {
                            entity: format!(
                                "{} {} [host {} | client {}]",
                                d.class,
                                d.name,
                                d.host_key.as_deref().unwrap_or("-"),
                                d.client_key.as_deref().unwrap_or("-")
                            ),
                            field: d.field.name().to_string(),
                            host: d.host.clone(),
                            client: d.client.clone(),
                            from: d.from,
                            to: d.to,
                            secs: d.secs,
                            map: m.clone(),
                            label: crate::known::label_text(&opts.known, labels[k]),
                        });
                        k += 1;
                    }
                }
                problems.extend(lines);
                if let Some(Ok(mut r)) = opts.record.as_ref().map(|s| s.lock()) {
                    r.tracks_on = true;
                    r.tracks.push(crate::runs::TrackStep {
                        step: label.clone(),
                        summary,
                        differences: diffs,
                        missing: tc.missing.clone(),
                    });
                }
            }
            self.part = "compare";
            if self.scale != 1.0 {
                self.speed(1.0);
            }
            let r = self.until_drawn(step, opts.reply);
            self.soft(r, &mut problems)?;
            let mut tries = 0;
            let mut c;
            let mut avatars;
            loop {
                tries += 1;
                avatars = match self.check_drawn(step, opts.reply) {
                    Ok(_) => None,
                    Err(f) if !(self.alive)() => return Err(f),
                    Err(f) => Some(format!("avatars: {}", f.reason)),
                };
                c = self.compare_world(step, opts, None)?;
                // HM-50: a prop the host's game moved again just before the
                // last look (and hasn't settled) gets up to 3 more looks: its
                // rest reaches the client only once it settles.
                let settled = c.settling == 0 || tries >= 6;
                if (c.bad.iter().all(|b| stuck.contains(b)) && avatars.is_none())
                    || (tries >= 3 && settled)
                {
                    break;
                }
                self.say(&format!(
                    "{label}: {} differ, looking again in 3 s (first: {})",
                    c.bad.len() + avatars.iter().count(),
                    avatars
                        .as_ref()
                        .or(c.bad.first())
                        .cloned()
                        .unwrap_or_default()
                ));
                self.run(step, Duration::from_secs(3))?;
            }
            problems.extend(avatars);
            problems.extend(c.bad.iter().cloned());
            stuck = c.bad.iter().cloned().collect();
            // HM-51: where the step's scene left the players and its moving
            // parts, and the story cues the host's game started meanwhile.
            for a in &st.actions {
                match a {
                    Action::Near(at, r, one) => {
                        let (line, bad) = self.route_near(*at, *r, one.map(|w| w.index()));
                        did.push(line);
                        problems.extend(bad);
                    }
                    Action::Same(name) => {
                        let (line, bad) = self.route_same(name, opts)?;
                        did.push(line);
                        problems.extend(bad);
                    }
                    Action::On(name, on) => {
                        let (line, bad) = self.route_on(name, *on, opts)?;
                        did.push(line);
                        problems.extend(bad);
                    }
                    _ => {}
                }
            }
            let cc = self.cue_check(opts, false);
            if cc.needed + cc.before + cc.scenes[0] + cc.scenes[1] > 0 {
                did.push(cc.line());
            }
            cue_total.add(&cc);
            problems.extend(cc.problems.iter().cloned());
            compared = compared.max(c.ids);
            worst_prop = worst_prop.max(c.worst_prop);
            worst_door = worst_door.max(c.worst_door);
            worst_npc = worst_npc.max(c.worst_npc);
            let mut new_drift = Vec::new();
            for (class, name, id) in &c.drift {
                if seen_drift.insert((g0, *id)) {
                    let e = drift
                        .entry(format!("{class} {name}"))
                        .or_insert((st.name.clone(), 0));
                    e.1 += 1;
                    new_drift.push(format!("{class} {name} ({id})"));
                }
            }
            let after = self.players[1].app.world_stats();
            let host_after = self.players[0].app.world_stats();
            // HM-119: a stuck entity is a difference at the step it first
            // appears in (never only a log line).
            for l in stuck_since(&after.stuck_log, &mut stuck_seen) {
                problems.push(format!("stuck in the client's game: {l}"));
                stuck_ents.push(format!("{label}: {l}"));
            }
            // HM-41's repairs in the client's game during the step: changes
            // its own game made that were put back to the host's state.
            let repairs = format!(
                "client: {} drift put back, {} restored, {} requests; host: {} applied, {} refused",
                after.drift.saturating_sub(before.drift),
                after.restored.saturating_sub(before.restored),
                after.requests.saturating_sub(before.requests),
                host_after.applied.saturating_sub(host_before.applied),
                host_after.refused.saturating_sub(host_before.refused),
            );
            // HM-40's repairs during the step, grouped by class and name.
            let host_world = self.players[0].app.world().clone();
            let mut new_repairs = Vec::new();
            for (id, n) in &after.repairs {
                let was = if self.players[1].app.world().gen() == gen_before {
                    before.repairs.get(id).copied().unwrap_or(0)
                } else {
                    0 // a new map: the counts started again
                };
                let more = n.saturating_sub(was).min(hlamp_net::digest::REPAIR_TRIES);
                if more > 0 {
                    let k = entity_label(&host_world, *id);
                    let e = repaired.entry(k.clone()).or_insert((st.name.clone(), 0));
                    e.1 += more;
                    new_repairs.push(format!("{k} ({id})"));
                }
            }
            for (k, n) in &after.unknown {
                let more = n.saturating_sub(before.unknown.get(k).copied().unwrap_or(0));
                if more > 0 {
                    let e = unknown.entry(k.clone()).or_insert((st.name.clone(), 0));
                    e.1 += more;
                }
            }
            totals.found += after.desyncs.saturating_sub(before.desyncs);
            totals.repaired += after.repaired.saturating_sub(before.repaired);
            totals.made_again += after.revived.saturating_sub(before.revived);
            totals.unknown_removed += after.unknown_removed.saturating_sub(before.unknown_removed);
            totals.drift_put_back += after.drift.saturating_sub(before.drift);
            totals.restored += after.restored.saturating_sub(before.restored);
            totals.requests += after.requests.saturating_sub(before.requests);
            let repairs = format!(
                "{repairs}; desync repair: {} found, {} repaired, {} made again, {} made by the client's game removed{}",
                after.desyncs.saturating_sub(before.desyncs),
                after.repaired.saturating_sub(before.repaired),
                after.revived.saturating_sub(before.revived),
                after.unknown_removed.saturating_sub(before.unknown_removed),
                if new_repairs.is_empty() {
                    String::new()
                } else {
                    format!(" (repaired: {})", new_repairs.join(", "))
                }
            );
            let line = format!(
                "{label}: {}{} {} shared entities compared ({} same, {} removed in a client by design, {} doors and props placed{}, {} living and {} dead enemies), {} differ{}; {repairs}; {:.0}s",
                if did.is_empty() { String::new() } else { format!("{}; ", did.join("; ")) },
                map,
                c.ids,
                c.same,
                c.skipped,
                c.placed,
                if c.followed == 0 {
                    String::new()
                } else {
                    format!(
                        ", {} moving props at the client's playback time (within {:.2})",
                        c.followed, c.worst_followed
                    )
                },
                c.alive,
                c.dead,
                problems.len(),
                if new_drift.is_empty() {
                    String::new()
                } else {
                    format!("; gone in the client's game by its own logic: {}", new_drift.join(", "))
                },
                ts.elapsed().as_secs_f32()
            );
            self.say(&line);
            // HM-101: what the client's game decided about its own moves of
            // props it doesn't own, so a failing step names the path.
            let moves = self.stir_summary(stir_at);
            if !moves.is_empty() {
                self.say(&format!(
                    "  the client's own prop moves: {}",
                    moves.join("; ")
                ));
            }
            if !problems.is_empty() {
                let d = StepDiffer::new(label, &st.name, problems, moves, &opts.known);
                // HM-215: every difference is still printed, labelled known
                // (with the ticket that tracks it) or new.
                for (p, k) in d.problems.iter().zip(&d.known).take(20) {
                    self.say(&format!(
                        "  differs ({}): {p}",
                        crate::known::label_text(&opts.known, *k)
                    ));
                }
                if d.problems.len() > 20 {
                    self.say(&format!(
                        "  and {} more differences (runs keeps them all in its results file)",
                        d.problems.len() - 20
                    ));
                }
                differ.push(d);
            }
            note_chapter(
                opts,
                n + 1,
                &differ,
                &stuck_ents,
                &totals,
                &repaired,
                &cue_total,
            );
        }

        self.part = "";
        let mins = t0.elapsed().as_secs_f32() / 60.0;
        let drifted = if drift.is_empty() {
            "nothing gone in the client's game by its own logic".to_string()
        } else {
            let groups: Vec<String> = drift
                .iter()
                .map(|(k, (first, count))| format!("{k} x{count} (first at \"{first}\")"))
                .collect();
            format!(
                "gone in the client's game by its own logic (local drift; the desync repair makes props and enemies again): {}",
                groups.join(", ")
            )
        };
        let group = |m: &BTreeMap<String, (String, u32)>| {
            m.iter()
                .map(|(k, (first, count))| format!("{k} x{count} (first at \"{first}\")"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let repaired = if repaired.is_empty() {
            "nothing repaired by the desync repair".to_string()
        } else {
            format!(
                "repaired by the desync repair (HM-40), by name: {}",
                group(&repaired)
            )
        };
        let made = if unknown.is_empty() {
            String::new()
        } else {
            format!(
                "; made by the client's game by itself (removed or kept as its own): {}",
                group(&unknown)
            )
        };
        let summary = format!(
            "chapter run: {} steps through {} in {mins:.1} min (level changes: {}), up to {compared} shared entities compared after each step, doors within {worst_door:.2} and props within {worst_prop:.2} units, enemies' puppets within {worst_npc:.2}; {} step(s) with differences; {} entities stuck in the client's game; {drifted}; {repaired}{made}; {}",
            route.steps.len(),
            route.maps().join(" -> "),
            if changes.is_empty() { "none".to_string() } else { changes.join(", ") },
            differ.len(),
            stuck_ents.len(),
            cue_total.line(),
        );
        self.say(&summary);
        // HM-215: the verdict separates new differences from known ones (an
        // open ticket tracks each), and names list entries nothing matched.
        let labels: Vec<Vec<Option<usize>>> = differ.iter().map(|d| d.known.clone()).collect();
        let o = crate::known::outcome(&opts.known, &labels);
        if let Some(Ok(mut r)) = opts.record.as_ref().map(|s| s.lock()) {
            r.unseen = o.unseen.clone();
        }
        if !o.unseen.is_empty() {
            self.say(&format!(
                "known differences not seen in this run (is the ticket done? then take the line out of {}): {}",
                crate::known::KNOWN_FILE,
                o.unseen.join(", ")
            ));
        }
        if differ.is_empty() {
            return Ok((summary, Vec::new()));
        }
        if o.new == 0 {
            let s = format!(
                "{summary}; PASS except known differences {}: {} known difference(s) in {} step(s), each printed above",
                o.tickets.join(", "),
                o.known,
                differ.len()
            );
            self.say(&format!(
                "PASS except known differences {}",
                o.tickets.join(", ")
            ));
            return Ok((s, o.tickets));
        }
        // HM-218: the verdict gives counts, not the summary and the
        // differences again: each is printed above as its step ends, and
        // `runs` keeps them all in its results file.
        let steps: Vec<(String, usize, usize)> = differ
            .iter()
            .map(|d| {
                let known = d.known.iter().filter(|k| k.is_some()).count();
                (d.label.clone(), d.problems.len() - known, known)
            })
            .collect();
        Err(fail(
            step,
            chapter_fail_reason(o.new, o.known, &o.tickets, &steps),
        ))
    }

    /// HM-263: starts the whole-world recorder in both games (again: a new
    /// recording after a level change or a load).
    fn track_start(&mut self, label: &str) {
        let cmd = format!("hlamp_wtrack start {TRACK_HZ} {label}");
        for p in &mut self.players {
            p.app.command(&cmd);
        }
    }

    /// HM-263: stops the recorder in both games, waits up to
    /// [`TRACK_STOP_WAIT`] for both `TRKSTOP` lines, then compares the
    /// step's recordings (times since `t0`, at the scale each line came
    /// at). Returns the compare and the problems for the step's verdict.
    fn track_finish(
        &mut self,
        step: &'static str,
        t0: Instant,
        opts: &Options,
    ) -> Result<crate::tracks::StepCompare, Failure> {
        for p in &mut self.players {
            p.app.command("hlamp_wtrack stop");
        }
        let until = Instant::now() + TRACK_STOP_WAIT;
        let stopped = |log: &[(Instant, f32, String)]| {
            log.iter()
                .rev()
                .find(|(_, _, l)| l.contains(" TRKSTOP ") || l.contains(" TRKSTART "))
                .is_some_and(|(_, _, l)| l.contains(" TRKSTOP "))
        };
        while Instant::now() < until && !self.track_log.iter().all(|l| stopped(l)) {
            self.once(step)?;
        }
        let lines = |log: &[(Instant, f32, String)]| -> Vec<(f64, String)> {
            log.iter()
                .map(|(at, s, l)| {
                    (
                        at.saturating_duration_since(t0).as_secs_f64() * f64::from(s.max(1.0)),
                        l.clone(),
                    )
                })
                .collect()
        };
        let (host, client) = (lines(&self.track_log[0]), lines(&self.track_log[1]));
        // The client plays the host's samples DELAY_MS behind in wall time:
        // that many game seconds at the step's scale.
        let scale = self.track_log[0]
            .first()
            .map_or(1.0, |(_, s, _)| f64::from(s.max(1.0)));
        let topts = crate::tracks::Options {
            client_delay: crate::tracks::DELAY_MS / 1000.0 * scale,
        };
        Ok(crate::tracks::compare_step(
            &host,
            &client,
            &opts.expected,
            &topts,
        ))
    }

    /// HM-101: the client's `WSTIR` lines since `from`, one entry per prop:
    /// `prop_physics (no name) (320): by=hurt frozen x3, by=wait back x3`.
    fn stir_summary(&self, from: usize) -> Vec<String> {
        let mut by_id: BTreeMap<u32, BTreeMap<(String, String), usize>> = BTreeMap::new();
        for (id, by, did) in self.stir_log.iter().skip(from) {
            *by_id
                .entry(*id)
                .or_default()
                .entry((by.clone(), did.clone()))
                .or_insert(0) += 1;
        }
        let host_world = self.players[0].app.world();
        by_id
            .iter()
            .map(|(id, m)| {
                let parts: Vec<String> = m
                    .iter()
                    .map(|((by, did), n)| format!("by={by} {did} x{n}"))
                    .collect();
                format!(
                    "{} ({id}): {}",
                    entity_label(host_world, *id),
                    parts.join(", ")
                )
            })
            .collect()
    }

    /// HM-51 (`near X Y Z R` in a route): both players' feet within `r`
    /// units of `at`; HM-366: only player `one` when given.
    fn route_near(&self, at: [f32; 3], r: f32, one: Option<usize>) -> (String, Vec<String>) {
        let mut parts = Vec::new();
        let mut bad = Vec::new();
        for (i, p) in self.players.iter().enumerate() {
            if one.is_some_and(|o| o != i) {
                continue;
            }
            match p.pose {
                Some(q) => {
                    let h = q.pose.head.pos;
                    let f = [h[0], h[1], h[2] - EYE_HEIGHT];
                    let d =
                        ((f[0] - at[0]).powi(2) + (f[1] - at[1]).powi(2) + (f[2] - at[2]).powi(2))
                            .sqrt();
                    parts.push(format!(
                        "{} {d:.0} (at {:.0} {:.0} {:.0})",
                        p.label, f[0], f[1], f[2]
                    ));
                    if d > r {
                        bad.push(format!(
                            "the {} player stands {d:.0} units from {:.0} {:.0} {:.0} (at {:.0} {:.0} {:.0}), more than {r:.0}",
                            p.label, at[0], at[1], at[2], f[0], f[1], f[2]
                        ));
                    }
                }
                None => bad.push(format!("the {} player's place is not known", p.label)),
            }
        }
        (
            format!(
                "players from {:.0} {:.0} {:.0}: {}",
                at[0],
                at[1],
                at[2],
                parts.join(", ")
            ),
            bad,
        )
    }

    /// HM-51 (`same NAME` in a route): the shared entities of that name at
    /// the same place in both games (within 2 units).
    fn route_same(&mut self, name: &str, opts: &Options) -> Result<(String, Vec<String>), Failure> {
        let step = "chapter";
        let ids: Vec<u32> = self.players[0]
            .app
            .world()
            .list()
            .iter()
            .filter(|l| l.name == name)
            .map(|l| l.id)
            .collect();
        if ids.is_empty() {
            return Ok((
                format!("{name}: none shared"),
                vec![format!("the host's world lists no {name}")],
            ));
        }
        let mut worst = 0.0f32;
        let mut bad = Vec::new();
        for id in &ids {
            let mut at = [None, None];
            for (i, slot) in at.iter_mut().enumerate() {
                let t = self.winfo_all(i, *id, step, opts.reply)?;
                *slot = protocol::parse_transform(t.get("at").unwrap_or("none"))
                    .ok()
                    .flatten();
            }
            match (at[0], at[1]) {
                (Some(h), Some(c)) => {
                    let d = ((h.pos[0] - c.pos[0]).powi(2)
                        + (h.pos[1] - c.pos[1]).powi(2)
                        + (h.pos[2] - c.pos[2]).powi(2))
                    .sqrt();
                    worst = worst.max(d);
                    if d > 2.0 {
                        bad.push(format!(
                            "{name} ({id}) stands {d:.1} units apart: host {:.0} {:.0} {:.0}, client {:.0} {:.0} {:.0}",
                            h.pos[0], h.pos[1], h.pos[2], c.pos[0], c.pos[1], c.pos[2]
                        ));
                    }
                }
                _ => bad.push(format!("{name} ({id}) has no place in one of the games")),
            }
        }
        Ok((format!("{name} at the same place within {worst:.1}"), bad))
    }

    /// HM-92 (`on NAME 0|1` in a route): the shared entities of that name
    /// on (or off) in both games, as each game's addon keeps them.
    fn route_on(
        &mut self,
        name: &str,
        on: bool,
        opts: &Options,
    ) -> Result<(String, Vec<String>), Failure> {
        let step = "chapter";
        let ids: Vec<u32> = self.players[0]
            .app
            .world()
            .list()
            .iter()
            .filter(|l| l.name == name)
            .map(|l| l.id)
            .collect();
        if ids.is_empty() {
            return Ok((
                format!("{name}: none shared"),
                vec![format!("the host's world lists no {name}")],
            ));
        }
        let want = if on { "1" } else { "0" };
        let mut bad = Vec::new();
        for id in &ids {
            for i in 0..2 {
                let t = self.winfo_all(i, *id, step, opts.reply)?;
                let got = t.get("on").unwrap_or("?").to_string();
                if got != want {
                    bad.push(format!(
                        "{name} ({id}) is on={got} in the {}'s game, not {want}",
                        self.players[i].label
                    ));
                }
            }
        }
        Ok((
            format!("{name} {} in both games", if on { "on" } else { "off" }),
            bad,
        ))
    }

    /// HM-51: the story cues the host's game started since the last look
    /// (those due at least a second ago, or all with `all`), matched with
    /// what the client's game played: each must play once, taking effect no
    /// more than 200 ms plus the network's delay after the host's. A cue
    /// from before the client's game was ready (it joined later, a level
    /// change still loading) isn't asked for: a late joiner doesn't replay
    /// old cues. Every scene the client's game starts must be one it was
    /// told to play (`WSCENE` after its `WCUEPLAY ... Start`).
    fn cue_check(&mut self, opts: &Options, all: bool) -> CueCheck {
        let mut cc = CueCheck::default();
        let allow = 200 + (opts.net.latency + opts.net.jitter).as_millis() as i64 + 50;
        let now = Instant::now();
        // The client's game is ready for a host's cue when it listed the
        // map since the host's last level change began (a cue fired as the
        // host's game leaves a map is cut off with it, in every game).
        let ready = |log: &[CueLine], before: usize| {
            log[..before]
                .iter()
                .rev()
                .find(|l| (l.game == 1 && l.tag == "WREADY") || (l.game == 0 && l.tag == "CHANGE"))
                .filter(|l| l.tag == "WREADY")
                .map(|l| l.at)
        };
        // An id from a map the host's game has left since is named by id
        // only: the world the app has now is the next map's.
        let names = |r: &Self, at: usize, id: u32| {
            if r.cue_log[at..]
                .iter()
                .any(|l| l.game == 0 && l.tag == "CHANGE")
            {
                "an entity of the map before".to_string()
            } else {
                entity_label(r.players[0].app.world(), id)
            }
        };
        let mut i = self.cue_done;
        while i < self.cue_log.len() {
            let h = self.cue_log[i].clone();
            if h.game == 0 && h.tag == "WCUE" {
                let due = h.at + Duration::from_millis(h.d as u64);
                if !all && due + Duration::from_secs(1) > now {
                    break;
                }
                if ready(&self.cue_log, i).is_none() {
                    cc.before += 1;
                } else {
                    cc.needed += 1;
                    let found = (0..self.cue_log.len()).find(|j| {
                        let c = &self.cue_log[*j];
                        c.game == 1
                            && c.tag == "WCUEPLAY"
                            && c.ok
                            && c.id == h.id
                            && c.input == h.input
                            && c.at + Duration::from_secs(1) >= h.at
                            && !self.cue_used.contains(j)
                    });
                    match found {
                        Some(j) => {
                            self.cue_used.insert(j);
                            cc.played += 1;
                            let c = &self.cue_log[j];
                            let cdue = c.at + Duration::from_millis(c.d as u64);
                            let late = if cdue >= due {
                                (cdue - due).as_millis() as i64
                            } else {
                                -((due - cdue).as_millis() as i64)
                            };
                            cc.worst_ms = cc.worst_ms.max(late);
                            if late > allow {
                                cc.problems.push(format!(
                                    "story cue {} on {} ({}) took effect {late} ms after the host's (allowed {allow})",
                                    h.input,
                                    names(self, i, h.id),
                                    h.id
                                ));
                            }
                        }
                        None => cc.problems.push(format!(
                            "story cue {} on {} ({}) started in the host's game was not played in the client's",
                            h.input,
                            names(self, i, h.id),
                            h.id
                        )),
                    }
                }
            }
            if h.tag == "WSCENE" {
                cc.scenes[h.game] += 1;
                if h.game == 1 {
                    let told = (0..i).rev().any(|j| {
                        let c = &self.cue_log[j];
                        c.game == 1
                            && c.tag == "WCUEPLAY"
                            && c.id == h.id
                            && c.input == "Start"
                            && h.at <= c.at + Duration::from_millis(c.d as u64 + 1500)
                    });
                    if !told {
                        cc.problems.push(format!(
                            "the client's game started scene {} ({}) by itself",
                            names(self, i, h.id),
                            h.id
                        ));
                    }
                }
            }
            i += 1;
        }
        self.cue_done = i;
        cc
    }

    fn check_drawn(
        &mut self,
        step: &'static str,
        timeout: Duration,
    ) -> Result<(f32, f32), Failure> {
        let (mut worst_player, mut worst_bot) = (0.0f32, 0.0f32);
        let mut i = 0;
        let mut tries = 0;
        while i < self.players.len() {
            // The other players' avatars must have settled where they stand.
            if self
                .players
                .iter()
                .enumerate()
                .any(|(j, p)| j != i && p.changed.elapsed() < STILL_FOR + check::SETTLE)
            {
                self.until_still(step, timeout)?;
                self.run(step, check::SETTLE)?;
            }
            let (avatars, sent, got) = self.dump(i, step, timeout)?;
            let label = self.players[i].label;
            // In watch mode a player can turn (mouse over the window): then
            // the avatar is still on its way, so wait and dump again.
            let moved = self
                .players
                .iter()
                .enumerate()
                .find(|(j, p)| *j != i && p.changed > sent - check::SETTLE)
                .map(|(_, p)| p.label);
            if let Some(who) = moved {
                tries += 1;
                if tries > MOVED_TRIES {
                    return Err(fail(
                        step,
                        format!("the {who} player kept moving during {MOVED_TRIES} dumps"),
                    ));
                }
                self.say(&format!(
                    "the {who} player moved during the {label} dump; checking again once it stands still"
                ));
                continue;
            }
            let mut slots: Vec<u8> = avatars.iter().map(|a| a.slot).collect();
            slots.sort_unstable();
            if slots != self.expected(i) {
                return Err(fail(
                    step,
                    format!(
                        "the {label} dump has slots {slots:?}, expected {:?}",
                        self.expected(i)
                    ),
                ));
            }
            if let Some(a) = avatars.iter().find(|a| !a.ok) {
                return Err(fail(
                    step,
                    format!("in the {label}, slot {} lost some of its props", a.slot),
                ));
            }
            for j in (0..self.players.len()).filter(|j| *j != i) {
                let other = &self.players[j];
                let slot = other.app.slot().expect("checked by the caller");
                let want = other
                    .pose
                    .ok_or_else(|| fail(step, format!("the {} printed no POSE", other.label)))?;
                let a = avatars
                    .iter()
                    .find(|a| a.slot == slot)
                    .expect("slots match");
                let d = check::compare(&want.pose, a).map_err(|e| {
                    fail(
                        step,
                        format!("the {label} draws the {} player off: {e}", other.label),
                    )
                })?;
                worst_player = worst_player.max(d);
            }
            for b in &self.bots {
                let slot = b.slot().expect("joined");
                let a = avatars
                    .iter()
                    .find(|a| a.slot == slot)
                    .expect("slots match");
                let pose = hlamp_net::Pose {
                    seq: 0,
                    head: a.head.ok_or_else(|| {
                        fail(step, format!("in the {label}, slot {slot} has no pose yet"))
                    })?,
                    left: a.left,
                    right: a.right,
                    ..Default::default()
                };
                let (best, _) = best_match(b, &pose, sent - FOLLOW_WINDOW, got);
                if best > FOLLOW_TOLERANCE {
                    return Err(fail(
                        step,
                        format!(
                            "in the {label}, slot {slot} ({}) is {best:.2} units from its bot's \
                             pattern at best (head drawn at {})",
                            b.name(),
                            protocol::format_transform(a.head.as_ref())
                        ),
                    ));
                }
                worst_bot = worst_bot.max(best);
            }
            i += 1;
        }
        Ok((worst_player, worst_bot))
    }

    /// Moves both players (`setpos`), waits until they stand still and the
    /// avatars settle, and checks both games. Returns (shortest move,
    /// worst player distance, worst bot distance).
    fn move_players(&mut self, n: usize, opts: &Options) -> Result<(f32, f32, f32), Failure> {
        let step = "move";
        let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
        let before: Vec<LocalPose> = self
            .players
            .iter()
            .map(|p| p.pose.expect("still before a move"))
            .collect();
        for (i, p) in self.players.iter_mut().enumerate() {
            p.said.clear();
            let eye = before[i].pose.head.pos;
            let (dx, dy) = if i == 0 {
                (sign * opts.step, 0.0)
            } else {
                (0.0, sign * opts.step)
            };
            p.app.command(&format!(
                "{} {:.2} {:.2} {:.2}",
                opts.setpos,
                eye[0] + dx,
                eye[1] + dy,
                eye[2] - EYE_HEIGHT + LIFT
            ));
        }
        self.run(step, Duration::from_millis(300))?;
        self.until_still(step, opts.reply)?;
        let mut shortest = f32::INFINITY;
        for (i, p) in self.players.iter().enumerate() {
            let now = p.pose.expect("still").pose.head.pos;
            let d = (0..3)
                .map(|k| (now[k] - before[i].pose.head.pos[k]).powi(2))
                .sum::<f32>()
                .sqrt();
            if d < opts.step / 2.0 {
                return Err(fail(
                    step,
                    format!(
                        "`{}` moved the {} player only {d:.2} units (asked for {:.0}); \
                         the game said: {:?}",
                        opts.setpos, p.label, opts.step, p.said
                    ),
                ));
            }
            shortest = shortest.min(d);
        }
        self.run(step, check::SETTLE)?;
        let (wp, wb) = self.check_drawn(step, opts.reply)?;
        let heads: Vec<String> = self
            .players
            .iter()
            .map(|p| {
                format!(
                    "{} at {}",
                    p.label,
                    protocol::format_transform(p.pose.map(|lp| lp.pose.head).as_ref())
                )
            })
            .collect();
        self.say(&format!(
            "move {}: {}; each game draws the other player within {wp:.2} units",
            n + 1,
            heads.join(", ")
        ));
        Ok((shortest, wp, wb))
    }
}

/// Runs the check. `host` is the host's app (its console on the first game,
/// hosting on `host_addr`). Once that game runs the addon in the map,
/// `start_client` is called to start the second game and return its app,
/// joined to `host_addr`; it is kept in `client` so the caller can close
/// that game afterwards. `progress` gets a line per step; `alive` says
/// whether both games still run.
#[allow(clippy::too_many_arguments)]
pub fn run<'a>(
    host: &'a mut App<LocalHost>,
    host_addr: SocketAddr,
    client: &'a mut Option<App<LocalClient>>,
    start_client: &mut dyn FnMut() -> Result<App<LocalClient>, String>,
    opts: &Options,
    progress: &'a mut dyn FnMut(&str),
    alive: &'a mut dyn FnMut() -> bool,
) -> Result<Report, Failure> {
    let mut rig = Rig {
        players: vec![Player::new("host game", host)],
        host_addr,
        bots: Vec::new(),
        progress,
        alive,
        last_miss: String::new(),
        timing: Timing::default(),
        part: "",
        scale: 1.0,
        asked_at: BTreeMap::new(),
        cue_log: Vec::new(),
        cue_done: 0,
        cue_used: Default::default(),
        stir_log: Vec::new(),
        track_log: [Vec::new(), Vec::new()],
        stuck_seen: 0,
    };
    let r = steps(&mut rig, client, start_client, opts);
    // Back to real time, should a step have failed while sped up.
    if rig.scale != 1.0 {
        rig.speed(1.0);
    }
    let table = rig.timing.table();
    rig.say(&table);
    r
}

fn steps<'a>(
    rig: &mut Rig<'a>,
    client: &'a mut Option<App<LocalClient>>,
    start_client: &mut dyn FnMut() -> Result<App<LocalClient>, String>,
    opts: &Options,
) -> Result<Report, Failure> {
    // 1. The host's game runs the addon in the map, then the second game
    // and its app start. One map load at a time, and the host adds the
    // client's avatar well after its addon started (HM-22).
    let map = opts.map.clone();
    // HM-214: the host's game booting (until it is at its main menu and the
    // app begins loading the map) is its own phase, apart from loading the map, so the timing table
    // shows what starting the games costs each run. Both share `opts.load`.
    let t0 = Instant::now();
    rig.until(
        STARTING,
        opts.load,
        &|r| {
            format!(
                "the host's game did not reach its main menu (the host app is {:?})",
                r.players[0].app.state()
            )
        },
        &|r| {
            matches!(
                r.players[0].app.state(),
                GameState::Loading(_) | GameState::Running(_)
            )
        },
    )?;
    if let Some(Ok(mut r)) = opts.record.as_ref().map(|s| s.lock()) {
        r.start_seconds += t0.elapsed().as_secs_f64();
    }
    rig.until(
        "load the map",
        opts.load.saturating_sub(t0.elapsed()),
        &|r| {
            format!(
                "the host app did not get the addon running in {} (it is {:?})",
                map,
                r.players[0].app.state()
            )
        },
        &|r| r.players[0].running(&map),
    )?;
    rig.run("load the map", opts.join_after)?;
    let late = if opts.late {
        let p = rig.late_play(opts)?;
        rig.say(&format!(
            "before anyone joins, in the host's game: {}",
            p.said.join(", ")
        ));
        Some(p)
    } else {
        None
    };
    let resin_before = if opts.resin && opts.late {
        Some(rig.resin_before_join(opts)?)
    } else {
        None
    };
    rig.say(&format!(
        "the host game runs the addon in {}; starting the second game",
        opts.map
    ));
    let app = start_client().map_err(|e| fail("start the games", e))?;
    let app: &'a mut App<LocalClient> = client.insert(app);
    rig.players.push(Player::new("client game", app));

    // 2. The second game loads the host's map with the addon.
    rig.until(
        "load the map",
        opts.load,
        &|r| {
            let s: Vec<String> = r
                .players
                .iter()
                .map(|p| format!("the {} is {:?}", p.label, p.app.state()))
                .collect();
            format!(
                "the addon is not running in {} in both games: {}",
                map,
                s.join(", ")
            )
        },
        &|r| r.players.iter().all(|p| p.running(&map)),
    )?;
    let slot = rig.players[1].app.slot().unwrap_or(0);
    rig.say(&format!(
        "both games run the addon in {}; the client has slot {slot}",
        opts.map
    ));
    rig.run("load the map", opts.join_after)?;

    // 3. Each game draws the other player where it stands.
    rig.until_drawn("see each other", opts.reply)?;
    rig.until_still("see each other", opts.reply)?;
    rig.run("see each other", check::SETTLE)?;
    let (mut worst_player, _) = rig.check_drawn("see each other", opts.reply)?;
    rig.say(&format!(
        "each game draws the other player where it stands (within {worst_player:.2} units)"
    ));
    let late = match &late {
        Some(p) => {
            let l = rig.check_late(opts, p)?;
            rig.say(&l);
            rig.no_stuck("late")?;
            Some(l)
        }
        None => None,
    };
    let mut known: Vec<String> = Vec::new();
    let mut world = if let Some(route) = &opts.chapter {
        // HM-36: four players (two games, two bots) through the route.
        if !opts.world {
            return Err(fail("chapter", "the chapter run needs --world"));
        }
        for k in 1..=opts.bots {
            let name = format!("bot_{k}");
            let t = LocalClient::connect_with(rig.host_addr, opts.net.for_end(10 + k as u64))
                .map_err(|e| fail("bots join", format!("{name} can't reach the host: {e}")))?;
            rig.bots.push(Bot::new(t, &name, None));
        }
        if opts.bots > 0 {
            rig.say(&format!("{} bots joining the host", opts.bots));
            rig.until_drawn("bots join", opts.reply)?;
            rig.run("bots join", Duration::from_secs(1))?;
            rig.say(&format!(
                "{} players: two games and {} bots",
                opts.bots + 2,
                opts.bots
            ));
        }
        let (c, k) = rig.chapter(route, opts)?;
        known = k;
        Some(c)
    } else if opts.world {
        let w = rig.check_world(opts)?;
        rig.say(&w);
        rig.no_stuck("world")?;
        let a = rig.check_authority(opts)?;
        rig.say(&a);
        rig.no_stuck("authority")?;
        Some(format!("{w}; {a}"))
    } else {
        None
    };
    if let Some(l) = late {
        world = Some(match world {
            Some(w) => format!("{l}; {w}"),
            None => l,
        });
    }
    if opts.props {
        let p = rig.check_props(opts)?;
        rig.say(&p);
        rig.no_stuck("props")?;
        world = Some(match world {
            Some(w) => format!("{w}; {p}"),
            None => p,
        });
    }
    if opts.tied {
        if !opts.world {
            return Err(fail("tied", "the tied check needs --world"));
        }
        let g = rig.check_tied(opts)?;
        rig.say(&g);
        rig.no_stuck("tied")?;
        world = Some(match world {
            Some(w) => format!("{w}; {g}"),
            None => g,
        });
    }
    if opts.glass {
        if !opts.world {
            return Err(fail("glass", "the glass check needs --world"));
        }
        let g = rig.check_glass(opts)?;
        rig.say(&g);
        rig.no_stuck("glass")?;
        world = Some(match world {
            Some(w) => format!("{w}; {g}"),
            None => g,
        });
    }
    if opts.panes {
        if !opts.world {
            return Err(fail("panes", "the panes check needs --world"));
        }
        let g = rig.check_panes(opts)?;
        rig.say(&g);
        rig.no_stuck("panes")?;
        world = Some(match world {
            Some(w) => format!("{w}; {g}"),
            None => g,
        });
    }
    if opts.busy {
        if !opts.world {
            return Err(fail("busy", "the busy check needs --world"));
        }
        let g = rig.check_busy(opts)?;
        rig.say(&g);
        rig.no_stuck("busy")?;
        world = Some(match world {
            Some(w) => format!("{w}; {g}"),
            None => g,
        });
    }
    if opts.enemies {
        let e = rig.check_enemies(opts)?;
        rig.say(&e);
        rig.no_stuck("enemies")?;
        world = Some(match world {
            Some(w) => format!("{w}; {e}"),
            None => e,
        });
    }
    if opts.crabs {
        if !opts.world {
            return Err(fail("crabs", "the crabs check needs --world"));
        }
        let c = rig.check_crabs(opts)?;
        rig.say(&c);
        rig.no_stuck("crabs")?;
        world = Some(match world {
            Some(w) => format!("{w}; {c}"),
            None => c,
        });
    }
    if opts.manhacks {
        if !opts.world {
            return Err(fail("manhacks", "the manhacks check needs --world"));
        }
        let m = rig.check_manhacks(opts)?;
        rig.say(&m);
        rig.no_stuck("manhacks")?;
        world = Some(match world {
            Some(w) => format!("{w}; {m}"),
            None => m,
        });
    }
    if opts.grunts {
        if !opts.world {
            return Err(fail("grunts", "the grunts check needs --world"));
        }
        let g = rig.check_grunts(opts)?;
        rig.say(&g);
        rig.no_stuck("grunts")?;
        world = Some(match world {
            Some(w) => format!("{w}; {g}"),
            None => g,
        });
    }
    if opts.thrown {
        let t = rig.check_thrown(opts)?;
        rig.say(&t);
        rig.no_stuck("thrown")?;
        world = Some(match world {
            Some(w) => format!("{w}; {t}"),
            None => t,
        });
    }
    if opts.hits {
        if !opts.world {
            return Err(fail("hits", "the hits check needs --world"));
        }
        let t = rig.check_hits(opts)?;
        rig.say(&t);
        rig.no_stuck("hits")?;
        world = Some(match world {
            Some(w) => format!("{w}; {t}"),
            None => t,
        });
    }
    if opts.resin {
        if !opts.world {
            return Err(fail("resin", "the resin check needs --world"));
        }
        let t = rig.check_resin(opts, resin_before)?;
        rig.say(&t);
        rig.no_stuck("resin")?;
        world = Some(match world {
            Some(w) => format!("{w}; {t}"),
            None => t,
        });
    }
    if let Some(who) = opts.weapons {
        if !opts.world {
            return Err(fail("weapons", "the weapons check needs --world"));
        }
        let t = rig.check_weapons(opts, who)?;
        rig.say(&t);
        rig.no_stuck("weapons")?;
        world = Some(match world {
            Some(w) => format!("{w}; {t}"),
            None => t,
        });
    }
    if let Some(mode) = opts.shove.as_deref() {
        let t = rig.check_shove(opts, mode)?;
        rig.say(&t);
        rig.no_stuck("shove")?;
        world = Some(match world {
            Some(w) => format!("{w}; {t}"),
            None => t,
        });
    }
    if opts.puzzles.is_some() {
        let z = rig.check_puzzles(opts)?;
        rig.say(&z);
        rig.no_stuck("puzzles")?;
        world = Some(match world {
            Some(w) => format!("{w}; {z}"),
            None => z,
        });
    }
    if opts.desync {
        let d = rig.check_desync(opts)?;
        rig.say(&d);
        rig.no_stuck("desync")?;
        world = Some(match world {
            Some(w) => format!("{w}; {d}"),
            None => d,
        });
    }
    if opts.doors {
        let d = rig.check_doors(opts)?;
        rig.say(&d);
        rig.no_stuck("doors")?;
        world = Some(match world {
            Some(w) => format!("{w}; {d}"),
            None => d,
        });
    }

    // Last: it takes both games to another map (HM-34).
    if opts.levels {
        let l = rig.check_levels(opts)?;
        rig.say(&l);
        rig.no_stuck("levels")?;
        world = Some(match world {
            Some(w) => format!("{w}; {l}"),
            None => l,
        });
    }

    // 4. Both players move; each game's avatar of the other follows.
    let mut shortest = f32::INFINITY;
    let mut moves = 0;
    let planned = if opts.chapter.is_some() {
        0
    } else {
        opts.moves
    };
    for n in 0..planned {
        let (s, wp, _) = rig.move_players(n, opts)?;
        shortest = shortest.min(s);
        worst_player = worst_player.max(wp);
        moves += 1;
    }

    // 5. Bots join the host: both games draw every other player.
    let mut worst_bot = 0.0f32;
    if opts.chapter.is_some() && !rig.bots.is_empty() {
        for b in &mut rig.bots {
            b.leave();
        }
        let gone = std::mem::take(&mut rig.bots);
        rig.until_drawn("bots leave", opts.reply)?;
        rig.say(&format!("the {} bots left", gone.len()));
    } else if opts.bots > 0 {
        for k in 1..=opts.bots {
            let name = format!("bot_{k}");
            let t = LocalClient::connect_with(rig.host_addr, opts.net.for_end(10 + k as u64))
                .map_err(|e| fail("bots join", format!("{name} can't reach the host: {e}")))?;
            rig.bots.push(Bot::new(t, &name, None));
        }
        rig.say(&format!("{} bots joining the host", opts.bots));
        rig.until_drawn("bots join", opts.reply)?;
        rig.run("bots join", Duration::from_secs(1))?;
        for _ in 0..2 {
            let (wp, wb) = rig.check_drawn("bots join", opts.reply)?;
            worst_player = worst_player.max(wp);
            worst_bot = worst_bot.max(wb);
            rig.run("bots join", Duration::from_secs(1))?;
        }
        rig.say(&format!(
            "both games draw {} others: the bots within {worst_bot:.2} units of their patterns",
            opts.bots + 1
        ));
        let (s, wp, wb) = rig.move_players(moves, opts)?;
        shortest = shortest.min(s);
        worst_player = worst_player.max(wp);
        worst_bot = worst_bot.max(wb);
        moves += 1;

        for b in &mut rig.bots {
            b.leave();
        }
        let gone = std::mem::take(&mut rig.bots);
        rig.until_drawn("bots leave", opts.reply)?;
        rig.run("bots leave", Duration::from_millis(300))?;
        rig.check_drawn("bots leave", opts.reply)?;
        rig.say(&format!(
            "the {} bots left; each game draws only the other player",
            gone.len()
        ));
    }

    // 6. The client leaves; the host game draws nobody.
    rig.players[1].app.shutdown();
    rig.until(
        "client leaves",
        opts.reply,
        &|r| format!("the host app still draws slots {:?}", r.drawn(0)),
        &|r| r.players[0].app.avatars().is_empty(),
    )?;
    rig.run("client leaves", Duration::from_millis(300))?;
    let (left, _, _) = rig.dump(0, "client leaves", opts.reply)?;
    if !left.is_empty() {
        let slots: Vec<u8> = left.iter().map(|a| a.slot).collect();
        return Err(fail(
            "client leaves",
            format!("after the client left the host game still draws slots {slots:?}"),
        ));
    }
    rig.say("the client left and the host game draws nobody");

    let dropped: u64 = rig.players.iter().map(|p| p.app.stats().dropped).sum();
    if dropped > 0 {
        return Err(fail(
            "console",
            format!("the games dropped commands {dropped} time(s)"),
        ));
    }
    Ok(Report {
        moves,
        shortest_move: if shortest.is_finite() { shortest } else { 0.0 },
        worst_player,
        bots: opts.bots,
        worst_bot,
        dropped,
        world,
        known,
    })
}

/// HM-296: whether two looks' text forms (`hlamp_net::enemies::Look`:
/// six leading fields, then the clothing models) are the same look. The
/// six leading fields must match in order; the clothing must be the same
/// pieces as a multiset, in any order, because a puppet's clothes are made
/// once their model has loaded (HM-268) and can come in another order than
/// the host's. A missing, extra or different piece still differs.
fn same_look(a: &str, b: &str) -> bool {
    fn split(l: &str) -> (Vec<&str>, Vec<&str>) {
        let parts: Vec<&str> = l.split(',').collect();
        let n = parts.len().min(6);
        let mut kids = parts[n..].to_vec();
        kids.sort_unstable();
        (parts[..n].to_vec(), kids)
    }
    split(a) == split(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_headcrab_behind_the_pipe_is_told_from_one_on_the_floor() {
        // HM-333: where runs and probe s193 found them.
        assert!(behind_pipe(&[2425.0, 1774.0, -112.0]));
        assert!(behind_pipe(&[2390.0, 1768.0, -101.0]));
        assert!(!behind_pipe(&[2425.0, 1735.0, -139.0]));
        assert!(!behind_pipe(&[2425.0, 1770.0, -137.0]));
        assert!(!behind_pipe(&[2250.0, 1774.0, -112.0]));
        // The spot it is shot from is off the pipe, on the floor.
        assert!(CRAB_PIPE_SHOOT_Y < 1758.0);
        assert!(!behind_pipe(&[2425.0, CRAB_PIPE_SHOOT_Y, CRAB_CLIENT[2]]));
    }

    #[test]
    fn a_soldiers_bullets_give_the_games_scale_for_the_pistol() {
        // HM-335 s197: a zombie took 7 a bullet and 12 or 13 at the head
        // (7 x 1.75); its grenade (55) and a bump (1) aren't bullets.
        let (body, head, base, nb, nh) = shot_reference(&[7, 7, 12, 7, 55, 13, 1, 7, 12, 12]);
        assert_eq!((body, base, nb, nh), (Some(8.0), 7, 4, 4));
        let head = head.expect("head hits");
        assert!((head - 14.0).abs() < 0.2, "{head}");
        // s199: a soldier, 10 or 11 at the head (7 x 1.5): 12.
        let (_, head, ..) = shot_reference(&[7, 10, 7, 11, 7]);
        assert!((head.expect("head") - 12.0).abs() < 0.01);
        // A headcrab: 7 only, no head.
        assert_eq!(shot_reference(&[7, 7, 7]), (Some(8.0), None, 7, 3, 0));
        // The armored headcrab's shell: no bullet took anything.
        assert_eq!(shot_reference(&[]), (None, None, 0, 0, 0));
        assert_eq!(shot_reference(&[64, 1]), (None, None, 0, 0, 0));
    }

    #[test]
    fn a_hits_line_says_equal_differ_or_not_measured() {
        let mut l = HitLine {
            kind: "zombie",
            attack: "pistol, head".to_string(),
            host: Some(14.0),
            client: Some(14.0),
            how: "how".to_string(),
            why: String::new(),
            within: 8.0 / 7.0,
            alt: Vec::new(),
        };
        assert_eq!(l.verdict(), "equal");
        assert_eq!(
            l.line(),
            "zombie pistol, head: host 14, client 14: equal; how"
        );
        l.host = Some(13.1);
        assert_eq!(l.verdict(), "equal");
        l.host = Some(12.0);
        l.client = Some(8.0);
        assert_eq!(l.verdict(), "differ");
        l.host = None;
        l.why = "no head hit".to_string();
        assert_eq!(
            l.line(),
            "zombie pistol, head: host -, client 8: not measured (no head hit); how"
        );
        // A drum or a grenade must match exactly.
        l.within = 0.0;
        l.host = Some(10.0);
        l.client = Some(5.0);
        assert_eq!(l.verdict(), "differ");
        // HM-338: a drum's client is the same as any of the host's strikes.
        l.alt = vec![100.0, 5.0];
        l.why = String::new();
        assert_eq!(l.verdict(), "equal");
        assert_eq!(
            l.line(),
            "zombie pistol, head: host 10 or 100 or 5, client 5: equal; how"
        );
        l.client = Some(500.0);
        assert_eq!(l.verdict(), "differ");
    }

    #[test]
    fn looks_match_whatever_order_the_clothes_come_in() {
        // HM-296: the same pieces in another order are the same look.
        let host = "123,7,100,255,255,255,jacket,pants.112233,hat";
        assert!(same_look(host, host));
        assert!(same_look(
            host,
            "123,7,100,255,255,255,hat,jacket,pants.112233"
        ));
        assert!(same_look("123,7,100,255,255,255", "123,7,100,255,255,255"));
        // A missing, extra or different piece still differs.
        assert!(!same_look(host, "123,7,100,255,255,255,jacket,hat"));
        assert!(!same_look(
            host,
            "123,7,100,255,255,255,hat,jacket,pants.112233,hat"
        ));
        assert!(!same_look(
            host,
            "123,7,100,255,255,255,hat,jacket,pants.445566"
        ));
        assert!(!same_look(
            "123,7,100,255,255,255,hat,hat,jacket",
            "123,7,100,255,255,255,hat,jacket,jacket"
        ));
        // The leading fields still count, in order.
        assert!(!same_look(
            host,
            "124,7,100,255,255,255,jacket,pants.112233,hat"
        ));
        assert!(!same_look(
            host,
            "123,7,100,255,255,0,jacket,pants.112233,hat"
        ));
        assert!(!same_look(
            host,
            "7,123,100,255,255,255,jacket,pants.112233,hat"
        ));
        assert!(!same_look(host, "-"));
    }

    #[test]
    fn the_chapter_fail_line_gives_counts_not_the_differences() {
        // HM-218: counts per step, the first eight named, never the
        // differences or the summary again.
        let steps: Vec<(String, usize, usize)> = (1..=11)
            .map(|i| {
                (
                    format!("step {i}/40 \"walk\" (line {i})"),
                    2,
                    if i == 1 { 1 } else { 0 },
                )
            })
            .collect();
        let r = chapter_fail_reason(22, 1, &["HM-9".to_string()], &steps);
        assert!(r.starts_with("new differences: 22 new, 1 known (HM-9) in 11 step(s) ("));
        assert!(r.contains("step 1/40 \"walk\" (line 1): 2 new, 1 known"));
        assert!(r.contains("step 8/40 \"walk\" (line 8): 2 new;"));
        assert!(!r.contains("step 9/40"));
        assert!(r.contains("and 3 more"));
        assert!(r.len() < 600, "{} characters: {r}", r.len());
        let one = chapter_fail_reason(1, 0, &[], &[("step 2/5 \"door\" (line 4)".into(), 1, 0)]);
        assert!(one.starts_with(
            "new differences: 1 new in 1 step(s) (step 2/5 \"door\" (line 4): 1 new);"
        ));
    }

    #[test]
    fn the_second_game_starts_early_unless_told_not_to() {
        // HM-213: by default it boots while the host's game loads.
        assert!(starts_early(&Options::default()));
        let after_load = Options {
            early: false,
            ..Options::default()
        };
        assert!(!starts_early(&after_load));
        // A late join plays the host alone before the second game starts.
        let late = Options {
            late: true,
            ..Options::default()
        };
        assert!(!starts_early(&late));
    }

    #[test]
    fn found_weapons_are_read_from_wweapons() {
        assert_eq!(parse_weapons("-"), vec![]);
        assert_eq!(
            parse_weapons("1234:energygun:client:1,1000002:shotgun:-:0,bad"),
            vec![
                FoundWeapon {
                    id: 1234,
                    weapon: "energygun".into(),
                    given: "client".into(),
                    picks: 1
                },
                FoundWeapon {
                    id: 1_000_002,
                    weapon: "shotgun".into(),
                    given: "-".into(),
                    picks: 0
                },
            ]
        );
        assert!(is_found_weapon("item_hlvr_weapon_shotgun"));
        assert!(!is_found_weapon("item_hlvr_weapon_tripmine"));
        assert!(!is_found_weapon("item_hlvr_clip_energygun"));
    }

    #[test]
    fn found_weapon_classes_match_the_addon() {
        // The addon's S.WEAPON and is_found_weapon name the same classes.
        // S.WEAPON, in whichever addon Lua file holds it.
        let (_, lua) = hlamp_check::addon_lua_files()
            .into_iter()
            .find(|(_, text)| text.contains("S.WEAPON = {"))
            .expect("S.WEAPON in the addon's Lua");
        let start = lua.find("S.WEAPON = {").unwrap();
        let block = &lua[start..start + lua[start..].find('}').unwrap()];
        let classes: Vec<&str> = block
            .lines()
            .filter_map(|l| l.trim().split(" = ").next())
            .filter(|c| c.starts_with("item_"))
            .collect();
        assert_eq!(classes.len(), 3, "{block}");
        assert!(classes.iter().all(|c| is_found_weapon(c)), "{classes:?}");
    }

    #[test]
    fn info_chunks_fill_a_command_and_keep_every_id_once() {
        let ids: Vec<u32> = (1..=200).chain(1_000_000..1_000_100).collect();
        let chunks = info_chunks(&ids);
        let flat: Vec<u32> = chunks.iter().flat_map(|c| c.iter().copied()).collect();
        assert_eq!(flat, ids);
        for c in &chunks {
            let cmd: Vec<String> = c
                .iter()
                .map(|id| hlamp_check::world::info_command(*id))
                .collect();
            assert!(cmd.join(";").len() <= hlamp_check::world::MAX_COMMAND);
        }
        // Far fewer commands than 16 ids a command.
        assert!(
            chunks.len() < ids.len().div_ceil(16),
            "{} chunks",
            chunks.len()
        );
        assert!(info_chunks(&[]).is_empty());
    }

    /// HM-212: several commands out at once, a new one as soon as one is
    /// answered in every game, and a late game named with what it owes.
    #[test]
    fn asking_keeps_a_few_commands_out_and_names_a_late_game() {
        let ids: Vec<u32> = (1..=1_000).collect();
        let chunks = info_chunks(&ids);
        assert!(
            chunks.len() > WINFO_IN_FLIGHT + 2,
            "{} chunks",
            chunks.len()
        );
        let t0 = Instant::now();
        let mut a = Asking::new(chunks.clone(), 2);
        let first = a.send_more(t0);
        assert_eq!(first.len(), WINFO_IN_FLIGHT);
        assert!(a.send_more(t0).is_empty(), "the window is full");
        // Only the host answers the first command: nothing new goes out.
        for id in first[0] {
            assert!(a.answer(0, *id));
        }
        assert!(a.send_more(t0).is_empty());
        // The client answers it too: one more goes out.
        for id in first[0] {
            assert!(a.answer(1, *id));
            assert!(!a.answer(1, *id), "an answer counts once");
        }
        let more = a.send_more(t0);
        assert_eq!(more, vec![chunks[WINFO_IN_FLIGHT]]);
        // Past the timeout with the client still owing the second command.
        let late = t0 + Duration::from_secs(5);
        for id in first[1] {
            a.answer(0, *id);
        }
        let (game, owed) = a.overdue(late, Duration::from_secs(5)).unwrap();
        assert_eq!(game, 1);
        assert_eq!(owed, first[1].iter().copied().collect());
        assert!(a.overdue(t0, Duration::from_secs(5)).is_none());
        // Everyone answers everything: every chunk went out once, then done.
        let mut sent = WINFO_IN_FLIGHT + 1;
        while !a.done() {
            for id in &ids {
                a.answer(0, *id);
                a.answer(1, *id);
            }
            sent += a.send_more(t0).len();
        }
        assert_eq!(sent, chunks.len());
        assert!(Asking::new(info_chunks(&[]), 2).done());
    }

    /// HM-119: each stuck line counts once, at the first look after it.
    #[test]
    fn a_stuck_line_counts_once_where_it_first_appears() {
        let mut seen = 0;
        let mut log = vec!["ERROR desync: entity 4 (prop_door_rotating -) is stuck".to_string()];
        assert_eq!(stuck_since(&log, &mut seen), log.clone());
        assert!(stuck_since(&log, &mut seen).is_empty());
        log.push("ERROR desync: entity 5 (prop_physics -) is stuck".into());
        assert_eq!(stuck_since(&log, &mut seen), vec![log[1].clone()]);
        assert_eq!(seen, 2);
    }

    #[test]
    fn timing_puts_time_on_the_step_and_part() {
        let mut t = Timing::default();
        t.tick("chapter", "walking", false);
        std::thread::sleep(Duration::from_millis(20));
        t.tick("chapter", "walking", true);
        t.tick("chapter", "", false);
        t.phase("chapter", "walking").fixed += Duration::from_millis(5);
        assert_eq!(t.phases.len(), 2);
        assert_eq!(t.phases[0].name, "chapter: walking");
        assert!(t.phases[0].total >= Duration::from_millis(20));
        assert_eq!(t.phases[0].fast, t.phases[0].total);
        let table = t.table();
        assert!(table.starts_with("timing (s):"), "{table}");
        assert!(
            table.contains("\n  chapter: walking | 0.0") || table.contains("chapter: walking |"),
            "{table}"
        );
        assert!(table.contains("all of the check"), "{table}");
    }
}
