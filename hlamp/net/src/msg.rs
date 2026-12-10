//! Session messages and their binary form.
//!
//! Every message is one transport packet: a tag byte, then its fields.
//! Numbers are little-endian; strings are a length byte then UTF-8 (at most
//! 255 bytes). A pose is 61 bytes at most. See `net/README.md` for the table.

use std::fmt;

/// Session protocol version. A host refuses a hello carrying any other one.
/// Bump it whenever the encoding of any message changes.
pub const PROTOCOL: u16 = 2;

/// Slots 0..MAX_PLAYERS. Slot 0 is always the host's own player.
pub const MAX_PLAYERS: usize = 16;

/// Longest player name kept, in bytes (cut at a character boundary).
pub const MAX_NAME: usize = 32;

const T_HELLO: u8 = 1;
const T_WELCOME: u8 = 2;
const T_REFUSED: u8 = 3;
const T_JOINED: u8 = 4;
const T_LEFT: u8 = 5;
const T_POSE: u8 = 6;
const T_MAP: u8 = 7;
const T_BYE: u8 = 8;
const T_PING: u8 = 9;
const T_PONG: u8 = 10;
const T_PINGS: u8 = 11;

/// A position (game units) and angles (degrees: pitch, yaw, roll).
///
/// Angles travel as 16 bits each (about 0.0055 degrees a step) and come back
/// in (-180, 180].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transform {
    pub pos: [f32; 3],
    pub ang: [f32; 3],
}

/// Which hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
}

/// One player's head and hands at one moment. Hands are `None` without VR.
/// `seq` grows with every pose a player sends, so an older pose arriving late
/// is ignored.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub seq: u32,
    pub head: Transform,
    pub left: Option<Transform>,
    pub right: Option<Transform>,
}

impl Pose {
    pub fn hand(&self, hand: Hand) -> Option<Transform> {
        match hand {
            Hand::Left => self.left,
            Hand::Right => self.right,
        }
    }
}

/// A session message.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// Client to host, first message: versions and the player's name.
    Hello {
        protocol: u16,
        addon: String,
        name: String,
    },
    /// Host to a client it accepted: its slot, the host's map and everyone
    /// already in the session (slot, name), the host included.
    Welcome {
        slot: u8,
        map: String,
        players: Vec<(u8, String)>,
    },
    /// Host to a client it won't take, just before closing: a reason a
    /// person can read.
    Refused { reason: String },
    /// Host to everyone else: a player came in.
    Joined { slot: u8, name: String },
    /// Host to everyone else: a player went. Their slot is free only after
    /// this has been sent to every remaining player.
    Left { slot: u8 },
    /// A player's head and hands. Client to host: `slot` is ignored (the host
    /// uses the sender's own slot). Host to clients: whose pose it is.
    Pose { slot: u8, pose: Pose },
    /// Host to everyone: the host's game is on this map now.
    Map { name: String },
    /// Client to host: leaving on purpose.
    Bye,
    /// Host to a client, about once a second: answer with `Pong` and the
    /// same `id`, so the host can time the round trip.
    Ping { id: u32 },
    /// Client to host: the answer to `Ping`.
    Pong { id: u32 },
    /// Host to everyone: each player's round trip to the host in
    /// milliseconds (slot, ms), the host's own slot 0 included as 0.
    Pings { list: Vec<(u8, u16)> },
}

/// Why bytes couldn't be read as a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Empty,
    UnknownTag(u8),
    Truncated,
    BadUtf8,
    TrailingBytes,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Empty => write!(f, "empty message"),
            DecodeError::UnknownTag(t) => write!(f, "unknown message tag {t}"),
            DecodeError::Truncated => write!(f, "message cut short"),
            DecodeError::BadUtf8 => write!(f, "text is not UTF-8"),
            DecodeError::TrailingBytes => write!(f, "extra bytes after the message"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// Cuts a name to [`MAX_NAME`] bytes at a character boundary.
pub fn clip_name(name: &str) -> String {
    clip(name, MAX_NAME)
}

fn clip(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn angle_to_u16(deg: f32) -> u16 {
    let d = if deg.is_finite() {
        deg.rem_euclid(360.0)
    } else {
        0.0
    };
    ((d / 360.0 * 65536.0).round() as u32 % 65536) as u16
}

fn u16_to_angle(v: u16) -> f32 {
    let d = v as f32 * 360.0 / 65536.0;
    if d > 180.0 {
        d - 360.0
    } else {
        d
    }
}

struct W(Vec<u8>);

impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        let s = clip(s, 255);
        self.u8(s.len() as u8);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn transform(&mut self, t: &Transform) {
        for v in t.pos {
            self.f32(v);
        }
        for a in t.ang {
            self.u16(angle_to_u16(a));
        }
    }
}

struct R<'a>(&'a [u8]);

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.0.len() < n {
            return Err(DecodeError::Truncated);
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, DecodeError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f32(&mut self) -> Result<f32, DecodeError> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn str(&mut self) -> Result<String, DecodeError> {
        let n = self.u8()? as usize;
        let b = self.take(n)?;
        String::from_utf8(b.to_vec()).map_err(|_| DecodeError::BadUtf8)
    }
    fn transform(&mut self) -> Result<Transform, DecodeError> {
        let pos = [self.f32()?, self.f32()?, self.f32()?];
        let ang = [
            u16_to_angle(self.u16()?),
            u16_to_angle(self.u16()?),
            u16_to_angle(self.u16()?),
        ];
        Ok(Transform { pos, ang })
    }
}

impl Message {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W(Vec::with_capacity(64));
        match self {
            Message::Hello {
                protocol,
                addon,
                name,
            } => {
                w.u8(T_HELLO);
                // The protocol comes first and stays there in every version,
                // so any host can read it and refuse with a clear reason.
                w.u16(*protocol);
                w.str(addon);
                w.str(name);
            }
            Message::Welcome { slot, map, players } => {
                w.u8(T_WELCOME);
                w.u8(*slot);
                w.str(map);
                w.u8(players.len() as u8);
                for (s, n) in players {
                    w.u8(*s);
                    w.str(n);
                }
            }
            Message::Refused { reason } => {
                w.u8(T_REFUSED);
                w.str(reason);
            }
            Message::Joined { slot, name } => {
                w.u8(T_JOINED);
                w.u8(*slot);
                w.str(name);
            }
            Message::Left { slot } => {
                w.u8(T_LEFT);
                w.u8(*slot);
            }
            Message::Pose { slot, pose } => {
                w.u8(T_POSE);
                w.u8(*slot);
                w.u32(pose.seq);
                let flags = (pose.left.is_some() as u8) | ((pose.right.is_some() as u8) << 1);
                w.u8(flags);
                w.transform(&pose.head);
                if let Some(t) = &pose.left {
                    w.transform(t);
                }
                if let Some(t) = &pose.right {
                    w.transform(t);
                }
            }
            Message::Map { name } => {
                w.u8(T_MAP);
                w.str(name);
            }
            Message::Bye => w.u8(T_BYE),
            Message::Ping { id } => {
                w.u8(T_PING);
                w.u32(*id);
            }
            Message::Pong { id } => {
                w.u8(T_PONG);
                w.u32(*id);
            }
            Message::Pings { list } => {
                w.u8(T_PINGS);
                let list = &list[..list.len().min(255)];
                w.u8(list.len() as u8);
                for (s, ms) in list {
                    w.u8(*s);
                    w.u16(*ms);
                }
            }
        }
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<Message, DecodeError> {
        let mut r = R(bytes);
        let tag = r.u8().map_err(|_| DecodeError::Empty)?;
        let m = match tag {
            T_HELLO => Message::Hello {
                protocol: r.u16()?,
                addon: r.str()?,
                name: r.str()?,
            },
            T_WELCOME => {
                let slot = r.u8()?;
                let map = r.str()?;
                let n = r.u8()? as usize;
                let mut players = Vec::with_capacity(n);
                for _ in 0..n {
                    players.push((r.u8()?, r.str()?));
                }
                Message::Welcome { slot, map, players }
            }
            T_REFUSED => Message::Refused { reason: r.str()? },
            T_JOINED => Message::Joined {
                slot: r.u8()?,
                name: r.str()?,
            },
            T_LEFT => Message::Left { slot: r.u8()? },
            T_POSE => {
                let slot = r.u8()?;
                let seq = r.u32()?;
                let flags = r.u8()?;
                let head = r.transform()?;
                let left = if flags & 1 != 0 {
                    Some(r.transform()?)
                } else {
                    None
                };
                let right = if flags & 2 != 0 {
                    Some(r.transform()?)
                } else {
                    None
                };
                Message::Pose {
                    slot,
                    pose: Pose {
                        seq,
                        head,
                        left,
                        right,
                    },
                }
            }
            T_MAP => Message::Map { name: r.str()? },
            T_BYE => Message::Bye,
            T_PING => Message::Ping { id: r.u32()? },
            T_PONG => Message::Pong { id: r.u32()? },
            T_PINGS => {
                let n = r.u8()? as usize;
                let mut list = Vec::with_capacity(n);
                for _ in 0..n {
                    list.push((r.u8()?, r.u16()?));
                }
                Message::Pings { list }
            }
            t => return Err(DecodeError::UnknownTag(t)),
        };
        if !r.0.is_empty() {
            return Err(DecodeError::TrailingBytes);
        }
        Ok(m)
    }
}

/// The protocol number of a hello, readable even when the rest of it is in
/// a format this version doesn't know.
pub fn hello_protocol(bytes: &[u8]) -> Option<u16> {
    if bytes.len() >= 3 && bytes[0] == T_HELLO {
        Some(u16::from_le_bytes([bytes[1], bytes[2]]))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(x: f32) -> Transform {
        Transform {
            pos: [x, -x, 64.5],
            ang: [10.0, -170.0, 179.0],
        }
    }

    fn close(a: &Transform, b: &Transform) -> bool {
        a.pos == b.pos && a.ang.iter().zip(b.ang).all(|(x, y)| (x - y).abs() < 0.01)
    }

    #[test]
    fn every_message_round_trips() {
        let msgs = vec![
            Message::Hello {
                protocol: PROTOCOL,
                addon: "0.1.0".into(),
                name: "Gordon".into(),
            },
            Message::Welcome {
                slot: 3,
                map: "a1_intro_world".into(),
                players: vec![(0, "host".into()), (1, "Alyx".into())],
            },
            Message::Refused {
                reason: "no".into(),
            },
            Message::Joined {
                slot: 15,
                name: "ünï".into(),
            },
            Message::Left { slot: 2 },
            Message::Map {
                name: "a2_quarantine_entrance".into(),
            },
            Message::Bye,
            Message::Ping { id: 0xdead_beef },
            Message::Pong { id: 7 },
            Message::Pings {
                list: vec![(0, 0), (3, 45), (15, 65535)],
            },
        ];
        for m in msgs {
            assert_eq!(Message::decode(&m.encode()).unwrap(), m);
        }
    }

    #[test]
    fn pose_is_compact_and_close() {
        let pose = Pose {
            seq: 77,
            head: t(1.5),
            left: Some(t(2.0)),
            right: Some(t(-3.25)),
        };
        let bytes = Message::Pose { slot: 4, pose }.encode();
        assert_eq!(bytes.len(), 61);
        match Message::decode(&bytes).unwrap() {
            Message::Pose { slot, pose: p } => {
                assert_eq!(slot, 4);
                assert_eq!(p.seq, 77);
                assert!(close(&p.head, &pose.head));
                assert!(close(&p.left.unwrap(), &pose.left.unwrap()));
                assert!(close(&p.right.unwrap(), &pose.right.unwrap()));
            }
            other => panic!("{other:?}"),
        }
        let no_hands = Pose {
            seq: 1,
            head: t(0.0),
            left: None,
            right: None,
        };
        let bytes = Message::Pose {
            slot: 0,
            pose: no_hands,
        }
        .encode();
        assert_eq!(bytes.len(), 25);
        match Message::decode(&bytes).unwrap() {
            Message::Pose { pose, .. } => assert!(pose.left.is_none() && pose.right.is_none()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn angles_wrap_into_minus_180_to_180() {
        for (inp, out) in [
            (0.0, 0.0),
            (90.0, 90.0),
            (270.0, -90.0),
            (-45.0, -45.0),
            (720.5, 0.5),
        ] {
            let got = u16_to_angle(angle_to_u16(inp));
            assert!((got - out).abs() < 0.01, "{inp} -> {got}, wanted {out}");
        }
        assert_eq!(angle_to_u16(f32::NAN), 0);
    }

    #[test]
    fn bad_bytes_are_refused() {
        assert_eq!(Message::decode(&[]), Err(DecodeError::Empty));
        assert_eq!(Message::decode(&[99]), Err(DecodeError::UnknownTag(99)));
        assert_eq!(Message::decode(&[T_LEFT]), Err(DecodeError::Truncated));
        assert_eq!(
            Message::decode(&[T_LEFT, 1, 2]),
            Err(DecodeError::TrailingBytes)
        );
        assert_eq!(
            Message::decode(&[T_MAP, 2, 0xff, 0xfe]),
            Err(DecodeError::BadUtf8)
        );
        let pose = Message::Pose {
            slot: 1,
            pose: Pose::default(),
        }
        .encode();
        assert_eq!(
            Message::decode(&pose[..pose.len() - 1]),
            Err(DecodeError::Truncated)
        );
    }

    #[test]
    fn hello_protocol_is_readable_from_any_version() {
        // A future hello whose other fields we can't read.
        let future = [T_HELLO, 7, 0, 0xff];
        assert_eq!(hello_protocol(&future), Some(7));
        assert_eq!(hello_protocol(&Message::Bye.encode()), None);
    }

    #[test]
    fn names_are_clipped_at_a_character_boundary() {
        let long = "é".repeat(40); // 80 bytes
        let c = clip_name(&long);
        assert!(c.len() <= MAX_NAME && c.chars().all(|ch| ch == 'é'));
        assert_eq!(clip_name("Alyx"), "Alyx");
    }
}
