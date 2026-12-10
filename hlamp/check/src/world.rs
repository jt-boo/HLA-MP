//! The addon's world lines and commands (console protocol 3, HM-29).
//!
//! The addon lists the shared entities of a map once it loaded
//! (`hlamp_wlist host|client`: one `WENT` line each, then `WLIST`), reports
//! what happens to them (`WGONE`, `WHP`, `WEVENT`, on the host also `WMOVE`
//! and `WSPAWN`), and takes world commands by id. See `addon/README.md`.
//!
//! On the host the addon gives each listed entity its id (its place in the
//! game's walk order) and is ready at once. On a client the app matches the
//! list to the host's and gives the ids with `hlamp_wids`, then
//! `hlamp_wready`; the addon answers `WREADY`.

use hlamp_net::matching::Local;
use hlamp_net::world::{flags, EntState, QTransform};
use hlamp_net::{Action, Transform};

use crate::protocol::{parse_transform, Tagged};

/// Longest single console command the game runs (510 characters; see
/// `docs/research/hla-modding.md`), with room to spare.
pub const MAX_COMMAND: usize = 480;

/// A listed entity, from `WENT n=<n> id=<id|-> i=<index> class=<c>
/// name=<name|-> pos=<x,y,z>`.
#[derive(Clone, Debug, PartialEq)]
pub struct Went {
    pub n: u32,
    /// Given by the host's addon; `None` on a client until the app gives it.
    pub id: Option<u32>,
    pub index: i32,
    pub class: String,
    pub name: String,
    pub pos: [f32; 3],
}

fn field<'a>(t: &'a Tagged, key: &str) -> Result<&'a str, String> {
    t.get(key)
        .ok_or_else(|| format!("{} line has no {key}", t.tag))
}

fn num<T: std::str::FromStr>(t: &Tagged, key: &str) -> Result<T, String> {
    let v = field(t, key)?;
    v.parse()
        .map_err(|_| format!("{} {key}: {v:?} is not a number", t.tag))
}

fn name_field(t: &Tagged) -> Result<String, String> {
    let n = field(t, "name")?;
    Ok(if n == "-" {
        String::new()
    } else {
        n.to_string()
    })
}

fn point(text: &str) -> Result<[f32; 3], String> {
    let v: Vec<f32> = text
        .split(',')
        .map(|n| {
            n.parse::<f32>()
                .map_err(|_| format!("{n:?} is not a number"))
        })
        .collect::<Result<_, _>>()?;
    if v.len() != 3 || v.iter().any(|x| !x.is_finite()) {
        return Err(format!("{text:?} is not three numbers"));
    }
    Ok([v[0], v[1], v[2]])
}

impl Went {
    pub fn from_tagged(t: &Tagged) -> Result<Went, String> {
        let id = match field(t, "id")? {
            "-" => None,
            v => Some(v.parse().map_err(|_| format!("WENT id: {v:?}"))?),
        };
        Ok(Went {
            n: num(t, "n")?,
            id,
            index: num(t, "i")?,
            class: field(t, "class")?.to_string(),
            name: name_field(t)?,
            pos: point(field(t, "pos")?).map_err(|e| format!("WENT pos: {e}"))?,
        })
    }

    pub fn local(&self) -> Local {
        Local {
            n: self.n,
            class: self.class.clone(),
            name: self.name.clone(),
            pos: self.pos,
        }
    }
}

/// Who caused a change the addon reports (HM-41). A client asks the host for
/// a change only when its own player caused it; anything else that happens
/// in its game (map logic still running, its own AI, physics knocks, game
/// cleanup) is local drift, left for the host's state to put right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cause {
    /// This game's own player: the activator or attacker was the player, a
    /// hand or weapon of theirs, or an object they hold or just threw.
    Player,
    /// Anything else, and lines without `by=` (never a request).
    #[default]
    World,
}

impl Cause {
    fn from_tagged(t: &Tagged) -> Cause {
        match t.get("by") {
            Some("player") => Cause::Player,
            _ => Cause::World,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Cause::Player => "player",
            Cause::World => "world",
        }
    }
}

/// What the addon reports about a listed entity.
#[derive(Clone, Debug, PartialEq)]
pub enum Report {
    /// `WGONE id=<id> by=<player|world>`: it is gone from this game.
    Gone(u32, Cause),
    /// `WHP id=<id> hp=<n> by=<player|world>`: its health changed.
    Health(u32, i32, Cause),
    /// `WEVENT id=<id> out=<output> by=<player|world>`: it fired a hooked
    /// output (pressed, used, touched, solved).
    Event(u32, String, Cause),
    /// `WDOOR id=<id> flags=<f> at=<t|none> by=<player|world>` (HM-30): a
    /// door's state as this game sees it: open, moving and locked bits, and
    /// where it stopped once settled (`none` while it moves). On the host
    /// every change; on a client only when it differs from the host's.
    Door {
        id: u32,
        flags: u16,
        at: Option<Transform>,
        by: Cause,
    },
    /// `WMOVE list=<id>:<x,y,z,p,y,r>|...`: where moving entities are (the
    /// host only).
    Move(Vec<(u32, Transform)>),
    /// `WSPAWN n=<n> i=<index> class=<c> name=<name|-> model=<m|-> at=<t>`:
    /// the host's game made a shared entity after the map loaded.
    Spawn {
        n: u32,
        class: String,
        name: String,
        model: String,
        at: Transform,
    },
}

impl Report {
    /// Reads a world report line; `Ok(None)` for any other tag.
    pub fn from_tagged(t: &Tagged) -> Result<Option<Report>, String> {
        Ok(Some(match t.tag.as_str() {
            "WGONE" => Report::Gone(num(t, "id")?, Cause::from_tagged(t)),
            "WHP" => Report::Health(num(t, "id")?, num(t, "hp")?, Cause::from_tagged(t)),
            "WEVENT" => Report::Event(
                num(t, "id")?,
                field(t, "out")?.to_string(),
                Cause::from_tagged(t),
            ),
            "WDOOR" => Report::Door {
                id: num(t, "id")?,
                flags: num(t, "flags")?,
                at: parse_transform(field(t, "at")?)?,
                by: Cause::from_tagged(t),
            },
            "WMOVE" => {
                let mut list = Vec::new();
                for part in field(t, "list")?.split('|').filter(|p| !p.is_empty()) {
                    let (id, tr) = part
                        .split_once(':')
                        .ok_or_else(|| format!("WMOVE part {part:?} has no ':'"))?;
                    let id: u32 = id.parse().map_err(|_| format!("WMOVE id {id:?}"))?;
                    let tr = parse_transform(tr)?.ok_or("WMOVE transform is none")?;
                    list.push((id, tr));
                }
                Report::Move(list)
            }
            "WSPAWN" => {
                let model = field(t, "model")?;
                Report::Spawn {
                    n: num(t, "n")?,
                    class: field(t, "class")?.to_string(),
                    name: name_field(t)?,
                    model: if model == "-" {
                        String::new()
                    } else {
                        model.to_string()
                    },
                    at: parse_transform(field(t, "at")?)?.ok_or("WSPAWN at is none")?,
                }
            }
            _ => return Ok(None),
        }))
    }
}

/// `hlamp_wlist host|client`: list the shared entities (and on a client,
/// take away the authority of shared logic).
pub fn list_command(host: bool) -> String {
    format!("hlamp_wlist {}", if host { "host" } else { "client" })
}

/// `hlamp_wids n_id,n_id,...` commands giving a client's entities the
/// host's ids, each under the game's length limit, then `hlamp_wready`.
/// (Not `n:id`: the game's console splits arguments at `:`.)
pub fn ids_commands(ids: &[(u32, u32)]) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::from("hlamp_wids ");
    let empty = cur.len();
    for (n, id) in ids {
        let pair = format!("{n}_{id}");
        if cur.len() + pair.len() + 1 > MAX_COMMAND {
            out.push(std::mem::replace(&mut cur, String::from("hlamp_wids ")));
        }
        if cur.len() > empty {
            cur.push(',');
        }
        cur.push_str(&pair);
    }
    if cur.len() > empty {
        out.push(cur);
    }
    out.push("hlamp_wready".to_string());
    out
}

fn health_arg(hp: Option<i32>) -> String {
    hp.map_or("-".to_string(), |h| h.to_string())
}

fn set_args(id: u32, s: &EntState) -> String {
    let rest = s.rest.as_ref().map_or("-".to_string(), transform_args);
    format!(
        "hlamp_wset {id} {} {} {} {rest}",
        s.flags,
        health_arg(s.health),
        s.count
    )
}

/// `hlamp_wset <id> <flags> <hp|-> <count> <x y z pitch yaw roll|->`: the
/// host's state for an entity, applied in a client's game as a replay (the
/// addon records it and doesn't report it back). `count` is a button's
/// presses (each new one is replayed once); the transform is where a door
/// stopped (HM-30).
pub fn set_command(id: u32, state: &EntState) -> String {
    set_args(id, state)
}

/// The same with `force`: puts an entity back to the host's state after
/// local drift or a refused request (HM-41). Unlike a plain set, the addon
/// re-applies every part (open or closed, locked or not, health, where a
/// door stands), since the game may differ from the state it last recorded.
pub fn restore_command(id: u32, state: &EntState) -> String {
    format!("{} force", set_args(id, state))
}

/// Doors (HM-30): shared as state (open, closed, moving, locked, where they
/// stopped), never by replaying their outputs.
pub fn is_door(class: &str) -> bool {
    class.starts_with("prop_door_rotating") || class.starts_with("func_door")
}

/// The output a press of a button of this class fires (HM-30), if it is
/// one: a press is shared as a count, each new press replayed once.
pub fn press_output(class: &str) -> Option<&'static str> {
    if class.starts_with("func_physical_button") {
        Some("OnIn")
    } else if class.starts_with("func_button") {
        Some("OnPressed")
    } else {
        None
    }
}

/// Triggers a player's touch fires (HM-30). On a client they are disabled
/// (rule 4); the addon tests whether its player is inside and asks the host.
pub fn is_touch_trigger(class: &str) -> bool {
    class == "trigger_once" || class == "trigger_multiple"
}

/// Outputs that are something a player did (a press, a touch) rather than a
/// state: a client's report of one is never an echo of the host's state.
pub fn is_action(out: &str) -> bool {
    matches!(out, "OnIn" | "OnPressed" | "OnStartTouch" | "OnEndTouch")
}

/// A number with no more digits than it needs (fixed-point values are
/// exact: 1/32 steps have at most five decimals).
fn exact(v: f32) -> String {
    let s = format!("{v:.5}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

fn transform_args(t: &QTransform) -> String {
    let f = t.to_transform();
    format!(
        "{} {} {} {} {} {}",
        exact(f.pos[0]),
        exact(f.pos[1]),
        exact(f.pos[2]),
        exact(f.ang[0]),
        exact(f.ang[1]),
        exact(f.ang[2])
    )
}

/// `hlamp_wmove <id> <x y z pitch yaw roll>`: one command per entity (all
/// joined with `;` into one packet by the caller).
pub fn move_commands(list: &[(u32, QTransform)]) -> Vec<String> {
    list.iter()
        .map(|(id, t)| format!("hlamp_wmove {id} {}", transform_args(t)))
        .collect()
}

fn word(s: &str) -> String {
    if s.is_empty() {
        "-".to_string()
    } else {
        s.chars()
            .map(|c| {
                if c.is_whitespace() || c == ';' || c == '"' {
                    '_'
                } else {
                    c
                }
            })
            .collect()
    }
}

/// `hlamp_wspawn <id> <class> <model|-> <x y z pitch yaw roll> <name|->`:
/// make an entity the host's game made.
pub fn spawn_command(id: u32, class: &str, model: &str, at: &QTransform, name: &str) -> String {
    format!(
        "hlamp_wspawn {id} {} {} {} {}",
        word(class),
        word(model),
        transform_args(at),
        word(name)
    )
}

/// `hlamp_wid <n> <id>`: the host's addon gives a spawned entity its id.
pub fn spawned_id_command(n: u32, id: u32) -> String {
    format!("hlamp_wid {n} {id}")
}

/// `hlamp_wdo <id> remove | fire <output> [slot] | damage <n>`: the host's
/// app applies a client's request to its own game. Not a replay: the result
/// is reported like any change, and goes to everyone. `slot` is the asking
/// player's: for a touch the addon checks that player's avatar is inside
/// the trigger (HM-30).
pub fn do_command(id: u32, action: &Action, slot: Option<u8>) -> String {
    match action {
        Action::Remove => format!("hlamp_wdo {id} remove"),
        Action::Event(out) => match slot {
            Some(s) => format!("hlamp_wdo {id} fire {} {s}", word(out)),
            None => format!("hlamp_wdo {id} fire {}", word(out)),
        },
        Action::Damage(n) => format!("hlamp_wdo {id} damage {n}"),
    }
}

/// `hlamp_winfo <id>`: the addon answers `WINFO id=<id> valid=<0|1>
/// known=<flags> hp=<n|->`, for checks.
pub fn info_command(id: u32) -> String {
    format!("hlamp_winfo {id}")
}

/// What a player's output means for the entity's shared state: the flags it
/// sets and clears. Outputs not named here change no flag (they still go to
/// the host as a request on a client). A button's press (`OnIn`,
/// `OnPressed`) is counted, not a flag (HM-30): a button pops back out.
pub fn output_flags(out: &str) -> (u16, u16) {
    match out {
        "OnOpen" | "OnFullyOpen" => (flags::OPEN, 0),
        "OnClose" | "OnFullyClosed" => (0, flags::OPEN),
        "OnLockedUse" => (flags::LOCKED, 0),
        "OnBreak" => (flags::BROKEN, 0),
        "OnHackSuccess" | "OnCompleted" | "OnPowerOn" | "OnSolved" => (flags::SOLVED, 0),
        "OnTrigger" | "OnStartTouch" | "OnUser1" => (flags::FIRED, 0),
        _ => (0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::parse;

    #[test]
    fn reads_went_lines() {
        let t =
            parse("HLAMP 3 WENT n=12 id=12 i=301 class=prop_physics name=- pos=1.50,-2.00,64.00")
                .unwrap();
        let w = Went::from_tagged(&t).unwrap();
        assert_eq!(w.n, 12);
        assert_eq!(w.id, Some(12));
        assert_eq!(w.index, 301);
        assert_eq!(w.name, "");
        assert_eq!(w.pos, [1.5, -2.0, 64.0]);
        let t = parse("HLAMP 3 WENT n=3 id=- i=4 class=c name=door pos=0,0,0").unwrap();
        assert_eq!(Went::from_tagged(&t).unwrap().id, None);
        let bad = parse("HLAMP 3 WENT n=3 id=- i=4 class=c name=door pos=0,0").unwrap();
        assert!(Went::from_tagged(&bad).is_err());
    }

    #[test]
    fn reads_reports() {
        let r = |l: &str| Report::from_tagged(&parse(l).unwrap()).unwrap();
        assert_eq!(r("HLAMP 3 WGONE id=4"), Some(Report::Gone(4, Cause::World)));
        assert_eq!(
            r("HLAMP 3 WGONE id=4 by=player"),
            Some(Report::Gone(4, Cause::Player))
        );
        assert_eq!(
            r("HLAMP 3 WHP id=4 hp=-3 by=world"),
            Some(Report::Health(4, -3, Cause::World))
        );
        assert_eq!(
            r("HLAMP 3 WHP id=4 hp=-3 by=player"),
            Some(Report::Health(4, -3, Cause::Player))
        );
        assert_eq!(
            r("HLAMP 3 WEVENT id=9 out=OnPressed"),
            Some(Report::Event(9, "OnPressed".into(), Cause::World))
        );
        assert_eq!(
            r("HLAMP 3 WDOOR id=5 flags=130 at=none by=player"),
            Some(Report::Door {
                id: 5,
                flags: 130,
                at: None,
                by: Cause::Player
            })
        );
        match r("HLAMP 3 WDOOR id=5 flags=2 at=1.00,2.00,3.00,0.00,-20.00,0.00").unwrap() {
            Report::Door { at: Some(t), by, .. } => {
                assert_eq!(t.ang[1], -20.0);
                assert_eq!(by, Cause::World);
            }
            other => panic!("{other:?}"),
        }
        match r("HLAMP 3 WMOVE list=1:1.00,2.00,3.00,0.00,90.00,0.00|2:0,0,0,0,0,0").unwrap() {
            Report::Move(l) => {
                assert_eq!(l.len(), 2);
                assert_eq!(l[0].0, 1);
                assert_eq!(l[0].1.ang[1], 90.0);
            }
            other => panic!("{other:?}"),
        }
        match r("HLAMP 3 WSPAWN n=990 i=991 class=npc_headcrab name=- model=- at=1,2,3,0,0,0")
            .unwrap()
        {
            Report::Spawn { n, name, model, .. } => {
                assert_eq!((n, name.as_str(), model.as_str()), (990, "", ""));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(r("HLAMP 3 PONG id=1"), None);
        assert!(Report::from_tagged(&parse("HLAMP 3 WHP id=x hp=1").unwrap()).is_err());
    }

    #[test]
    fn ids_commands_fit_the_console_and_end_with_ready() {
        let ids: Vec<(u32, u32)> = (0..1400).map(|n| (n, 100_000 + n)).collect();
        let cmds = ids_commands(&ids);
        assert_eq!(cmds.last().unwrap(), "hlamp_wready");
        let mut back = Vec::new();
        for c in &cmds[..cmds.len() - 1] {
            assert!(c.len() <= MAX_COMMAND, "{} characters", c.len());
            assert_eq!(c.split_whitespace().count(), 2, "one argument");
            for pair in c["hlamp_wids ".len()..].split(',') {
                let (n, id) = pair.split_once('_').unwrap();
                back.push((n.parse().unwrap(), id.parse().unwrap()));
            }
        }
        assert_eq!(back, ids);
        assert_eq!(ids_commands(&[]), vec!["hlamp_wready".to_string()]);
    }

    #[test]
    fn transforms_go_to_the_game_exactly() {
        let q = QTransform {
            pos: [1, -33, 0],
            ang: [-1, 18000, 4550],
        };
        let c = move_commands(&[(7, q)]);
        assert_eq!(
            c,
            vec!["hlamp_wmove 7 0.03125 -1.03125 0 -0.01 180 45.5".to_string()]
        );
        // What the game is told quantises back to the same numbers.
        let words: Vec<f32> = c[0]
            .split_whitespace()
            .skip(2)
            .map(|w| w.parse().unwrap())
            .collect();
        let t = Transform {
            pos: [words[0], words[1], words[2]],
            ang: [words[3], words[4], words[5]],
        };
        assert_eq!(QTransform::from_transform(&t), q);
    }

    #[test]
    fn commands_are_single_words_where_needed() {
        let st = |flags: u16, health: Option<i32>| EntState {
            flags,
            health,
            ..EntState::default()
        };
        assert_eq!(set_command(3, &st(5, None)), "hlamp_wset 3 5 - 0 -");
        assert_eq!(set_command(3, &st(0, Some(-2))), "hlamp_wset 3 0 -2 0 -");
        assert_eq!(
            restore_command(3, &st(2, Some(40))),
            "hlamp_wset 3 2 40 0 - force"
        );
        let door = EntState {
            flags: flags::OPEN,
            count: 4,
            rest: Some(QTransform {
                pos: [32, 64, -16],
                ang: [0, 9000, 0],
            }),
            ..EntState::default()
        };
        assert_eq!(set_command(7, &door), "hlamp_wset 7 2 - 4 1 2 -0.5 0 90 0");
        assert_eq!(do_command(3, &Action::Remove, None), "hlamp_wdo 3 remove");
        assert_eq!(
            do_command(3, &Action::Event("On Pressed;quit".into()), None),
            "hlamp_wdo 3 fire On_Pressed_quit"
        );
        assert_eq!(
            do_command(3, &Action::Event("OnStartTouch".into()), Some(2)),
            "hlamp_wdo 3 fire OnStartTouch 2"
        );
        assert_eq!(
            spawn_command(9, "npc_headcrab", "", &QTransform::default(), "a b"),
            "hlamp_wspawn 9 npc_headcrab - 0 0 0 0 0 0 a_b"
        );
    }

    #[test]
    fn kinds_of_entity() {
        assert!(is_door("prop_door_rotating_physics"));
        assert!(is_door("func_door_rotating"));
        assert!(!is_door("func_movelinear"));
        assert_eq!(press_output("func_physical_button"), Some("OnIn"));
        assert_eq!(press_output("func_button"), Some("OnPressed"));
        assert_eq!(press_output("prop_animinteractable"), None);
        assert!(is_touch_trigger("trigger_once"));
        assert!(!is_touch_trigger("trigger_look"));
        assert!(is_action("OnStartTouch") && !is_action("OnOpen"));
        assert_eq!(output_flags("OnIn"), (0, 0));
    }

    /// The addon's flag numbers are the session's.
    #[test]
    fn flag_numbers_match_lua() {
        let lua = std::fs::read_to_string(
            crate::repo_addon_dir().join("scripts/vscripts/hlamp_main.lua"),
        )
        .unwrap();
        for (name, v) in [
            ("REMOVED", flags::REMOVED),
            ("OPEN", flags::OPEN),
            ("LOCKED", flags::LOCKED),
            ("FIRED", flags::FIRED),
            ("SOLVED", flags::SOLVED),
            ("BROKEN", flags::BROKEN),
            ("ON", flags::ON),
            ("MOVING", flags::MOVING),
        ] {
            let want = format!("WF_{name} = {v}\n");
            assert!(
                lua.contains(&want),
                "hlamp_main.lua should say `{}`",
                want.trim()
            );
        }
    }
}
