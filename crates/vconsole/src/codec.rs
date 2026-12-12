//! Packet framing for the VConsole protocol.
//!
//! Every packet starts with a 12-byte big-endian header:
//!
//! | bytes | field   | notes                                         |
//! |-------|---------|-----------------------------------------------|
//! | 0-3   | kind    | four ASCII letters: `CMND`, `PRNT`, `CVAR`... |
//! | 4-7   | version | the game sends `0x00D30000`                   |
//! | 8-9   | length  | the whole packet, header included             |
//! | 10-11 | handle  | `0` in everything seen so far                 |
//!
//! Checked against real traffic from Half-Life: Alyx (HM-4,
//! `docs/research/testing-without-vr.md`). KCOM (`reference/kcom/KiwisCoOpMod/VConsole.cs`,
//! `StreamWatcher.cs`) read only one byte of the length, so any packet of 256
//! bytes or more broke its framing; this codec uses the full 16-bit length and
//! keeps partial packets until the rest arrives.

use std::fmt;

/// Size of the packet header in bytes.
pub const HEADER_LEN: usize = 12;
/// Largest packet the 16-bit length field can describe.
pub const MAX_PACKET_LEN: usize = u16::MAX as usize;
/// The protocol version the game sends and KCOM used (`VconsoleProtocol` = 211).
pub const PROTOCOL_VERSION: u32 = 0x00D3_0000;
/// Bytes of fields (channel, colour, ...) before the text in a `PRNT` payload.
pub const PRNT_FIELDS_LEN: usize = 28;

/// A four-letter packet type.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Kind(pub [u8; 4]);

impl Kind {
    /// A console command, sent to the game.
    pub const CMND: Kind = Kind(*b"CMND");
    /// Console output, sent by the game.
    pub const PRNT: Kind = Kind(*b"PRNT");
    /// Window focus, sent to the game (one byte, 1 = focused).
    pub const VFCS: Kind = Kind(*b"VFCS");
    /// App info, sent by the game on connect.
    pub const AINF: Kind = Kind(*b"AINF");
    /// Addon list, sent by the game on connect.
    pub const ADON: Kind = Kind(*b"ADON");
    /// Channel list, sent by the game on connect.
    pub const CHAN: Kind = Kind(*b"CHAN");
    /// One console variable, sent by the game on connect (thousands of them).
    pub const CVAR: Kind = Kind(*b"CVAR");
    /// Config values, sent by the game on connect.
    pub const CFGV: Kind = Kind(*b"CFGV");

    /// The type as text (non-ASCII bytes shown as `?`).
    pub fn as_str(&self) -> String {
        self.0
            .iter()
            .map(|&b| if b.is_ascii_graphic() { b as char } else { '?' })
            .collect()
    }
}

impl fmt::Debug for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// One VConsole packet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub kind: Kind,
    pub version: u32,
    pub handle: u16,
    pub payload: Vec<u8>,
}

/// Why a packet could not be encoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EncodeError {
    /// Header plus payload is over 65535 bytes.
    TooLong { len: usize },
    /// A command contained a NUL byte, which would cut it short in the game.
    NulInText,
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncodeError::TooLong { len } => {
                write!(
                    f,
                    "packet of {len} bytes is over the {MAX_PACKET_LEN}-byte limit"
                )
            }
            EncodeError::NulInText => write!(f, "text contains a NUL byte"),
        }
    }
}

impl std::error::Error for EncodeError {}

/// Why the incoming byte stream could not be decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The length field is smaller than the header, so the stream is out of
    /// step and nothing after this point can be trusted.
    BadLength { kind: Kind, len: u16 },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::BadLength { kind, len } => {
                write!(
                    f,
                    "{kind} packet says it is {len} bytes, less than its header"
                )
            }
        }
    }
}

impl std::error::Error for DecodeError {}

impl Packet {
    /// A packet with the default version and handle.
    pub fn new(kind: Kind, payload: Vec<u8>) -> Packet {
        Packet {
            kind,
            version: PROTOCOL_VERSION,
            handle: 0,
            payload,
        }
    }

    /// A `CMND` packet: the command text followed by a NUL byte. Several
    /// commands can be joined with `;`.
    pub fn command(text: &str) -> Result<Packet, EncodeError> {
        if text.as_bytes().contains(&0) {
            return Err(EncodeError::NulInText);
        }
        let mut payload = Vec::with_capacity(text.len() + 1);
        payload.extend_from_slice(text.as_bytes());
        payload.push(0);
        check_len(payload.len())?;
        Ok(Packet::new(Kind::CMND, payload))
    }

    /// A `VFCS` (window focus) packet, as KCOM sent on connect.
    pub fn focus(focused: bool) -> Packet {
        Packet::new(Kind::VFCS, vec![u8::from(focused)])
    }

    /// A `PRNT` packet with zeroed fields: what the fake console sends.
    pub fn print(text: &str) -> Result<Packet, EncodeError> {
        Packet::print_with_fields([0; PRNT_FIELDS_LEN], text)
    }

    /// A `PRNT` packet with the given 28 bytes of fields.
    pub fn print_with_fields(
        fields: [u8; PRNT_FIELDS_LEN],
        text: &str,
    ) -> Result<Packet, EncodeError> {
        if text.as_bytes().contains(&0) {
            return Err(EncodeError::NulInText);
        }
        let mut payload = Vec::with_capacity(PRNT_FIELDS_LEN + text.len() + 1);
        payload.extend_from_slice(&fields);
        payload.extend_from_slice(text.as_bytes());
        payload.push(0);
        check_len(payload.len())?;
        Ok(Packet::new(Kind::PRNT, payload))
    }

    /// The packet as bytes, header included.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let len = check_len(self.payload.len())?;
        let mut out = Vec::with_capacity(len as usize);
        out.extend_from_slice(&self.kind.0);
        out.extend_from_slice(&self.version.to_be_bytes());
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&self.handle.to_be_bytes());
        out.extend_from_slice(&self.payload);
        Ok(out)
    }

    /// Reads this packet as a `PRNT`, or `None` if it is another kind.
    pub fn as_print(&self) -> Option<Print> {
        if self.kind != Kind::PRNT {
            return None;
        }
        let mut fields = [0u8; PRNT_FIELDS_LEN];
        let n = self.payload.len().min(PRNT_FIELDS_LEN);
        fields[..n].copy_from_slice(&self.payload[..n]);
        let rest = self.payload.get(PRNT_FIELDS_LEN..).unwrap_or(&[]);
        let text = match rest.iter().position(|&b| b == 0) {
            Some(end) => &rest[..end],
            None => rest,
        };
        Some(Print {
            fields,
            text: String::from_utf8_lossy(text).into_owned(),
        })
    }

    /// Reads this packet as a `CMND`, or `None` if it is another kind.
    pub fn as_command(&self) -> Option<String> {
        if self.kind != Kind::CMND {
            return None;
        }
        let text = match self.payload.iter().position(|&b| b == 0) {
            Some(end) => &self.payload[..end],
            None => &self.payload[..],
        };
        Some(String::from_utf8_lossy(text).into_owned())
    }
}

fn check_len(payload_len: usize) -> Result<u16, EncodeError> {
    let len = HEADER_LEN + payload_len;
    u16::try_from(len).map_err(|_| EncodeError::TooLong { len })
}

/// The content of a `PRNT` packet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Print {
    /// The 28 bytes before the text (channel, colour and similar; their
    /// meaning is not checked yet).
    pub fields: [u8; PRNT_FIELDS_LEN],
    /// The text, without its NUL. Often ends with a newline; may hold several
    /// lines.
    pub text: String,
}

impl Print {
    /// The text split into lines, without line endings.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.text.lines()
    }
}

/// Turns a stream of bytes into packets, however the bytes are split up.
#[derive(Default, Debug)]
pub struct Decoder {
    buf: Vec<u8>,
    broken: bool,
}

impl Decoder {
    pub fn new() -> Decoder {
        Decoder::default()
    }

    /// Adds bytes read from the socket.
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Bytes waiting for the rest of their packet.
    pub fn pending(&self) -> usize {
        self.buf.len()
    }

    /// The next whole packet, `Ok(None)` if more bytes are needed, or an error
    /// if the stream is out of step (after which every call errors).
    pub fn next_packet(&mut self) -> Result<Option<Packet>, DecodeError> {
        if self.buf.len() < HEADER_LEN {
            return Ok(None);
        }
        let kind = Kind([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]);
        let len = u16::from_be_bytes([self.buf[8], self.buf[9]]);
        if self.broken || (len as usize) < HEADER_LEN {
            self.broken = true;
            return Err(DecodeError::BadLength { kind, len });
        }
        let len = len as usize;
        if self.buf.len() < len {
            return Ok(None);
        }
        let version = u32::from_be_bytes([self.buf[4], self.buf[5], self.buf[6], self.buf[7]]);
        let handle = u16::from_be_bytes([self.buf[10], self.buf[11]]);
        let payload = self.buf[HEADER_LEN..len].to_vec();
        self.buf.drain(..len);
        Ok(Some(Packet {
            kind,
            version,
            handle,
            payload,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_bytes_match_kcom_layout() {
        let bytes = Packet::command("echo hi").unwrap().encode().unwrap();
        let mut want = b"CMND".to_vec();
        want.extend_from_slice(&[0x00, 0xD3, 0x00, 0x00]);
        want.extend_from_slice(&[0x00, 20]); // 12 + 7 + NUL
        want.extend_from_slice(&[0x00, 0x00]);
        want.extend_from_slice(b"echo hi\0");
        assert_eq!(bytes, want);
    }

    #[test]
    fn command_rejects_nul() {
        assert_eq!(Packet::command("a\0b"), Err(EncodeError::NulInText));
    }

    #[test]
    fn long_command_uses_both_length_bytes() {
        // KCOM threw on anything over 242 characters.
        let text = "x".repeat(1000);
        let bytes = Packet::command(&text).unwrap().encode().unwrap();
        assert_eq!(
            u16::from_be_bytes([bytes[8], bytes[9]]) as usize,
            12 + 1000 + 1
        );
        let mut d = Decoder::new();
        d.push(&bytes);
        assert_eq!(
            d.next_packet().unwrap().unwrap().as_command().unwrap(),
            text
        );
    }

    #[test]
    fn too_long_is_refused() {
        let text = "x".repeat(MAX_PACKET_LEN);
        assert!(matches!(
            Packet::command(&text),
            Err(EncodeError::TooLong { .. })
        ));
        let biggest = "x".repeat(MAX_PACKET_LEN - HEADER_LEN - 1);
        assert!(Packet::command(&biggest).is_ok());
    }

    #[test]
    fn print_round_trip() {
        let mut fields = [0u8; PRNT_FIELDS_LEN];
        fields[0..4].copy_from_slice(b"VSCR");
        let p = Packet::print_with_fields(fields, "hello\n").unwrap();
        let mut d = Decoder::new();
        d.push(&p.encode().unwrap());
        let got = d.next_packet().unwrap().unwrap();
        assert_eq!(got.kind, Kind::PRNT);
        let print = got.as_print().unwrap();
        assert_eq!(print.text, "hello\n");
        assert_eq!(&print.fields[0..4], b"VSCR");
        assert_eq!(print.lines().collect::<Vec<_>>(), vec!["hello"]);
    }

    #[test]
    fn print_text_starts_at_byte_40() {
        let bytes = Packet::print("abc").unwrap().encode().unwrap();
        assert_eq!(&bytes[40..], b"abc\0");
    }

    #[test]
    fn short_print_does_not_panic() {
        let p = Packet::new(Kind::PRNT, vec![1, 2, 3]);
        assert_eq!(p.as_print().unwrap().text, "");
        let p = Packet::new(Kind::PRNT, [[0u8; 28].as_slice(), b"no nul"].concat());
        assert_eq!(p.as_print().unwrap().text, "no nul");
    }

    #[test]
    fn unknown_packets_pass_through() {
        let p = Packet {
            kind: Kind(*b"ZZZZ"),
            version: 7,
            handle: 3,
            payload: vec![9; 5],
        };
        let mut d = Decoder::new();
        d.push(&p.encode().unwrap());
        let got = d.next_packet().unwrap().unwrap();
        assert_eq!(got, p);
        assert!(got.as_print().is_none());
        assert!(got.as_command().is_none());
    }

    #[test]
    fn byte_at_a_time_and_many_packets() {
        let mut stream = Vec::new();
        let long = "y".repeat(300); // over 256: the length KCOM broke on
        let texts = ["one", long.as_str(), "three"];
        for t in texts {
            stream.extend(Packet::print(t).unwrap().encode().unwrap());
        }
        stream.extend(Packet::new(Kind::CVAR, vec![0; 6400]).encode().unwrap());
        let mut d = Decoder::new();
        let mut got = Vec::new();
        for b in &stream {
            d.push(std::slice::from_ref(b));
            while let Some(p) = d.next_packet().unwrap() {
                got.push(p);
            }
        }
        assert_eq!(got.len(), 4);
        for (p, t) in got.iter().zip(texts) {
            assert_eq!(p.as_print().unwrap().text, t);
        }
        assert_eq!(got[3].kind, Kind::CVAR);
        assert_eq!(got[3].payload.len(), 6400);
        assert_eq!(d.pending(), 0);
    }

    #[test]
    fn bad_length_is_an_error_and_stays_one() {
        let mut bytes = Packet::print("x").unwrap().encode().unwrap();
        bytes[8] = 0;
        bytes[9] = 4;
        let mut d = Decoder::new();
        d.push(&bytes);
        assert!(d.next_packet().is_err());
        assert!(d.next_packet().is_err());
    }

    #[test]
    fn kind_display() {
        assert_eq!(Kind::PRNT.to_string(), "PRNT");
        assert_eq!(Kind([b'A', 0, b'B', 0xFF]).to_string(), "A?B?");
    }
}
