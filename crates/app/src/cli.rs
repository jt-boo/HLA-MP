//! The command line.
//!
//! ```text
//! hlamp                      the launcher window
//! hlamp launch [options]     a launch started at once (window or not)
//! hlamp host [--map MAP] [--listen ADDR] [options]
//! hlamp join ADDR [options]
//!
//! options: --name NAME  --vconport N | --console ADDR  --transport local
//! ```

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use hlamp_check::view::{self, Copy, Mode, View};

use crate::launcher::{Net, Plan, Role as LaunchRole};

/// The default address a local-transport host listens on.
pub const DEFAULT_LISTEN: &str = "127.0.0.1:27100";

pub const USAGE: &str = "\
usage:
  hlamp                      open the launcher window (Host or Join)
  hlamp launch [launch options]
  hlamp host [--map MAP] [--listen ADDR] [options]
  hlamp join ADDR [options]

  launch   do what the window's Host or Join does, at once:
             --host | --join CODE | --join-invite | --join-addr ADDR
             --transport steam|local  how players connect (default steam;
                                local is loopback sockets, for checks)
             --listen ADDR      local host: where to listen (default
                                127.0.0.1:27100)
             --name NAME        your name (default: your Steam name)
             --map MAP          host: the map (default a1_intro_world)
             --resin everyone|first
                                host: everyone gets all the resin anyone
                                finds (default), or whoever stores it
                                keeps it
             --hold-limit SECS  host: how long a level change waits for
                                players still loading before the others
                                go on (default 90)
             --novr             start the game without VR (checks); it runs
                                quietly (no window, sound or focus) unless
                                --show, or as hlamp-check mode says
             --show | --quiet   how a --novr game is shown
             --game-dir DIR     the game's folder (default: found in Steam)
             --addon DIR        the addon to install (default: addon/hlamp
                                next to hlamp)
             --vconport N       the console port to start the game with
                                (default 29000)
             --no-window        no window: status goes to the terminal
             --status-log FILE  also write the status lines to FILE
             --console-log FILE write every game console line to FILE
             --secs N          stop after N seconds
             --remove-addon     take the addon out of the game at the end
             --command-port N   take console commands for the game on
                                127.0.0.1:N and send its console lines back
                                (tests that drive a running game)

  host / join (the app core without a launcher; the game must be running):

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

/// `hlamp launch`, parsed.
#[derive(Clone, Debug)]
pub struct LaunchArgs {
    pub plan: Plan,
    /// Show the window (false: `--no-window`).
    pub window: bool,
    pub status_log: Option<PathBuf>,
}

/// Parses the options after `hlamp launch`.
pub fn parse_launch(argv: &[String]) -> Result<LaunchArgs, String> {
    let mut role = None;
    let mut net = Net::Steam;
    let mut listen: SocketAddr = DEFAULT_LISTEN.parse().unwrap();
    let mut mode: Option<Mode> = None;
    let mut copy = Copy::default();
    let mut window = true;
    let mut status_log = None;
    let mut plan = Plan::new(Net::Steam, LaunchRole::JoinInvite);
    let mut resin_set = false;
    let mut hold_set = false;
    let mut it = argv.iter().cloned();
    let set = |role: &mut Option<LaunchRole>, r: LaunchRole| {
        if role.is_some() {
            return Err("say one of --host, --join, --join-invite, --join-addr".to_string());
        }
        *role = Some(r);
        Ok(())
    };
    while let Some(a) = it.next() {
        if view::parse_option(&a, &mut || it.next(), &mut mode, &mut copy)? {
            continue;
        }
        let mut value = |flag: &str| it.next().ok_or_else(|| format!("{flag} needs a value"));
        match a.as_str() {
            "--host" => set(&mut role, LaunchRole::Host { listen })?,
            "--join" => set(&mut role, LaunchRole::JoinCode(value("--join")?))?,
            "--join-invite" => set(&mut role, LaunchRole::JoinInvite)?,
            "--join-addr" => set(
                &mut role,
                LaunchRole::JoinAddr(addr(&value("--join-addr")?, "--join-addr")?),
            )?,
            "--transport" => {
                net = match value("--transport")?.as_str() {
                    "steam" => Net::Steam,
                    "local" => Net::Local,
                    other => return Err(format!("unknown transport {other}; say steam or local")),
                }
            }
            "--listen" => listen = addr(&value("--listen")?, "--listen")?,
            "--name" => plan.name = value("--name")?,
            "--map" => {
                let m = value("--map")?;
                if m.is_empty() || m.contains(char::is_whitespace) || m.contains(';') {
                    return Err("--map takes one map name".into());
                }
                plan.map = Some(m);
            }
            "--resin" => {
                let v = value("--resin")?;
                plan.resin = hlamp_net::resin::Mode::parse(&v)
                    .ok_or_else(|| format!("--resin takes everyone or first, not {v}"))?;
                resin_set = true;
            }
            "--hold-limit" => {
                let secs: f32 = value("--hold-limit")?
                    .parse()
                    .map_err(|_| "--hold-limit needs seconds".to_string())?;
                plan.hold_limit = Duration::from_secs_f32(secs.max(0.0));
                hold_set = true;
            }
            "--novr" => plan.vr = false,
            "--game-dir" => plan.game_dir = Some(value("--game-dir")?.into()),
            "--addon" => plan.addon_src = Some(value("--addon")?.into()),
            "--vconport" => {
                plan.port = value("--vconport")?
                    .parse()
                    .map_err(|_| "--vconport needs a port number".to_string())?
            }
            "--no-window" => window = false,
            "--status-log" => status_log = Some(PathBuf::from(value("--status-log")?)),
            "--console-log" => plan.console_log = Some(value("--console-log")?.into()),
            "--secs" => {
                let secs: f32 = value("--secs")?
                    .parse()
                    .map_err(|_| "--secs needs seconds".to_string())?;
                plan.stop_after = Some(Duration::from_secs_f32(secs.max(0.0)));
            }
            "--remove-addon" => plan.remove_addon = true,
            "--command-port" => {
                plan.command_port = Some(
                    value("--command-port")?
                        .parse()
                        .map_err(|_| "--command-port needs a port number".to_string())?,
                )
            }
            other => return Err(format!("unknown launch option {other}")),
        }
    }
    let mut role = role.ok_or("say --host, --join CODE, --join-invite or --join-addr ADDR")?;
    if let LaunchRole::Host { listen: l } = &mut role {
        *l = listen; // --listen may come after --host
    }
    match (&net, &role) {
        (Net::Steam, LaunchRole::JoinAddr(_)) => {
            return Err("--join-addr is for --transport local".into())
        }
        (Net::Local, LaunchRole::JoinCode(_) | LaunchRole::JoinInvite) => {
            return Err("join codes and invites need --transport steam".into())
        }
        _ => {}
    }
    if plan.map.is_some() && !matches!(role, LaunchRole::Host { .. }) {
        return Err("--map is for --host; a player who joins loads the host's map".into());
    }
    if hold_set && !matches!(role, LaunchRole::Host { .. }) {
        return Err("--hold-limit is for --host; the host's level changes wait".into());
    }
    if resin_set && !matches!(role, LaunchRole::Host { .. }) {
        return Err("--resin is for --host; the host decides how resin is shared".into());
    }
    if mode.is_some() && plan.vr {
        return Err("--show and --quiet are for --novr; in VR the game shows as usual".into());
    }
    plan.view = View::for_screen(mode.unwrap_or_else(view::load), copy);
    plan.net = net;
    plan.role = role;
    Ok(LaunchArgs {
        plan,
        window,
        status_log,
    })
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
                        return Err(
                            "host and join use the local transport; Steam is `hlamp launch`".into(),
                        )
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

    fn l(line: &str) -> Result<LaunchArgs, String> {
        let argv: Vec<String> = line.split_whitespace().map(String::from).collect();
        parse_launch(&argv)
    }

    #[test]
    fn launch_defaults_to_steam_and_vr() {
        let a = l("--host").unwrap();
        assert_eq!(a.plan.net, Net::Steam);
        assert!(a.plan.vr && a.window && a.status_log.is_none());
        assert_eq!(a.plan.port, crate::launcher::DEFAULT_PORT);
        let a = l("--join abc-defg").unwrap();
        assert_eq!(a.plan.role, LaunchRole::JoinCode("abc-defg".into()));
        assert_eq!(
            l("--join-invite").unwrap().plan.role,
            LaunchRole::JoinInvite
        );
    }

    #[test]
    fn launch_command_port() {
        assert_eq!(l("--host").unwrap().plan.command_port, None);
        let a = l("--join-addr 127.0.0.1:27100 --transport local --command-port 29110").unwrap();
        assert_eq!(a.plan.command_port, Some(29110));
        assert!(l("--host --command-port nope").is_err());
        assert!(l("--host --command-port").is_err());
    }

    #[test]
    fn launch_check_options() {
        let a = l(
            "--host --transport local --listen 127.0.0.1:5001 --novr --quiet --no-window \
                   --status-log s.log --secs 90 --map a1_intro_world --name host --vconport 29010 \
                   --remove-addon --game-dir G --addon A --console-log c.log",
        )
        .unwrap();
        assert_eq!(
            a.plan.role,
            LaunchRole::Host {
                listen: "127.0.0.1:5001".parse().unwrap()
            }
        );
        assert_eq!(a.plan.net, Net::Local);
        assert!(!a.plan.vr && !a.window && a.plan.remove_addon);
        assert_eq!(a.plan.view, View::Quiet);
        assert_eq!(a.status_log, Some(PathBuf::from("s.log")));
        assert_eq!(a.plan.console_log, Some(PathBuf::from("c.log")));
        assert_eq!(a.plan.stop_after, Some(Duration::from_secs(90)));
        assert_eq!(a.plan.map.as_deref(), Some("a1_intro_world"));
        assert_eq!(a.plan.port, 29010);
        assert_eq!(a.plan.game_dir, Some(PathBuf::from("G")));
        assert_eq!(a.plan.addon_src, Some(PathBuf::from("A")));
        let a = l("--join-addr 127.0.0.1:5001 --transport local").unwrap();
        assert_eq!(
            a.plan.role,
            LaunchRole::JoinAddr("127.0.0.1:5001".parse().unwrap())
        );
    }

    #[test]
    fn launch_mistakes_are_refused() {
        assert!(l("").is_err());
        assert!(l("--host --join X").is_err());
        assert!(
            l("--join-addr 127.0.0.1:1").is_err(),
            "addresses need local"
        );
        assert!(l("--join X --transport local").is_err(), "codes need Steam");
        assert!(l("--join X --map m").is_err());
        assert!(l("--host --map two;maps").is_err());
        assert!(l("--host --quiet").is_err(), "quiet is for --novr");
        assert!(l("--host --transport pigeon").is_err());
        assert!(l("--host --secs soon").is_err());
        assert!(l("--host --frobnicate").is_err());
        assert!(l("--host --resin some").is_err());
        assert!(l("--join X --resin first").is_err(), "the host decides");
    }

    #[test]
    fn launch_resin_setting() {
        use hlamp_net::resin::Mode as Resin;
        assert_eq!(l("--host").unwrap().plan.resin, Resin::Everyone);
        assert_eq!(l("--host --resin first").unwrap().plan.resin, Resin::First);
        assert_eq!(
            l("--host --resin everyone").unwrap().plan.resin,
            Resin::Everyone
        );
    }

    #[test]
    fn launch_hold_limit_setting() {
        assert_eq!(
            l("--host").unwrap().plan.hold_limit,
            Duration::from_secs(90)
        );
        assert_eq!(
            l("--host --hold-limit 30").unwrap().plan.hold_limit,
            Duration::from_secs(30)
        );
        assert!(l("--host --hold-limit soon").is_err());
        assert!(l("--join X --hold-limit 30").is_err(), "the host decides");
    }
}
