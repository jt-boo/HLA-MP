//! The addon's tagged console lines.
//!
//! The in-game half (`addon/hlamp`) prints every line meant for the desktop
//! app as
//!
//! ```text
//! HLAMP <protocol> <TAG> key=value key=value ...
//! ```
//!
//! for example `HLAMP 1 PONG id=42 map=a1_intro_world`. Values never contain
//! spaces or `=` (the addon replaces them with `_`). See `addon/README.md`.

/// The protocol version this side speaks. The addon's `HLAMP_PROTOCOL` must
/// match.
pub const PROTOCOL: u32 = 1;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hello_and_pong() {
        let t = parse("HLAMP 1 HELLO version=0.1.0 map=a1_intro_world").unwrap();
        assert!(t.is("HELLO"));
        assert_eq!(t.get("version"), Some("0.1.0"));
        assert_eq!(t.get("map"), Some("a1_intro_world"));

        let t = parse("HLAMP 1 PONG id=42 map=a1_intro_world").unwrap();
        assert!(t.is("PONG"));
        assert_eq!(t.get("id"), Some("42"));
        assert_eq!(t.get("missing"), None);
    }

    #[test]
    fn keeps_field_order_and_tolerates_trailing_space() {
        let t = parse("HLAMP 1 X b=2 a=1  ").unwrap();
        assert_eq!(
            t.fields,
            vec![("b".into(), "2".into()), ("a".into(), "1".into())]
        );
    }

    #[test]
    fn a_line_with_no_fields_is_fine() {
        let t = parse("HLAMP 1 BYE").unwrap();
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
        let t = parse("HLAMP 2 HELLO version=9").unwrap();
        assert_eq!(t.protocol, 2);
        assert!(!t.is("HELLO"));
    }

    #[test]
    fn empty_value_is_allowed() {
        let t = parse("HLAMP 1 PONG id= map=m").unwrap();
        assert_eq!(t.get("id"), Some(""));
    }
}
