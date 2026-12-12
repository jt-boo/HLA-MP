//! What the host writes into its Steam lobby, and how a joiner reads it.
//!
//! Lobby data is a set of string keys and values that every member (and,
//! for a friends-only lobby, a friend looking at it) can read. HLA-MP
//! writes:
//!
//! | key | value |
//! |---|---|
//! | `hlamp` | the session protocol version ([`hlamp_net::PROTOCOL`]), so a joiner on another version is told before connecting |
//! | `host` | the host's Steam ID (decimal), the peer the joiner connects to |
//!
//! Also here: which Steam App ID the app runs as ([`app_id`]).

use std::fmt;

/// Lobby data key: the session protocol version.
pub const KEY_VERSION: &str = "hlamp";
/// Lobby data key: the host's Steam ID.
pub const KEY_HOST: &str = "host";

/// Half-Life: Alyx's App ID, the one HLA-MP runs as (HM-7 showed our own
/// process may use it).
pub const HLA_APP_ID: u32 = 546560;
/// Valve's shared test app (Spacewar), for tests only.
pub const TEST_APP_ID: u32 = 480;
/// The environment variable that overrides the App ID.
pub const APP_ID_VAR: &str = "HLAMP_STEAM_APP_ID";

/// The App ID to run as: `setting` (for example from `HLAMP_STEAM_APP_ID` or
/// a command-line option) if given, else Half-Life: Alyx's.
pub fn app_id(setting: Option<&str>) -> Result<u32, String> {
    match setting.map(str::trim) {
        None | Some("") => Ok(HLA_APP_ID),
        Some(s) => match s.parse::<u32>() {
            Ok(0) | Err(_) => Err(format!("\"{s}\" is not a Steam App ID")),
            Ok(n) => Ok(n),
        },
    }
}

/// What a joiner learns from the lobby.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LobbyInfo {
    /// The host's session protocol version.
    pub version: u16,
    /// The host's Steam ID.
    pub host: u64,
}

/// Why a lobby can't be joined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LobbyError {
    /// No `hlamp` key: some other app's lobby (or not ours at all).
    NotHlamp,
    /// The host runs another session version.
    Version { host: u16, ours: u16 },
    /// The `host` key is missing or not a Steam ID.
    NoHost,
}

impl fmt::Display for LobbyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LobbyError::NotHlamp => write!(f, "that lobby is not an HLA-MP game"),
            LobbyError::Version { host, ours } => write!(
                f,
                "the host runs HLA-MP session version {host}, this app runs {ours}; \
                 both players need the same HLA-MP version"
            ),
            LobbyError::NoHost => write!(f, "the lobby does not say who its host is"),
        }
    }
}

impl std::error::Error for LobbyError {}

impl LobbyInfo {
    /// The info for a host with this Steam ID on our version.
    pub fn ours(host: u64) -> LobbyInfo {
        LobbyInfo {
            version: hlamp_net::PROTOCOL,
            host,
        }
    }

    /// The key and value pairs the host writes.
    pub fn to_pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            (KEY_VERSION, self.version.to_string()),
            (KEY_HOST, self.host.to_string()),
        ]
    }

    /// Reads the info through `get` (a lobby data lookup), and checks the
    /// version against ours.
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Result<LobbyInfo, LobbyError> {
        let version = get(KEY_VERSION)
            .filter(|v| !v.is_empty())
            .ok_or(LobbyError::NotHlamp)?;
        let version: u16 = version.trim().parse().map_err(|_| LobbyError::NotHlamp)?;
        if version != hlamp_net::PROTOCOL {
            return Err(LobbyError::Version {
                host: version,
                ours: hlamp_net::PROTOCOL,
            });
        }
        let host: u64 = get(KEY_HOST)
            .and_then(|h| h.trim().parse().ok())
            .filter(|&h| h != 0)
            .ok_or(LobbyError::NoHost)?;
        Ok(LobbyInfo { version, host })
    }
}

/// The lobby in a `+connect_lobby <id>` launch option, which Steam adds when
/// a player starts an app by accepting an invite or "Join game".
pub fn connect_lobby_arg<S: AsRef<str>>(args: &[S]) -> Option<u64> {
    args.windows(2)
        .find(|w| w[0].as_ref() == "+connect_lobby")
        .and_then(|w| w[1].as_ref().trim().parse().ok())
        .filter(|&id| id != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn connect_lobby_launch_option() {
        assert_eq!(
            connect_lobby_arg(&["x", "+connect_lobby", "123"]),
            Some(123)
        );
        assert_eq!(connect_lobby_arg(&["+connect_lobby"]), None);
        assert_eq!(connect_lobby_arg(&["+connect_lobby", "abc"]), None);
        assert_eq!(connect_lobby_arg::<&str>(&[]), None);
    }

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| map.get(k).cloned()
    }

    #[test]
    fn round_trip() {
        let info = LobbyInfo::ours((1 << 56) | (1 << 52) | (1 << 32) | 12345);
        let map: HashMap<&str, String> = info.to_pairs().into_iter().collect();
        let back = LobbyInfo::read(|k| map.get(k).cloned()).unwrap();
        assert_eq!(back, info);
        assert_eq!(back.version, hlamp_net::PROTOCOL);
    }

    #[test]
    fn refusals() {
        let v = hlamp_net::PROTOCOL.to_string();
        let other = (hlamp_net::PROTOCOL + 1).to_string();
        assert_eq!(LobbyInfo::read(lookup(&[])), Err(LobbyError::NotHlamp));
        // Steam returns "" for a key that isn't set.
        assert_eq!(
            LobbyInfo::read(lookup(&[("hlamp", ""), ("host", "5")])),
            Err(LobbyError::NotHlamp)
        );
        assert_eq!(
            LobbyInfo::read(lookup(&[("hlamp", "x"), ("host", "5")])),
            Err(LobbyError::NotHlamp)
        );
        assert_eq!(
            LobbyInfo::read(lookup(&[("hlamp", &other), ("host", "5")])),
            Err(LobbyError::Version {
                host: hlamp_net::PROTOCOL + 1,
                ours: hlamp_net::PROTOCOL
            })
        );
        assert_eq!(
            LobbyInfo::read(lookup(&[("hlamp", &v)])),
            Err(LobbyError::NoHost)
        );
        assert_eq!(
            LobbyInfo::read(lookup(&[("hlamp", &v), ("host", "0")])),
            Err(LobbyError::NoHost)
        );
        assert_eq!(
            LobbyInfo::read(lookup(&[("hlamp", &v), ("host", "me")])),
            Err(LobbyError::NoHost)
        );
        assert!(LobbyError::Version { host: 2, ours: 1 }
            .to_string()
            .contains("version 2"));
    }

    #[test]
    fn app_id_setting() {
        assert_eq!(app_id(None), Ok(HLA_APP_ID));
        assert_eq!(app_id(Some("")), Ok(HLA_APP_ID));
        assert_eq!(app_id(Some(" 480 ")), Ok(TEST_APP_ID));
        assert!(app_id(Some("0")).is_err());
        assert!(app_id(Some("spacewar")).is_err());
    }
}
