//! Route files for the chapter run (HM-36): where the players go and what
//! they do, step by step, through a chapter's maps.
//!
//! Without a headset the players can't walk, so a route moves them with
//! `setpos` from waypoint to waypoint and does by console what a player
//! without VR can't: open a door, solve a puzzle, turn a wheel. After every
//! step the chapter run compares the two games' shared worlds.
//!
//! One instruction per line; `#` starts a comment:
//!
//! ```text
//! map a2_quarantine_entrance      the map the run starts in (first line)
//! speed real                      HM-217: the run goes at real time (before
//!                                 the first step): a route of scenes, whose
//!                                 delays are game time. The chapter run then
//!                                 refuses `--fast N` above 1 and runs at 1
//!                                 without being told (`--real-time`)
//! step the toner port            a new step, with a name for the report
//! go -900 1150 100                both players (and the bots, around the
//!                                 host's player) to this point (feet)
//! host -900 1150 100              only the host's player
//! client -900 1150 100            only the client's player
//! fire host @intro_door Open      `ent_fire @intro_door Open` in that game
//! solve client toner_path_*       solve the shared puzzles of that name
//!                                 (`*` matches any run of letters) in that
//!                                 game, as its player: a hack, the console,
//!                                 a wire path's power, a wheel all the way
//!                                 (the player is put next to it first when
//!                                 it is more than 200 units away)
//! press client 8271_winch_buttons_c   press the shared buttons of that name
//!                                 in that game, as its player (put next to
//!                                 it first, as for solve)
//! output client gg_training OnComplete
//!                                 HM-93: that game's player sets off the
//!                                 output of the shared entities of that name
//!                                 (`*` as for solve), as a hand would (a
//!                                 training's OnComplete, a pickup's
//!                                 OnPlayerPickup, OnHandsUp): the host's game
//!                                 fires it, its player the activator; a
//!                                 client's goes to the host as its player's
//!                                 doing does, and the host's game runs it for
//!                                 that player (the player put next to it
//!                                 first, as for solve; the step waits until
//!                                 the host took or refused it). The host's
//!                                 player can also name an entity that isn't
//!                                 shared (one exact name)
//! shoot client 5928_npc_zombie_* head 25
//!                                 HM-102: that game's player shoots the
//!                                 living shared enemies of that name (`*` as
//!                                 for solve) until each is dead, at a part
//!                                 (head, chest or center, the default) for
//!                                 that much damage a shot (25 by default): a
//!                                 client's shot is `hlamp_wshoot`, a gun's
//!                                 ray from its player's eyes on the enemy's
//!                                 puppet, which the host's game applies; the
//!                                 host's player's is `hlamp_wdamage ID DMG
//!                                 player` in its own game. Before each shot
//!                                 the player is put next to it when it is
//!                                 more than 200 units away; an enemy still alive after 40
//!                                 shots, or 30 misses in a row, is one of
//!                                 the step's differences
//! cmd client hlamp_whurt 11 0     any console command in that game
//! wait 3                          let the games run (seconds)
//! change a2_pistol -3413 3196 28  the host's player to this point (the
//!                                 level change): both games must load the
//!                                 map and share its world again
//! change a2_headcrabs_tunnel -424 -2112 -556 change_level_to_headcrabs_tunnel
//!                                 the host's player put at the point (its
//!                                 landmark, say), then `ent_fire TRIGGER
//!                                 ChangeLevel` there: for a trigger whose
//!                                 middle is no place to stand
//! fire host relay_stun_player Trigger
//! load a1_intro_world_2           HM-90: the host's map logic loads this map
//!                                 by itself (a `map` command, as
//!                                 `a1_intro_world`'s end does, not a level
//!                                 change): wait until both games run it and
//!                                 share its world again, with a new map
//!                                 generation since the step began. The step
//!                                 sets it off first (a `fire`, say)
//! near -865 2452 400 96           HM-51: once the step settles, both players
//!                                 stand within 96 units of the point
//!                                 (where a scene leaves them)
//! near client -228 1146 390 48    HM-366: only that player (a teleport that
//!                                 moves one player)
//! same @traincar_movelinear       HM-51: once the step settles, the shared
//!                                 entities of that name stand at the same
//!                                 place in both games (a scene's moving part)
//! on 7336_cfence_barrier_brush 0  HM-92: once the step settles, the shared
//!                                 entities of that name are on (1) or off
//!                                 (0) in both games (a Combine fence, a
//!                                 wire path)
//! ```

use std::fmt;

/// HM-102: a `shoot`'s damage a shot when the route names none.
pub const DEFAULT_SHOT_DAMAGE: u32 = 25;

/// Which game an instruction is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Host,
    Client,
}

impl Who {
    /// The game's index in the run (host 0, client 1).
    pub fn index(self) -> usize {
        match self {
            Who::Host => 0,
            Who::Client => 1,
        }
    }
}

impl fmt::Display for Who {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Who::Host => "host",
            Who::Client => "client",
        })
    }
}

/// One thing a step does.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Both players (and the bots around the host's) to this point.
    Go([f32; 3]),
    /// One player to this point.
    Put(Who, [f32; 3]),
    /// `ent_fire <target> <input> [param]` in that game.
    Fire(Who, String, String, Option<String>),
    /// Solve the shared puzzles with this name (or name prefix, `*`).
    Solve(Who, String),
    /// Press the shared buttons with this name (or name prefix, `*`).
    Press(Who, String),
    /// HM-93: that game's player sets off this output of the shared
    /// entities with this name (or name prefix, `*`): (who, name, output).
    Output(Who, String, String),
    /// HM-102: that game's player shoots the living shared enemies with
    /// this name (or name prefix, `*`) until each is dead: (who, name, part
    /// aimed at: head, chest or center, damage a shot).
    Shoot(Who, String, String, u32),
    /// A console command in that game.
    Cmd(Who, String),
    /// Let the games run this many seconds.
    Wait(f32),
    /// The host's player to this point; both games must load this map.
    /// With a trigger, the player is put there and the trigger's
    /// `ChangeLevel` fired by console.
    Change(String, [f32; 3], Option<String>),
    /// HM-90: the host's map logic loads this map by itself (a `map`
    /// command, no landmark): both games must come to run it, and share
    /// its world in a new map generation. An earlier action sets it off.
    Load(String),
    /// HM-51: when the step is compared, both players must stand within
    /// this many units of the point (where a scene leaves them). HM-366:
    /// with a player, only that one (a teleport that moves one player).
    Near([f32; 3], f32, Option<Who>),
    /// HM-51: when the step is compared, the shared entities of this name
    /// must stand at the same place in both games (a scene's moving part).
    Same(String),
    /// HM-92: when the step is compared, the shared entities of this name
    /// must be on (true) or off in both games (`on` in `hlamp_winfo`).
    On(String, bool),
}

/// A named step: its actions, then the worlds are compared.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub name: String,
    /// The route file's line the step starts on.
    pub line: usize,
    pub actions: Vec<Action>,
}

/// A whole route.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// The map the run starts in.
    pub map: String,
    /// HM-217: the route's `speed real` line: it must run at real time.
    pub real_time: bool,
    pub steps: Vec<Step>,
}

impl Route {
    /// The maps the route goes through, in order (the start map first).
    pub fn maps(&self) -> Vec<String> {
        let mut out = vec![self.map.clone()];
        for s in &self.steps {
            for a in &s.actions {
                if let Action::Change(m, _, _) | Action::Load(m) = a {
                    out.push(m.clone());
                }
            }
        }
        out
    }

    /// HM-217: the time scale the chapter run goes at, from what was asked
    /// on the command line (`--fast N`, or 1 for `--real-time`; `None` when
    /// neither was given) and the default. A route with `speed real` runs at
    /// 1, and refuses a `--fast` above 1: its scenes' delays are game time,
    /// so sped up it would fail for no fault of the sync.
    pub fn time_scale(&self, asked: Option<f32>, default: f32) -> Result<f32, String> {
        if !self.real_time {
            return Ok(asked.unwrap_or(default));
        }
        match asked {
            Some(s) if s > 1.0 => Err(format!(
                "this route runs at real time (its `speed real` line: its scenes' delays are game time), so --fast {s} would only make it fail; leave --fast out"
            )),
            _ => Ok(1.0),
        }
    }

    /// P-6-F-21: the part of the route from one step on, so a fix can be
    /// run around the step it fixes without the whole chapter before it or
    /// a hand copy of the route. `which` is the step's number as the run
    /// prints it (`step 12/42`, counting from 1) or its name, whole and
    /// exact. The part starts in the map the players are in when that step
    /// begins: the last `change` or `load` before it, or the route's first
    /// map. It keeps `speed real`. What the steps before it did (a door
    /// opened, a weapon taken, a scene played) is not done. Returns the
    /// part and the step's number in the whole route.
    pub fn from_step(&self, which: &str) -> Result<(Route, usize), String> {
        let which = which.trim();
        let total = self.steps.len();
        let index = match which.parse::<usize>() {
            Ok(n) if (1..=total).contains(&n) => n - 1,
            Ok(n) => return Err(format!("--from {n}: the route has steps 1 to {total}")),
            Err(_) => {
                let found: Vec<usize> = (0..total)
                    .filter(|&i| self.steps[i].name == which)
                    .collect();
                let why = match found.as_slice() {
                    [i] => return self.part_from(*i),
                    [] => "no step is named so (give its number or its whole name)".to_string(),
                    _ => format!("{} steps are named so; give the step's number", found.len()),
                };
                return Err(format!("--from \"{which}\": {why}"));
            }
        };
        self.part_from(index)
    }

    /// The route from step `index` (counting from 0) on, started in the map
    /// that step is in, with the step's number (from 1).
    fn part_from(&self, index: usize) -> Result<(Route, usize), String> {
        let mut map = self.map.clone();
        for s in &self.steps[..index] {
            for a in &s.actions {
                if let Action::Change(m, _, _) | Action::Load(m) = a {
                    map = m.clone();
                }
            }
        }
        Ok((
            Route {
                map,
                real_time: self.real_time,
                steps: self.steps[index..].to_vec(),
            },
            index + 1,
        ))
    }

    /// Reads a route. Errors name the line.
    pub fn parse(text: &str) -> Result<Route, String> {
        let mut map: Option<String> = None;
        let mut real_time = false;
        let mut steps: Vec<Step> = Vec::new();
        for (n, raw) in text.lines().enumerate() {
            let n = n + 1;
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let err = |e: &str| format!("route line {n}: {e}: {line}");
            let words: Vec<&str> = line.split_whitespace().collect();
            let (verb, rest) = (words[0], &words[1..]);
            if verb == "map" {
                if map.is_some() {
                    return Err(err(
                        "only one `map` line (at the start); use `change` for a level change",
                    ));
                }
                match rest {
                    [m] if is_map_name(m) => map = Some(m.to_string()),
                    _ => return Err(err("`map` takes one map name")),
                }
                continue;
            }
            if map.is_none() {
                return Err(err("the route must start with `map NAME`"));
            }
            if verb == "speed" {
                if !steps.is_empty() {
                    return Err(err("`speed` goes before the first `step`"));
                }
                if real_time {
                    return Err(err("only one `speed` line"));
                }
                match rest {
                    ["real"] => real_time = true,
                    _ => return Err(err("`speed` takes `real` (the run goes at real time)")),
                }
                continue;
            }
            if verb == "step" {
                if rest.is_empty() {
                    return Err(err("`step` needs a name"));
                }
                steps.push(Step {
                    name: rest.join(" "),
                    line: n,
                    actions: Vec::new(),
                });
                continue;
            }
            let Some(step) = steps.last_mut() else {
                return Err(err("an action before the first `step`"));
            };
            let who = |w: &str| match w {
                "host" => Ok(Who::Host),
                "client" => Ok(Who::Client),
                _ => Err(err("expected host or client")),
            };
            let action = match verb {
                "go" => Action::Go(point(rest).ok_or_else(|| err("`go` takes X Y Z"))?),
                "host" | "client" => Action::Put(
                    who(verb)?,
                    point(rest).ok_or_else(|| err("expected X Y Z"))?,
                ),
                "fire" => match rest {
                    [w, target, input] => {
                        Action::Fire(who(w)?, target.to_string(), input.to_string(), None)
                    }
                    [w, target, input, param] => Action::Fire(
                        who(w)?,
                        target.to_string(),
                        input.to_string(),
                        Some(param.to_string()),
                    ),
                    _ => return Err(err("`fire` takes host|client TARGET INPUT [PARAM]")),
                },
                "solve" => match rest {
                    [w, name] => Action::Solve(who(w)?, name.to_string()),
                    _ => return Err(err("`solve` takes host|client NAME")),
                },
                "press" => match rest {
                    [w, name] => Action::Press(who(w)?, name.to_string()),
                    _ => return Err(err("`press` takes host|client NAME")),
                },
                "output" => match rest {
                    [w, name, out]
                        if is_map_name(&name.replace('*', "x"))
                            && out.starts_with("On")
                            && out.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') =>
                    {
                        Action::Output(who(w)?, name.to_string(), out.to_string())
                    }
                    _ => return Err(err("`output` takes host|client NAME OUTPUT (OnSomething)")),
                },
                "shoot" => {
                    let bad = || err("`shoot` takes host|client NAME [head|chest|center] [DAMAGE]");
                    let (w, name, more) = match rest {
                        [w, name, more @ ..] if more.len() <= 2 => (w, name, more),
                        _ => return Err(bad()),
                    };
                    if !is_map_name(&name.replace('*', "x")) {
                        return Err(bad());
                    }
                    let (mut aim, mut dmg) = ("center".to_string(), DEFAULT_SHOT_DAMAGE);
                    for (i, m) in more.iter().enumerate() {
                        match (i, *m) {
                            (0, "head" | "chest" | "center") => aim = m.to_string(),
                            (_, d)
                                if d.parse::<u32>().is_ok_and(|d| d > 0) && i + 1 == more.len() =>
                            {
                                dmg = d.parse().unwrap()
                            }
                            _ => return Err(bad()),
                        }
                    }
                    Action::Shoot(who(w)?, name.to_string(), aim, dmg)
                }
                "cmd" => match rest {
                    [w, cmd @ ..] if !cmd.is_empty() => Action::Cmd(who(w)?, cmd.join(" ")),
                    _ => return Err(err("`cmd` takes host|client COMMAND")),
                },
                "wait" => match rest {
                    [s] => Action::Wait(
                        s.parse()
                            .ok()
                            .filter(|s: &f32| s.is_finite() && *s >= 0.0 && *s <= 600.0)
                            .ok_or_else(|| err("`wait` takes seconds (0 to 600)"))?,
                    ),
                    _ => return Err(err("`wait` takes seconds")),
                },
                "change" => match rest {
                    [m, x, y, z] if is_map_name(m) => Action::Change(
                        m.to_string(),
                        point(&[x, y, z])
                            .ok_or_else(|| err("`change` takes MAP X Y Z [TRIGGER]"))?,
                        None,
                    ),
                    [m, x, y, z, t] if is_map_name(m) && is_map_name(t.trim_start_matches('@')) => {
                        Action::Change(
                            m.to_string(),
                            point(&[x, y, z])
                                .ok_or_else(|| err("`change` takes MAP X Y Z [TRIGGER]"))?,
                            Some(t.to_string()),
                        )
                    }
                    _ => return Err(err("`change` takes MAP X Y Z [TRIGGER]")),
                },
                "load" => match rest {
                    [m] if is_map_name(m) => Action::Load(m.to_string()),
                    _ => return Err(err("`load` takes one map name")),
                },
                "near" => {
                    let bad = || err("`near` takes [host|client] X Y Z UNITS");
                    let (one, x, y, z, r) = match rest {
                        [x, y, z, r] => (None, x, y, z, r),
                        [w, x, y, z, r] => (Some(who(w)?), x, y, z, r),
                        _ => return Err(bad()),
                    };
                    Action::Near(
                        point(&[x, y, z]).ok_or_else(bad)?,
                        r.parse()
                            .ok()
                            .filter(|r: &f32| r.is_finite() && *r > 0.0)
                            .ok_or_else(bad)?,
                        one,
                    )
                }
                "same" => match rest {
                    [name] if is_map_name(name.trim_start_matches('@')) => {
                        Action::Same(name.to_string())
                    }
                    _ => return Err(err("`same` takes an entity NAME")),
                },
                "on" => match rest {
                    [name, v] if is_map_name(name) && (*v == "0" || *v == "1") => {
                        Action::On(name.to_string(), *v == "1")
                    }
                    _ => return Err(err("`on` takes an entity NAME and 0 or 1")),
                },
                _ => return Err(err("unknown instruction")),
            };
            step.actions.push(action);
        }
        let map = map.ok_or("the route is empty: it needs `map NAME` and steps")?;
        if steps.is_empty() {
            return Err("the route has no steps".into());
        }
        Ok(Route {
            map,
            real_time,
            steps,
        })
    }
}

fn is_map_name(m: &str) -> bool {
    !m.is_empty()
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn point(words: &[&str]) -> Option<[f32; 3]> {
    match words {
        [x, y, z] => {
            let v: Vec<f32> = [x, y, z]
                .iter()
                .map(|w| w.parse::<f32>().ok().filter(|f| f.is_finite()))
                .collect::<Option<_>>()?;
            Some([v[0], v[1], v[2]])
        }
        _ => None,
    }
}

/// Whether a shared entity's name matches a route's `solve` or `press`
/// name: the same, where each `*` stands for any run of characters (none
/// too). An empty name never matches.
pub fn name_matches(pattern: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return name == pattern;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !name.starts_with(first) || name.len() < first.len() + last.len() || !name.ends_with(last) {
        return false;
    }
    let mut rest = &name[first.len()..name.len() - last.len()];
    for mid in &parts[1..parts.len() - 1] {
        match rest.find(mid) {
            Some(i) => rest = &rest[i + mid.len()..],
            None => return false,
        }
    }
    true
}

/// The route for chapter 2 (`crates/bot/routes/chapter2.route`).
pub fn default_route_path() -> std::path::PathBuf {
    hlamp_check::repo_root()
        .join("crates")
        .join("bot")
        .join("routes")
        .join("chapter2.route")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_instruction() {
        let r = Route::parse(
            "# a route\n\
             map a2_pistol\n\
             step first one   # the start\n\
             go 1 2.5 -3\n\
             host 4 5 6\n\
             client 7 8 9\n\
             fire host @door Open\n\
             fire client relay Trigger 2\n\
             solve client toner_path_*\n\
             press host winch_*\n\
             cmd host hlamp_whurt 11 0\n\
             wait 1.5\n\
             step second\n\
             change a2_hideout -1976 -898 440\n\
             change a2_x 1 2 3 @to_x\n\
             step third\n\
             fire host relay_stun_player Trigger\n\
             load a1_intro_world_2\n",
        )
        .unwrap();
        assert_eq!(r.map, "a2_pistol");
        assert_eq!(r.steps.len(), 3);
        assert_eq!(r.steps[0].name, "first one");
        assert_eq!(r.steps[0].line, 3);
        assert_eq!(
            r.steps[0].actions,
            vec![
                Action::Go([1.0, 2.5, -3.0]),
                Action::Put(Who::Host, [4.0, 5.0, 6.0]),
                Action::Put(Who::Client, [7.0, 8.0, 9.0]),
                Action::Fire(Who::Host, "@door".into(), "Open".into(), None),
                Action::Fire(
                    Who::Client,
                    "relay".into(),
                    "Trigger".into(),
                    Some("2".into())
                ),
                Action::Solve(Who::Client, "toner_path_*".into()),
                Action::Press(Who::Host, "winch_*".into()),
                Action::Cmd(Who::Host, "hlamp_whurt 11 0".into()),
                Action::Wait(1.5),
            ]
        );
        assert_eq!(
            r.steps[1].actions,
            vec![
                Action::Change("a2_hideout".into(), [-1976.0, -898.0, 440.0], None),
                Action::Change("a2_x".into(), [1.0, 2.0, 3.0], Some("@to_x".into())),
            ]
        );
        assert_eq!(
            r.steps[2].actions,
            vec![
                Action::Fire(
                    Who::Host,
                    "relay_stun_player".into(),
                    "Trigger".into(),
                    None
                ),
                Action::Load("a1_intro_world_2".into()),
            ]
        );
        assert_eq!(
            r.maps(),
            vec!["a2_pistol", "a2_hideout", "a2_x", "a1_intro_world_2"]
        );
    }

    #[test]
    fn refuses_bad_lines_with_the_line_number() {
        for (text, want) in [
            ("step x\n", "line 1"),
            ("map a\nmap b\n", "line 2"),
            ("map a\ngo 1 2 3\n", "before the first `step`"),
            ("map a\nstep s\ngo 1 2\n", "line 3"),
            ("map a\nstep s\nfly 1 2 3\n", "unknown instruction"),
            ("map a\nstep s\nfire bot x y\n", "host or client"),
            ("map a\nstep s\nwait -1\n", "seconds"),
            ("map a\nstep s\nchange a;b 1 2 3\n", "MAP X Y Z"),
            ("map a\nstep s\nchange b 1 2 3 x;quit\n", "MAP X Y Z"),
            ("map a\nstep s\nload\n", "one map name"),
            ("map a\nstep s\nload b c\n", "one map name"),
            ("map a\nstep s\nload b;quit\n", "one map name"),
            ("map a\nstep s\nnear 1 2 3\n", "X Y Z UNITS"),
            ("map a\nstep s\nnear 1 2 3 -4\n", "X Y Z UNITS"),
            ("map a\nstep s\nsame a;quit\n", "NAME"),
            ("map a\nstep s\noutput client gg_training\n", "NAME OUTPUT"),
            (
                "map a\nstep s\noutput bot gg_training OnComplete\n",
                "host or client",
            ),
            (
                "map a\nstep s\noutput host a;quit OnComplete\n",
                "NAME OUTPUT",
            ),
            (
                "map a\nstep s\noutput host gg_training Trigger\n",
                "NAME OUTPUT",
            ),
            (
                "map a\nstep s\noutput host gg_training On;quit\n",
                "NAME OUTPUT",
            ),
            (
                "map a\nstep s\noutput host gg_training OnComplete x\n",
                "NAME OUTPUT",
            ),
            ("map a\n", "no steps"),
            ("", "empty"),
        ] {
            let e = Route::parse(text).unwrap_err();
            assert!(e.contains(want), "{text:?}: {e}");
        }
    }

    #[test]
    fn reads_outputs_set_off_as_a_player() {
        let r = Route::parse(
            "map a1_intro_world_2\nstep s\n\
             output client gg_training OnComplete\n\
             output host weapon_pistol OnPlayerPickup\n\
             output client listener_* OnHandsUp\n",
        )
        .unwrap();
        assert_eq!(
            r.steps[0].actions,
            vec![
                Action::Output(Who::Client, "gg_training".into(), "OnComplete".into()),
                Action::Output(Who::Host, "weapon_pistol".into(), "OnPlayerPickup".into()),
                Action::Output(Who::Client, "listener_*".into(), "OnHandsUp".into()),
            ]
        );
    }

    #[test]
    fn reads_shots_at_enemies_by_name() {
        let r = Route::parse(
            "map a2_pistol\nstep s\n\
             shoot client 5928_npc_zombie_spawning_a\n\
             shoot client zombie_* head\n\
             shoot host room_headcrab chest 60\n\
             shoot client room_headcrab 100\n",
        )
        .unwrap();
        assert_eq!(
            r.steps[0].actions,
            vec![
                Action::Shoot(
                    Who::Client,
                    "5928_npc_zombie_spawning_a".into(),
                    "center".into(),
                    DEFAULT_SHOT_DAMAGE
                ),
                Action::Shoot(
                    Who::Client,
                    "zombie_*".into(),
                    "head".into(),
                    DEFAULT_SHOT_DAMAGE
                ),
                Action::Shoot(Who::Host, "room_headcrab".into(), "chest".into(), 60),
                Action::Shoot(Who::Client, "room_headcrab".into(), "center".into(), 100),
            ]
        );
        for bad in [
            "shoot client",
            "shoot both zombie",
            "shoot client zombie leg",
            "shoot client zombie head 0",
            "shoot client zombie 20 head",
            "shoot client zombie head 20 30",
            "shoot client zom/bie",
        ] {
            let e = Route::parse(&format!("map a\nstep s\n{bad}\n")).unwrap_err();
            assert!(
                e.contains("shoot") || e.contains("host or client"),
                "{bad:?}: {e}"
            );
        }
    }

    #[test]
    fn reads_where_a_scene_leaves_things() {
        let r = Route::parse(
            "map a\nstep s\nnear -865 2452 400 96\nsame @traincar_movelinear\nnear client -228 1146 390 48\n",
        )
        .unwrap();
        assert_eq!(
            r.steps[0].actions,
            vec![
                Action::Near([-865.0, 2452.0, 400.0], 96.0, None),
                Action::Same("@traincar_movelinear".into()),
                Action::Near([-228.0, 1146.0, 390.0], 48.0, Some(Who::Client)),
            ]
        );
        for bad in ["near both 1 2 3 4", "near client 1 2 3", "near 1 2 3 0"] {
            let e = Route::parse(&format!("map a\nstep s\n{bad}\n")).unwrap_err();
            assert!(
                e.contains("near") || e.contains("host or client"),
                "{bad:?}: {e}"
            );
        }
    }

    #[test]
    fn reads_whether_things_are_on() {
        let r =
            Route::parse("map a\nstep s\non 7336_cfence_barrier_brush 0\non path_1 1\n").unwrap();
        assert_eq!(
            r.steps[0].actions,
            vec![
                Action::On("7336_cfence_barrier_brush".into(), false),
                Action::On("path_1".into(), true),
            ]
        );
        assert!(Route::parse("map a\nstep s\non fence yes\n").is_err());
        assert!(Route::parse("map a\nstep s\non fence\n").is_err());
        let dir = default_route_path().parent().unwrap().to_path_buf();
        let text = std::fs::read_to_string(dir.join("fences.route")).unwrap();
        assert_eq!(Route::parse(&text).unwrap().map, "a2_train_yard");
    }

    #[test]
    fn the_story_cue_routes_read() {
        let dir = default_route_path().parent().unwrap().to_path_buf();
        for (file, map) in [
            ("arrival.route", "a1_intro_world_2"),
            ("arrival-direct.route", "a2_quarantine_entrance"),
            ("elevator.route", "a1_intro_world"),
        ] {
            let text = std::fs::read_to_string(dir.join(file)).unwrap();
            let r = Route::parse(&text).unwrap();
            assert_eq!(r.map, map, "{file}");
        }
    }

    #[test]
    fn names_match_exactly_or_by_prefix() {
        assert!(name_matches("toner_path_*", "toner_path_5"));
        assert!(!name_matches("toner_path_*", "toner_port"));
        assert!(name_matches("@intro_door", "@intro_door"));
        assert!(!name_matches("@intro_door", "@intro_door2"));
        assert!(!name_matches("*", ""));
        assert!(name_matches(
            "*interactive_wheel",
            "4464_135_interactive_wheel"
        ));
        assert!(!name_matches("*interactive_wheel", "interactive_wheel_2"));
        assert!(name_matches("8271_*_c", "8271_winch_buttons_c"));
        assert!(name_matches("*winch*", "8271_winch_buttons_o"));
        assert!(!name_matches("a*a", "a"));
    }

    #[test]
    fn the_chapter_route_reads() {
        let text = std::fs::read_to_string(default_route_path()).unwrap();
        let r = Route::parse(&text).unwrap();
        assert_eq!(r.map, "a2_quarantine_entrance");
        assert_eq!(
            r.maps(),
            vec![
                "a2_quarantine_entrance",
                "a2_pistol",
                "a2_hideout",
                "a2_headcrabs_tunnel"
            ]
        );
    }

    #[test]
    fn the_chapter1_route_reads() {
        // HM-86: chapter 1, from a1_intro_world's opening to the level
        // change into chapter 2; a1_intro_world ends with the map's own load.
        let path = default_route_path().with_file_name("chapter1.route");
        let r = Route::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(r.map, "a1_intro_world");
        assert_eq!(
            r.maps(),
            vec![
                "a1_intro_world",
                "a1_intro_world_2",
                "a2_quarantine_entrance"
            ]
        );
    }

    #[test]
    fn the_chapter3_route_reads() {
        // HM-88: chapter 3, to the level change into chapter 4.
        let path = default_route_path().with_file_name("chapter3.route");
        let r = Route::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(r.map, "a2_headcrabs_tunnel");
        assert_eq!(
            r.maps(),
            vec![
                "a2_headcrabs_tunnel",
                "a2_drainage",
                "a2_train_yard",
                "a3_station_street"
            ]
        );
    }

    #[test]
    fn speed_real_sets_the_time_scale() {
        // HM-217: a `speed real` route runs at 1 and refuses --fast above 1.
        let r = Route::parse("map a\nspeed real\nstep s\nwait 1\n").unwrap();
        assert!(r.real_time);
        assert_eq!(r.time_scale(None, 4.0), Ok(1.0));
        assert_eq!(r.time_scale(Some(1.0), 4.0), Ok(1.0));
        let e = r.time_scale(Some(4.0), 4.0).unwrap_err();
        assert!(e.contains("speed real") && e.contains("--fast 4"), "{e}");
        let plain = Route::parse("map a\nstep s\nwait 1\n").unwrap();
        assert!(!plain.real_time);
        assert_eq!(plain.time_scale(None, 4.0), Ok(4.0));
        assert_eq!(plain.time_scale(Some(8.0), 4.0), Ok(8.0));
        assert_eq!(plain.time_scale(Some(1.0), 4.0), Ok(1.0));
        for bad in [
            "map a\nstep s\nspeed real\nwait 1\n",
            "map a\nspeed real\nspeed real\nstep s\n",
            "map a\nspeed fast\nstep s\n",
            "map a\nspeed\nstep s\n",
            "speed real\nmap a\nstep s\n",
        ] {
            assert!(Route::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_real_time_routes_say_so() {
        // HM-217: the routes of scenes carry `speed real`, so the chapter
        // run goes at real time without being told; the others don't.
        let dir = default_route_path().with_file_name("");
        let real = [
            "chapter1.route",
            "elevator.route",
            "intro-load.route",
            "citizens.route",
            "arrival.route",
            "arrival-direct.route",
            "flybys.route",
        ];
        for e in std::fs::read_dir(&dir).unwrap() {
            let path = e.unwrap().path();
            if path.extension().and_then(|x| x.to_str()) != Some("route") {
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let r = Route::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert_eq!(r.real_time, real.contains(&name.as_str()), "{name}");
        }
    }

    #[test]
    fn the_water_route_reads() {
        // HM-76: the kitchen props knocked into a2_hideout's water.
        let path = default_route_path().with_file_name("hideout-water.route");
        let r = Route::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(r.map, "a2_hideout");
        assert_eq!(r.maps(), vec!["a2_hideout"]);
    }

    #[test]
    fn a_route_can_start_at_a_later_step() {
        // P-6-F-21: a part of a route starts in the map its step is in.
        let r = Route::parse(
            "map a\nspeed real\n\
             step one\nwait 1\n\
             step two\nchange b 1 2 3\n\
             step three\nwait 1\n\
             step four\nfire host x Trigger\nload c\n\
             step five\nwait 1\n",
        )
        .unwrap();
        let (p, n) = r.from_step("1").unwrap();
        assert_eq!((p.map.as_str(), p.steps.len(), n), ("a", 5, 1));
        // The step with the change still starts in the map before it.
        let (p, n) = r.from_step("2").unwrap();
        assert_eq!(
            (p.map.as_str(), p.steps[0].name.as_str(), n),
            ("a", "two", 2)
        );
        assert_eq!(p.maps(), vec!["a", "b", "c"]);
        let (p, n) = r.from_step("three").unwrap();
        assert_eq!((p.map.as_str(), p.steps.len(), n), ("b", 3, 3));
        assert!(p.real_time);
        let (p, _) = r.from_step("5").unwrap();
        assert_eq!(p.map, "c");
        assert_eq!(p.maps(), vec!["c"]);
        for bad in ["0", "6", "six", "thr"] {
            assert!(r.from_step(bad).is_err(), "{bad}");
        }
        let twice = Route::parse("map a\nstep s\nwait 1\nstep s\nwait 1\n").unwrap();
        assert!(twice
            .from_step("s")
            .unwrap_err()
            .contains("give the step's number"));
        assert_eq!(twice.from_step("2").unwrap().1, 2);
    }

    #[test]
    fn every_step_of_the_chapter_routes_can_start_a_part() {
        // P-6-F-21: each chapter route's steps start in a map the route
        // goes through, so `chapter --from` can run any of them.
        for name in ["chapter1.route", "chapter2.route", "chapter3.route"] {
            let path = default_route_path().with_file_name(name);
            let r = Route::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
            let maps = r.maps();
            for n in 1..=r.steps.len() {
                let (p, at) = r.from_step(&n.to_string()).unwrap();
                assert_eq!(at, n);
                assert_eq!(p.steps.len(), r.steps.len() - n + 1, "{name} {n}");
                assert!(maps.contains(&p.map), "{name} step {n}: {}", p.map);
                assert_eq!(p.real_time, r.real_time);
            }
        }
    }
}
