//! What a client's game really shows, against the host's state (HM-40).
//!
//! When the host's digest comes, a client's app asks its addon how each
//! shared entity looks now (`hlamp_wobs`: there or gone, a door open, shut
//! or on its way, a puzzle solved or powered, a wheel's turn, a button's
//! presses, where a prop is). [`compare`] holds each look against the
//! entity's state in the host's world; what differs makes the entity's
//! bucket differ in the client's digest ([`hlamp_net::digest`]) and is put
//! back when the host answers.
//!
//! Compared only where a look can be trusted: a door that is moving in the
//! host's state, a prop someone holds or that is still moving, and what an
//! enemy's copy does are left out; a wheel's turn may be 10 thousandths off;
//! a resting prop 0.5 units and 1 degree (a released prop settles by a
//! little, `docs/research/puzzles-and-physics.md`).

use hlamp_check::protocol::{parse_transform, Tagged};
use hlamp_check::world as wl;
use hlamp_net::enemies;
use hlamp_net::world::{flags, EntState, NO_OWNER};
use hlamp_net::Transform;

/// How far a resting prop may be from the host's rest (units, degrees).
pub const PLACE_UNITS: f32 = 0.5;
pub const PLACE_DEGREES: f32 = 1.0;
/// How far a wheel's turn may be from the host's, in thousandths (the
/// addon reports a turn once it moved 10).
pub const TURN_SLACK: u32 = 10;

/// How one shared entity looks in our game: one `WOBS` line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Obs {
    /// It is there (valid) in our game.
    pub there: bool,
    /// A door: `Some(None)` on its way, `Some(Some(open))` settled.
    pub door: Option<Option<bool>>,
    pub solved: Option<bool>,
    pub on: Option<bool>,
    /// A wheel's or handle's turn, in thousandths.
    pub prog: Option<u32>,
    /// A button's presses as our game has them.
    pub count: Option<u32>,
    /// Where a prop is, when our game doesn't simulate it.
    pub at: Option<Transform>,
}

fn flag(t: &Tagged, k: &str) -> Option<bool> {
    match t.get(k) {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    }
}

fn number(t: &Tagged, k: &str) -> Option<u32> {
    t.get(k).and_then(|v| v.parse().ok())
}

impl Obs {
    /// A `WOBS id=<id> ok=<0|1> door=<-|m|0|1> solved=<-|0|1> on=<-|0|1>
    /// prog=<-|n> count=<-|n> at=<transform|none>` line.
    pub fn from_tagged(t: &Tagged) -> Result<(u32, Obs), String> {
        let id = number(t, "id").ok_or("WOBS without an id")?;
        let door = match t.get("door") {
            Some("m") => Some(None),
            Some("1") => Some(Some(true)),
            Some("0") => Some(Some(false)),
            _ => None,
        };
        let at = match t.get("at") {
            Some(a) => parse_transform(a)?,
            None => None,
        };
        Ok((
            id,
            Obs {
                there: flag(t, "ok") == Some(true),
                door,
                solved: flag(t, "solved"),
                on: flag(t, "on"),
                prog: number(t, "prog"),
                count: number(t, "count"),
                at,
            },
        ))
    }
}

/// One field of an entity that our game shows otherwise than the host's
/// state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diff {
    pub field: &'static str,
    pub host: String,
    pub game: String,
}

impl Diff {
    fn new(field: &'static str, host: impl ToString, game: impl ToString) -> Diff {
        Diff {
            field,
            host: host.to_string(),
            game: game.to_string(),
        }
    }
}

fn word(b: bool, yes: &str, no: &str) -> String {
    if b { yes } else { no }.to_string()
}

fn apart(a: &Transform, b: &Transform) -> (f32, f32) {
    let mut d = 0.0f32;
    for k in 0..3 {
        d += (a.pos[k] - b.pos[k]).powi(2);
    }
    let mut turn = 0.0f32;
    for k in 0..3 {
        let mut x = (a.ang[k] - b.ang[k]) % 360.0;
        if x > 180.0 {
            x -= 360.0;
        } else if x < -180.0 {
            x += 360.0;
        }
        turn = turn.max(x.abs());
    }
    (d.sqrt(), turn)
}

/// Whether our game can make this class again when it lost one (HM-40):
/// props, items and enemies (an enemy's copy sleeps here, as at load).
/// Doors, buttons and logic are left as they are and logged.
pub fn revivable(class: &str) -> bool {
    class.starts_with("prop_physics")
        || class.starts_with("prop_dynamic")
        || class.starts_with("func_physbox")
        || class.starts_with("item_")
        || enemies::is_enemy(class)
}

/// What our game shows otherwise than the host's `state` for an entity of
/// `class` (`moving`: the host's world has motion for it). Empty when they
/// agree or nothing can be compared.
pub fn compare(class: &str, state: &EntState, moving: bool, o: &Obs) -> Vec<Diff> {
    let mut out = Vec::new();
    if state.has(flags::REMOVED) {
        if o.there {
            out.push(Diff::new("there", "gone", "there"));
        }
        return out;
    }
    if !o.there {
        // A broken entity may be gone or not (glass stays): only an entity
        // the host still has whole must be here.
        if !state.has(flags::BROKEN) {
            out.push(Diff::new("there", "there", "gone"));
        }
        return out;
    }
    if enemies::is_enemy(class) {
        return out; // the host's enemy is drawn by a puppet (HM-32)
    }
    if wl::is_door(class) && !state.has(flags::MOVING) {
        if let Some(Some(open)) = o.door {
            if open != state.has(flags::OPEN) {
                out.push(Diff::new(
                    "door",
                    word(state.has(flags::OPEN), "open", "shut"),
                    word(open, "open", "shut"),
                ));
            }
        }
    }
    if let Some(s) = o.solved {
        if s != state.has(flags::SOLVED) {
            out.push(Diff::new("solved", state.has(flags::SOLVED) as u8, s as u8));
        }
    }
    if let Some(on) = o.on {
        if on != state.has(flags::ON) {
            out.push(Diff::new("on", state.has(flags::ON) as u8, on as u8));
        }
    }
    if wl::puzzle_kind(class) == Some("handle") {
        if let Some(p) = o.prog {
            if p.abs_diff(state.count) > TURN_SLACK {
                out.push(Diff::new("turned", state.count, p));
            }
        }
    }
    if wl::press_output(class).is_some() {
        if let Some(c) = o.count {
            if c != state.count {
                out.push(Diff::new("presses", state.count, c));
            }
        }
    }
    if class.starts_with("prop_physics")
        && state.owner == NO_OWNER
        && state.hold.is_none()
        && !moving
    {
        if let (Some(rest), Some(at)) = (&state.rest, &o.at) {
            let want = rest.to_transform();
            let (d, turn) = apart(&want, at);
            if d > PLACE_UNITS || turn > PLACE_DEGREES {
                out.push(Diff::new(
                    "place",
                    fmt_t(&want),
                    format!("{} ({d:.1} units, {turn:.1} degrees off)", fmt_t(at)),
                ));
            }
        }
    }
    out
}

fn fmt_t(t: &Transform) -> String {
    format!(
        "{:.1},{:.1},{:.1} {:.0},{:.0},{:.0}",
        t.pos[0], t.pos[1], t.pos[2], t.ang[0], t.ang[1], t.ang[2]
    )
}

/// Whether a look can't be judged yet but soon can: a door on its way in
/// our game while the host's has settled. The app looks again shortly
/// instead of waiting for the next digest.
pub fn unsettled(class: &str, state: &EntState, o: &Obs) -> bool {
    o.there
        && !state.has(flags::REMOVED)
        && wl::is_door(class)
        && !state.has(flags::MOVING)
        && o.door == Some(None)
}

/// The differences as one log phrase: `door host's open, ours shut; ...`.
pub fn describe(diffs: &[Diff]) -> String {
    diffs
        .iter()
        .map(|d| format!("{} host's {}, ours {}", d.field, d.host, d.game))
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use hlamp_check::protocol::parse;
    use hlamp_net::world::QTransform;

    fn obs(line: &str) -> Obs {
        let t = parse(&format!("HLAMP 3 WOBS {line}")).expect("a line");
        Obs::from_tagged(&t).unwrap().1
    }

    #[test]
    fn a_wobs_line_reads() {
        let t = parse("HLAMP 3 WOBS id=12 ok=1 door=m solved=- on=1 prog=- count=3 at=1.00,2.00,3.00,0.00,90.00,0.00")
            .unwrap();
        let (id, o) = Obs::from_tagged(&t).unwrap();
        assert_eq!(id, 12);
        assert!(o.there);
        assert_eq!(o.door, Some(None));
        assert_eq!(
            (o.solved, o.on, o.count, o.prog),
            (None, Some(true), Some(3), None)
        );
        assert_eq!(o.at.unwrap().pos, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn there_or_gone() {
        let alive = EntState::default();
        let gone = EntState {
            flags: flags::REMOVED,
            ..EntState::default()
        };
        assert_eq!(
            compare("prop_physics", &alive, false, &obs("id=1 ok=0"))[0].field,
            "there"
        );
        assert_eq!(
            compare("prop_physics", &gone, false, &obs("id=1 ok=1"))[0].host,
            "gone"
        );
        assert!(compare("prop_physics", &gone, false, &obs("id=1 ok=0")).is_empty());
        // Broken glass may stay.
        let broken = EntState {
            flags: flags::BROKEN,
            ..EntState::default()
        };
        assert!(compare("func_shatterglass", &broken, false, &obs("id=1 ok=0")).is_empty());
        assert!(compare("func_shatterglass", &broken, false, &obs("id=1 ok=1")).is_empty());
    }

    #[test]
    fn a_door_open_here_and_shut_on_the_host_differs_unless_moving() {
        let shut = EntState::default();
        let d = compare("prop_door_rotating", &shut, false, &obs("id=1 ok=1 door=1"));
        assert_eq!(describe(&d), "door host's shut, ours open");
        assert!(compare("prop_door_rotating", &shut, false, &obs("id=1 ok=1 door=m")).is_empty());
        let moving = EntState {
            flags: flags::MOVING | flags::OPEN,
            ..EntState::default()
        };
        assert!(compare(
            "prop_door_rotating",
            &moving,
            false,
            &obs("id=1 ok=1 door=0")
        )
        .is_empty());
    }

    #[test]
    fn a_prop_off_its_rest_differs_within_slack() {
        let s = EntState {
            rest: Some(QTransform {
                pos: [32 * 100, 0, 32 * 10],
                ang: [0, 9000, 0],
            }),
            ..EntState::default()
        };
        let near = obs("id=1 ok=1 at=100.30,0.00,10.00,0.00,90.50,0.00");
        assert!(compare("prop_physics", &s, false, &near).is_empty());
        let far = obs("id=1 ok=1 at=140.00,0.00,10.00,0.00,90.00,0.00");
        assert_eq!(compare("prop_physics", &s, false, &far)[0].field, "place");
        // Moving, held or owned by a player: not compared.
        assert!(compare("prop_physics", &s, true, &far).is_empty());
        let owned = EntState {
            owner: 1,
            ..s.clone()
        };
        assert!(compare("prop_physics", &owned, false, &far).is_empty());
        // Angles wrap.
        let wrapped = obs("id=1 ok=1 at=100.00,0.00,10.00,0.00,-269.80,0.00");
        assert!(compare("prop_physics", &s, false, &wrapped).is_empty());
    }

    #[test]
    fn puzzles_buttons_and_enemies() {
        let solved = EntState {
            flags: flags::SOLVED,
            count: 1000,
            ..EntState::default()
        };
        assert_eq!(
            compare(
                "info_hlvr_holo_hacking_plug",
                &solved,
                false,
                &obs("id=1 ok=1 solved=0")
            )[0]
            .field,
            "solved"
        );
        assert!(compare(
            "prop_animinteractable",
            &solved,
            false,
            &obs("id=1 ok=1 solved=1 prog=995")
        )
        .is_empty());
        assert_eq!(
            compare(
                "prop_animinteractable",
                &solved,
                false,
                &obs("id=1 ok=1 solved=1 prog=400")
            )[0]
            .field,
            "turned"
        );
        let pressed = EntState {
            count: 2,
            ..EntState::default()
        };
        assert_eq!(
            compare("func_button", &pressed, false, &obs("id=1 ok=1 count=1"))[0].field,
            "presses"
        );
        // An enemy's copy: only there or gone.
        assert!(compare(
            "npc_zombie",
            &EntState::default(),
            false,
            &obs("id=1 ok=1 solved=1")
        )
        .is_empty());
    }
}
