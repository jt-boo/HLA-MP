//! The command line.
//!
//! ```text
//! hlamp host [--map MAP] [--listen ADDR] [options]
//! hlamp join ADDR [options]
//!
//! options: --name NAME  --vconport N | --console ADDR  --transport local
//! ```

use std::net::SocketAddr;

/// The default address a local-transport host listens on.
pub const DEFAULT_LISTEN: &str = "127.0.0.1:27100";

pub const USAGE: &str = "\
usage:
  hlamp host [--map MAP] [--listen ADDR] [options]
  hlamp join ADDR [options]

  host     start a session; with --map, load that map with the addon
  join     join the session at ADDR (the host's --listen address)

options:
  --name NAME        your name in the session (default: player)
  --vconport N       the game's VConsole port (default 29000)
  --console ADDR     the game's VConsole address (default 127.0.0.1:29000)
  --transport KIND   how players connect: local (loopback sockets, for
                     testing on one PC). Steam comes with the launcher.
  --listen ADDR      host only: where to listen (default 127.0.0.1:27100)
  --map MAP          host only: the map to load with the addon";

/// How players connect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportKind {
    Local,
}

/// Host or join.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Host {
        listen: SocketAddr,
        map: Option<String>,
    },
    Join {
        addr: SocketAddr,
    },
}

/// A parsed command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Args {
    pub role: Role,
    pub name: String,
    pub console: SocketAddr,
    pub transport: TransportKind,
}

fn addr(text: &str, what: &str) -> Result<SocketAddr, String> {
    text.parse()
        .map_err(|_| format!("{what} {text} is not an address like 127.0.0.1:27100"))
}

/// Parses the arguments after the program name.
pub fn parse(argv: &[String]) -> Result<Args, String> {
    let mut it = argv.iter();
    let cmd = it.next().ok_or("say host or join")?.clone();
    let mut target = None;
    let mut listen = None;
    let mut map = None;
    let mut name = "player".to_string();
    let mut console = vconsole::default_addr();
    let mut transport = TransportKind::Local;
    while let Some(a) = it.next() {
        let mut value = |flag: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match a.as_str() {
            "--name" => name = value("--name")?,
            "--map" => map = Some(value("--map")?),
            "--listen" => listen = Some(addr(&value("--listen")?, "--listen")?),
            "--console" => console = addr(&value("--console")?, "--console")?,
            "--vconport" => {
                let port: u16 = value("--vconport")?
                    .parse()
                    .map_err(|_| "--vconport needs a port number".to_string())?;
                console = SocketAddr::from(([127, 0, 0, 1], port));
            }
            "--transport" => {
                transport = match value("--transport")?.as_str() {
                    "local" => TransportKind::Local,
                    "steam" => {
                        return Err("the Steam transport isn't in the app yet; use local".into())
                    }
                    other => return Err(format!("unknown transport {other}; say local")),
                }
            }
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s => {
                if target.is_some() {
                    return Err(format!("unexpected {s}"));
                }
                target = Some(s.to_string());
            }
        }
    }
    let role = match cmd.as_str() {
        "host" => {
            if let Some(t) = target {
                return Err(format!("host takes no address ({t}); use --listen"));
            }
            Role::Host {
                listen: listen.unwrap_or_else(|| DEFAULT_LISTEN.parse().unwrap()),
                map,
            }
        }
        "join" => {
            if map.is_some() || listen.is_some() {
                return Err(
                    "--map and --listen are for host; a client loads the host's map".into(),
                );
            }
            let t = target.ok_or("join needs the host's address")?;
            Role::Join {
                addr: addr(&t, "the host's address")?,
            }
        }
        other => return Err(format!("unknown command {other}; say host or join")),
    };
    Ok(Args {
        role,
        name,
        console,
        transport,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(line: &str) -> Result<Args, String> {
        let argv: Vec<String> = line.split_whitespace().map(String::from).collect();
        parse(&argv)
    }

    #[test]
    fn host_defaults() {
        let a = p("host").unwrap();
        assert_eq!(
            a.role,
            Role::Host {
                listen: DEFAULT_LISTEN.parse().unwrap(),
                map: None
            }
        );
        assert_eq!(a.name, "player");
        assert_eq!(a.console, vconsole::default_addr());
        assert_eq!(a.transport, TransportKind::Local);
    }

    #[test]
    fn host_with_everything() {
        let a = p("host --map a1_intro_world --listen 127.0.0.1:5000 --name alice --vconport 29001 --transport local").unwrap();
        assert_eq!(
            a.role,
            Role::Host {
                listen: "127.0.0.1:5000".parse().unwrap(),
                map: Some("a1_intro_world".into())
            }
        );
        assert_eq!(a.name, "alice");
        assert_eq!(a.console, "127.0.0.1:29001".parse().unwrap());
    }

    #[test]
    fn join_needs_an_address() {
        assert!(p("join").is_err());
        let a = p("join 127.0.0.1:5000 --console 127.0.0.1:29002").unwrap();
        assert_eq!(
            a.role,
            Role::Join {
                addr: "127.0.0.1:5000".parse().unwrap()
            }
        );
        assert_eq!(a.console, "127.0.0.1:29002".parse().unwrap());
    }

    #[test]
    fn mistakes_are_refused() {
        assert!(p("").is_err());
        assert!(p("serve").is_err());
        assert!(p("join 127.0.0.1:5000 --map x").is_err());
        assert!(p("host 127.0.0.1:5000").is_err());
        assert!(p("host --vconport nope").is_err());
        assert!(p("host --transport carrier-pigeon").is_err());
        assert!(p("host --transport steam").is_err());
        assert!(p("host --map").is_err());
        assert!(p("host --frobnicate").is_err());
        assert!(p("join not-an-address").is_err());
    }
}
