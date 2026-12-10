//! The addon's tagged console lines.
//!
//! The in-game half (`addon/hlamp`) prints every line meant for the desktop
//! app as
//!
//! ```text
//! HLAMP <protocol> <TAG> key=value key=value ...
//! ```
//!
//! for example `HLAMP 3 PONG id=42 map=a1_intro_world`. Values never contain
//! spaces or `=` (the addon replaces them with `_`). See `addon/README.md`.
//!
//! Poses go both ways: the addon prints the local player's as `POSE` lines
//! ([`LocalPose`]) and draws other players from `hlamp_pose` commands
//! ([`pose_commands`]); `hlamp_dump` prints `AVATAR` lines ([`Avatar`]).

use hlamp_net::{Pose, Transform};

/// The protocol version this side speaks. The addon's `HLAMP_PROTOCOL` must
/// match. 2 added poses and avatars (HM-15); 3 the world lines and
/// commands (HM-29, [`crate::world`]).
pub const PROTOCOL: u32 = 3;

/// Slots the addon draws: 0 to `MAX_SLOT`.
pub const MAX_SLOT: u8 = 15;

/// Most slots in one `hlamp_pose` command. A full pose is 19 arguments, and
/// the game keeps only 62 arguments and 510 characters of one command
/// (`docs/research/hla-modding.md`, "Console throughput").
pub const SLOTS_PER_COMMAND: usize = 3;

/// The first word of every tagged line.
pub const PREFIX: &str = "HLAMP";

/// One parsed tagged line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tagged {
    pub protocol: u32,
    pub tag: String,
    /// The `key=value` fields, in the order printed.
    pub fields: Vec<(String, String)>,
}

impl Tagged {
    /// The value of the first field named `key`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Whether this is a line of our protocol version with this tag.
    pub fn is(&self, tag: &str) -> bool {
        self.protocol == PROTOCOL && self.tag == tag
    }
}

/// Parses a console line. Returns `None` for anything that is not a
/// well-formed tagged line (other console output, a broken field, a missing
/// tag). Lines of another protocol version are returned, so the caller can
/// say "wrong version" instead of ignoring them.
pub fn parse(line: &str) -> Option<Tagged> {
    let mut words = line.split_whitespace();
    if words.next()? != PREFIX {
        return None;
    }
    let protocol = words.next()?.parse().ok()?;
    let tag = words.next()?;
    if !tag.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
        return None;
    }
    let mut fields = Vec::new();
    for word in words {
        let (k, v) = word.split_once('=')?;
        if k.is_empty() || v.contains('=') {
            return None;
        }
        fields.push((k.to_string(), v.to_string()));
    }
    Some(Tagged {
        protocol,
        tag: tag.to_string(),
        fields,
    })
}

/// Reads a transform written `x,y,z,pitch,yaw,roll`. `none` is `Ok(None)`.
pub fn parse_transform(text: &str) -> Result<Option<Transform>, String> {
    if text == "none" {
        return Ok(None);
    }
    let nums: Vec<f32> = text
        .split(',')
        .map(|n| {
            n.parse::<f32>()
                .map_err(|_| format!("{n:?} is not a number"))
        })
        .collect::<Result<_, _>>()?;
    if nums.len() != 6 || nums.iter().any(|n| !n.is_finite()) {
        return Err(format!("{text:?} is not six numbers"));
    }
    Ok(Some(Transform {
        pos: [nums[0], nums[1], nums[2]],
        ang: [nums[3], nums[4], nums[5]],
    }))
}

/// A transform as the addon writes it: six numbers, two decimals, commas.
pub fn format_transform(t: Option<&Transform>) -> String {
    match t {
        None => "none".into(),
        Some(t) => format!(
            "{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}",
            t.pos[0], t.pos[1], t.pos[2], t.ang[0], t.ang[1], t.ang[2]
        ),
    }
}

fn field<'a>(t: &'a Tagged, key: &str) -> Result<&'a str, String> {
    t.get(key)
        .ok_or_else(|| format!("{} line has no {key}", t.tag))
}

fn transform_field(t: &Tagged, key: &str) -> Result<Option<Transform>, String> {
    parse_transform(field(t, key)?).map_err(|e| format!("{} {key}: {e}", t.tag))
}

/// The local player's pose, from a
/// `POSE seq=<n> vr=<0|1> head=<t> left=<t|none> right=<t|none>` line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalPose {
    /// Whether the game runs in VR (without VR: the eyes, and no hands).
    pub vr: bool,
    /// `pose.seq` counts the addon's POSE lines since the script started.
    pub pose: Pose,
}

impl LocalPose {
    pub fn from_tagged(t: &Tagged) -> Result<LocalPose, String> {
        if t.tag != "POSE" {
            return Err(format!("{} is not a POSE line", t.tag));
        }
        let seq = field(t, "seq")?
            .parse()
            .map_err(|_| "POSE seq is not a number".to_string())?;
        let vr = match field(t, "vr")? {
            "1" => true,
            "0" => false,
            v => return Err(format!("POSE vr={v}")),
        };
        let head = transform_field(t, "head")?.ok_or("POSE has no head")?;
        Ok(LocalPose {
            vr,
            pose: Pose {
                seq,
                head,
                left: transform_field(t, "left")?,
                right: transform_field(t, "right")?,
            },
        })
    }
}

/// One avatar as `hlamp_dump` reports it:
/// `AVATAR slot=<n> name=<name> ok=<0|1> head=<t|none> left=<t|none> right=<t|none>`.
/// The transforms are where the props are drawn now (`none`: no pose yet, or
/// that hand hidden).
#[derive(Clone, Debug, PartialEq)]
pub struct Avatar {
    pub slot: u8,
    pub name: String,
    /// All its props exist.
    pub ok: bool,
    pub head: Option<Transform>,
    pub left: Option<Transform>,
    pub right: Option<Transform>,
}

impl Avatar {
    pub fn from_tagged(t: &Tagged) -> Result<Avatar, String> {
        if t.tag != "AVATAR" {
            return Err(format!("{} is not an AVATAR line", t.tag));
        }
        Ok(Avatar {
            slot: field(t, "slot")?
                .parse()
                .map_err(|_| "AVATAR slot is not a number".to_string())?,
            name: field(t, "name")?.to_string(),
            ok: field(t, "ok")? == "1",
            head: transform_field(t, "head")?,
            left: transform_field(t, "left")?,
            right: transform_field(t, "right")?,
        })
    }
}

fn push_transform(out: &mut String, t: &Transform) {
    for v in t.pos.iter().chain(t.ang.iter()) {
        out.push_str(&format!(" {v:.2}"));
    }
}

/// The `hlamp_pose` commands that set these slots' poses: up to
/// [`SLOTS_PER_COMMAND`] slots each, every one
/// `<slot> <head: 6 numbers> <left: 6 numbers or -> <right: 6 numbers or ->`.
/// Join them with `;` to send one update in one console packet. Slots above
/// [`MAX_SLOT`] are left out.
pub fn pose_commands(poses: &[(u8, Pose)]) -> Vec<String> {
    let usable: Vec<&(u8, Pose)> = poses.iter().filter(|(s, _)| *s <= MAX_SLOT).collect();
    usable
        .chunks(SLOTS_PER_COMMAND)
        .map(|chunk| {
            let mut cmd = String::from("hlamp_pose");
            for (slot, pose) in chunk {
                cmd.push_str(&format!(" {slot}"));
                push_transform(&mut cmd, &pose.head);
                for hand in [&pose.left, &pose.right] {
                    match hand {
                        Some(t) => push_transform(&mut cmd, t),
                        None => cmd.push_str(" -"),
                    }
                }
            }
            cmd
        })
        .collect()
}

/// The command that draws another player in a slot. The name is made safe
/// for the console (no spaces, quotes or `;`, at most 32 characters).
pub fn add_command(slot: u8, name: &str) -> String {
    let mut safe: String = name
        .chars()
        .map(|c| {
            if c.is_whitespace() || c == ';' || c == '"' || c == '=' || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .take(32)
        .collect();
    if safe.is_empty() {
        safe = format!("player{slot}");
    }
    format!("hlamp_add {slot} {safe}")
}

/// The command that removes a slot's avatar.
pub fn remove_command(slot: u8) -> String {
    format!("hlamp_remove {slot}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hello_and_pong() {
        let t = parse("HLAMP 3 HELLO version=0.1.0 map=a1_intro_world").unwrap();
        assert!(t.is("HELLO"));
        assert_eq!(t.get("version"), Some("0.1.0"));
        assert_eq!(t.get("map"), Some("a1_intro_world"));

        let t = parse("HLAMP 3 PONG id=42 map=a1_intro_world").unwrap();
        assert!(t.is("PONG"));
        assert_eq!(t.get("id"), Some("42"));
        assert_eq!(t.get("missing"), None);
    }

    #[test]
    fn keeps_field_order_and_tolerates_trailing_space() {
        let t = parse("HLAMP 3 X b=2 a=1  ").unwrap();
        assert_eq!(
            t.fields,
            vec![("b".into(), "2".into()), ("a".into(), "1".into())]
        );
    }

    #[test]
    fn a_line_with_no_fields_is_fine() {
        let t = parse("HLAMP 3 BYE").unwrap();
        assert!(t.is("BYE"));
        assert!(t.fields.is_empty());
    }

    #[test]
    fn other_console_output_is_not_tagged() {
        for line in [
            "",
            "Player <name> has joined the game",
            "HLAMP",
            "HLAMP 1",
            "HLAMP x HELLO",
            "HLAMP 1 hello",
            "HLAMPX 1 HELLO",
            "hlamp 1 HELLO",
            "HLAMP 1 HELLO noequals",
            "HLAMP 1 HELLO =value",
            "HLAMP 1 HELLO a=b=c",
            "KCOM HEAD 1 2 3",
        ] {
            assert_eq!(parse(line), None, "{line:?}");
        }
    }

    #[test]
    fn another_protocol_version_parses_but_does_not_match() {
        let t = parse("HLAMP 1 HELLO version=9").unwrap();
        assert_eq!(t.protocol, 1);
        assert!(!t.is("HELLO"));
    }

    #[test]
    fn empty_value_is_allowed() {
        let t = parse("HLAMP 3 PONG id= map=m").unwrap();
        assert_eq!(t.get("id"), Some(""));
    }

    fn t(pos: [f32; 3], ang: [f32; 3]) -> Transform {
        Transform { pos, ang }
    }

    #[test]
    fn reads_a_pose_line_without_vr() {
        let line = "HLAMP 3 POSE seq=7 vr=0 head=-12.50,300.00,64.06,10.00,-90.00,0.00 left=none right=none";
        let p = LocalPose::from_tagged(&parse(line).unwrap()).unwrap();
        assert!(!p.vr);
        assert_eq!(p.pose.seq, 7);
        assert_eq!(p.pose.head, t([-12.5, 300.0, 64.06], [10.0, -90.0, 0.0]));
        assert_eq!(p.pose.left, None);
        assert_eq!(p.pose.right, None);
    }

    #[test]
    fn reads_a_pose_line_with_hands() {
        let line =
            "HLAMP 3 POSE seq=1 vr=1 head=1,2,3,4,5,6 left=7,8,9,10,11,12 right=0,0,0,0,180,0";
        let p = LocalPose::from_tagged(&parse(line).unwrap()).unwrap();
        assert!(p.vr);
        assert_eq!(p.pose.left, Some(t([7.0, 8.0, 9.0], [10.0, 11.0, 12.0])));
        assert_eq!(p.pose.right, Some(t([0.0; 3], [0.0, 180.0, 0.0])));
    }

    #[test]
    fn refuses_broken_pose_lines() {
        for line in [
            "HLAMP 3 POSE seq=1 vr=0 head=none left=none right=none",
            "HLAMP 3 POSE seq=1 vr=0 head=1,2,3,4,5 left=none right=none",
            "HLAMP 3 POSE seq=1 vr=0 head=1,2,3,4,5,x left=none right=none",
            "HLAMP 3 POSE seq=1 vr=0 head=1,2,3,4,5,nan left=none right=none",
            "HLAMP 3 POSE seq=1 vr=2 head=1,2,3,4,5,6 left=none right=none",
            "HLAMP 3 POSE seq=x vr=0 head=1,2,3,4,5,6 left=none right=none",
            "HLAMP 3 POSE vr=0 head=1,2,3,4,5,6 left=none right=none",
            "HLAMP 3 POSE seq=1 vr=0 head=1,2,3,4,5,6 right=none",
            "HLAMP 3 PONG id=1 map=x",
        ] {
            assert!(
                LocalPose::from_tagged(&parse(line).unwrap()).is_err(),
                "{line}"
            );
        }
    }

    #[test]
    fn reads_avatar_lines() {
        let line = "HLAMP 3 AVATAR slot=3 name=bot_3 ok=1 head=1.00,2.00,3.00,0.00,45.00,0.00 left=none right=4,5,6,0,0,0";
        let a = Avatar::from_tagged(&parse(line).unwrap()).unwrap();
        assert_eq!(a.slot, 3);
        assert_eq!(a.name, "bot_3");
        assert!(a.ok);
        assert_eq!(a.head, Some(t([1.0, 2.0, 3.0], [0.0, 45.0, 0.0])));
        assert_eq!(a.left, None);
        assert_eq!(a.right, Some(t([4.0, 5.0, 6.0], [0.0; 3])));

        let fresh = "HLAMP 3 AVATAR slot=0 name=x ok=0 head=none left=none right=none";
        let a = Avatar::from_tagged(&parse(fresh).unwrap()).unwrap();
        assert!(!a.ok);
        assert_eq!(a.head, None);
        assert!(Avatar::from_tagged(
            &parse("HLAMP 3 AVATAR slot=x name=a ok=1 head=none left=none right=none").unwrap()
        )
        .is_err());
    }

    #[test]
    fn transforms_round_trip_through_text() {
        let x = t([-1234.567, 0.004, 99.995], [-89.5, 179.99, -0.01]);
        let back = parse_transform(&format_transform(Some(&x)))
            .unwrap()
            .unwrap();
        for i in 0..3 {
            assert!((back.pos[i] - x.pos[i]).abs() <= 0.0051);
            assert!((back.ang[i] - x.ang[i]).abs() <= 0.0051);
        }
        assert_eq!(format_transform(None), "none");
        assert_eq!(parse_transform("none").unwrap(), None);
    }

    fn full(seq: u32) -> Pose {
        Pose {
            seq,
            head: t([-1234.56, 2345.67, -345.67], [-89.99, -179.99, 179.99]),
            left: Some(t([-1234.56, 2345.67, -345.67], [-89.99, -179.99, 179.99])),
            right: Some(t([-1234.56, 2345.67, -345.67], [-89.99, -179.99, 179.99])),
        }
    }

    #[test]
    fn pose_commands_fit_the_console_limits() {
        // Ten players with long numbers everywhere.
        let poses: Vec<(u8, Pose)> = (0..10).map(|s| (s, full(1))).collect();
        let cmds = pose_commands(&poses);
        assert_eq!(cmds.len(), 4);
        for c in &cmds {
            assert!(c.len() <= 510, "{} characters: {c}", c.len());
            // The command name plus up to 3 x 19 arguments.
            assert!(c.split_whitespace().count() - 1 <= 62, "{c}");
            assert!(!c.contains(';'));
        }
        let slots: Vec<&str> = cmds
            .iter()
            .flat_map(|c| c.split_whitespace().skip(1).step_by(19))
            .collect();
        assert_eq!(slots, ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]);
    }

    #[test]
    fn pose_commands_write_missing_hands_as_a_dash() {
        let p = Pose {
            seq: 1,
            head: t([1.0, 2.0, 3.0], [0.0, 90.0, 0.0]),
            left: None,
            right: Some(t([4.0, 5.0, 6.0], [1.0, 2.0, 3.0])),
        };
        assert_eq!(
            pose_commands(&[(2, p)]),
            ["hlamp_pose 2 1.00 2.00 3.00 0.00 90.00 0.00 - 4.00 5.00 6.00 1.00 2.00 3.00"]
        );
        assert!(pose_commands(&[]).is_empty());
        assert!(pose_commands(&[(16, p)]).is_empty());
    }

    #[test]
    fn slot_commands_are_safe() {
        assert_eq!(add_command(1, "bot one"), "hlamp_add 1 bot_one");
        assert_eq!(add_command(2, "a;quit"), "hlamp_add 2 a_quit");
        assert_eq!(add_command(3, ""), "hlamp_add 3 player3");
        assert_eq!(
            add_command(4, &"x".repeat(50)).len(),
            "hlamp_add 4 ".len() + 32
        );
        assert_eq!(remove_command(5), "hlamp_remove 5");
    }
}
