//! Join codes: a Steam lobby's id written so a player can read it out or
//! paste it.
//!
//! A lobby id is a 64-bit Steam ID. For lobbies made through Steam
//! matchmaking the top 32 bits are always the same ([`LOBBY_HIGH`]: universe
//! Public, account type Chat, instance flags Lobby and MMS lobby), so the code
//! carries only the low 32 bits: 7 characters of Crockford base32, shown as
//! `ABC-DEFG`. A lobby whose top bits differ gets the long form, all 64 bits
//! in 13 characters (`L` + 13, shown in groups). Reading a code ignores case,
//! dashes and spaces, takes `I`/`L` as `1` and `O` as `0` in the short form,
//! and also accepts the lobby id written in decimal.

use std::fmt;

/// The top 32 bits of a Steam matchmaking lobby's id.
pub const LOBBY_HIGH: u32 = 0x0186_0000;

/// Crockford's base32 digits: no I, L, O or U, so codes read out loud
/// survive.
const DIGITS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Why a code could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeError {
    Empty,
    /// A character that is not in a code.
    BadChar(char),
    /// Not 7 characters (short), `L` + 13 (long) or a decimal lobby id.
    BadLength(usize),
    /// It decodes, but not to a Steam lobby id.
    NotALobby,
}

impl fmt::Display for CodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodeError::Empty => write!(f, "the join code is empty"),
            CodeError::BadChar(c) => write!(f, "'{c}' is not part of a join code"),
            CodeError::BadLength(n) => {
                write!(f, "a join code has 7 characters (like ABC-DEFG), not {n}")
            }
            CodeError::NotALobby => write!(f, "that code is not a Steam lobby"),
        }
    }
}

impl std::error::Error for CodeError {}

/// Whether a 64-bit Steam ID is a chat-type account (lobbies are).
fn is_chat(id: u64) -> bool {
    (id >> 52) & 0xF == 8 && id & 0xFFFF_FFFF != 0
}

fn encode_bits(mut v: u64, chars: usize) -> String {
    let mut out = vec![b'0'; chars];
    for slot in out.iter_mut().rev() {
        *slot = DIGITS[(v & 31) as usize];
        v >>= 5;
    }
    String::from_utf8(out).unwrap()
}

fn digit(c: char, long: bool) -> Result<u64, CodeError> {
    let up = c.to_ascii_uppercase();
    let up = match up {
        'O' => '0',
        'I' => '1',
        'L' if !long => '1',
        x => x,
    };
    DIGITS
        .iter()
        .position(|&d| d as char == up)
        .map(|p| p as u64)
        .ok_or(CodeError::BadChar(c))
}

/// The join code for a lobby id.
pub fn encode(lobby: u64) -> String {
    if (lobby >> 32) as u32 == LOBBY_HIGH {
        let s = encode_bits(lobby & 0xFFFF_FFFF, 7);
        format!("{}-{}", &s[..3], &s[3..])
    } else {
        let s = encode_bits(lobby, 13);
        format!("L{}-{}-{}", &s[..4], &s[4..8], &s[8..])
    }
}

/// The lobby id a join code stands for.
pub fn decode(code: &str) -> Result<u64, CodeError> {
    let clean: String = code
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if clean.is_empty() {
        return Err(CodeError::Empty);
    }
    if clean.len() >= 15 && clean.chars().all(|c| c.is_ascii_digit()) {
        let id: u64 = clean.parse().map_err(|_| CodeError::NotALobby)?;
        return if is_chat(id) {
            Ok(id)
        } else {
            Err(CodeError::NotALobby)
        };
    }
    let chars: Vec<char> = clean.chars().collect();
    let (body, long) = match chars.len() {
        7 => (&chars[..], false),
        14 if chars[0].eq_ignore_ascii_case(&'L') => (&chars[1..], true),
        n => return Err(CodeError::BadLength(n)),
    };
    let mut v: u64 = 0;
    for &c in body {
        v = (v << 5) | digit(c, long)?;
    }
    if long {
        // 13 characters hold 65 bits; the top one must be clear.
        let top = digit(body[0], true)?;
        if top >= 16 {
            return Err(CodeError::NotALobby);
        }
    }
    let id = if long {
        v
    } else {
        if v > u32::MAX as u64 {
            return Err(CodeError::NotALobby);
        }
        ((LOBBY_HIGH as u64) << 32) | v
    };
    if is_chat(id) {
        Ok(id)
    } else {
        Err(CodeError::NotALobby)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIGH: u64 = (LOBBY_HIGH as u64) << 32;

    #[test]
    fn short_codes_round_trip() {
        for low in [1u64, 31, 32, 0x1234_5678, 0xFFFF_FFFF, 0x8000_0000] {
            let id = HIGH | low;
            let code = encode(id);
            assert_eq!(code.len(), 8, "{code}");
            assert_eq!(&code[3..4], "-");
            assert_eq!(decode(&code), Ok(id), "{code}");
        }
    }

    #[test]
    fn known_code() {
        assert_eq!(encode(HIGH | 1), "000-0001");
        assert_eq!(encode(HIGH | 0xFFFF_FFFF), "3ZZ-ZZZZ");
        assert_eq!(decode("3ZZ-ZZZZ"), Ok(HIGH | 0xFFFF_FFFF));
    }

    #[test]
    fn forgiving_reading() {
        let id = HIGH | 0x0ABC_DEF1;
        let code = encode(id);
        let lower = code.to_lowercase();
        assert_eq!(decode(&lower), Ok(id));
        assert_eq!(decode(&format!("  {} ", code.replace('-', " "))), Ok(id));
        assert_eq!(decode(&code.replace('-', "")), Ok(id));
        // Look-alikes in the short form.
        assert_eq!(decode("OOO-OOO1"), Ok(HIGH | 1));
        assert_eq!(decode("000-000I"), Ok(HIGH | 1));
        assert_eq!(decode("000-000l"), Ok(HIGH | 1));
    }

    #[test]
    fn decimal_lobby_ids() {
        let id = HIGH | 0x0123_4567;
        assert_eq!(decode(&id.to_string()), Ok(id));
        // A personal Steam ID (account type 1) is not a lobby.
        let person: u64 = (1 << 56) | (1 << 52) | (1 << 32) | 12345;
        assert_eq!(decode(&person.to_string()), Err(CodeError::NotALobby));
    }

    #[test]
    fn long_form_for_other_lobbies() {
        // Chat type, but other instance flags.
        let id: u64 = (1 << 56) | (8 << 52) | (0x40000 << 32) | 77;
        let code = encode(id);
        assert!(code.starts_with('L'), "{code}");
        assert_eq!(decode(&code), Ok(id));
        assert_eq!(decode(&code.to_lowercase()), Ok(id));
    }

    #[test]
    fn bad_codes() {
        assert_eq!(decode(""), Err(CodeError::Empty));
        assert_eq!(decode(" - "), Err(CodeError::Empty));
        assert_eq!(decode("ABC-DEF"), Err(CodeError::BadLength(6)));
        assert_eq!(decode("ABC-DEFGH"), Err(CodeError::BadLength(8)));
        assert_eq!(decode("ABC-DEF!"), Err(CodeError::BadChar('!')));
        assert_eq!(decode("ABC-DEFU"), Err(CodeError::BadChar('U')));
        // Low bits zero: no lobby has that id.
        assert_eq!(decode("000-0000"), Err(CodeError::NotALobby));
        // Too big for 32 bits.
        assert_eq!(decode("ZZZ-ZZZZ"), Err(CodeError::NotALobby));
        assert!(!CodeError::BadLength(3).to_string().is_empty());
    }
}
