//! `hlamp-steam-try`: tries the Steam transport and lobbies for real, under
//! the signed-in Steam account.
//!
//! - `host`: starts Steam, waits for the relays, makes a friends-only lobby,
//!   prints its join code (and writes it to `--code-file`), then runs an
//!   HLA-MP session host over Steam for `--secs` seconds, printing who
//!   connects.
//! - `join CODE` (or `--code-file F`): starts Steam, joins the lobby by code,
//!   reads the host from it and connects to it over Steam; passes when the
//!   host welcomes it and a pose is sent.
//! - `join --invite`: waits for a Steam invite to reach this process, then
//!   joins that lobby the same way.
//!
//! Steam IDs are never printed, only whether the host is this same account.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use hlamp_net::{Client, ClientEvent, Host, HostEvent, Pose, Transform};
use hlamp_steam::lobby::{self, APP_ID_VAR};
use hlamp_steam::steam::Steam;

const ADDON: &str = "try";

struct Args {
    cmd: String,
    code: Option<String>,
    code_file: Option<PathBuf>,
    invite: bool,
    secs: u64,
    app: Option<String>,
}

fn parse(argv: &[String]) -> Result<Args, String> {
    let mut it = argv.iter();
    let cmd = it.next().cloned().ok_or("say host or join")?;
    if cmd != "host" && cmd != "join" {
        return Err(format!("unknown command {cmd}; say host or join"));
    }
    let mut a = Args {
        cmd,
        code: None,
        code_file: None,
        invite: false,
        secs: 60,
        app: std::env::var(APP_ID_VAR).ok(),
    };
    while let Some(x) = it.next() {
        match x.as_str() {
            "--code-file" => {
                a.code_file = Some(it.next().ok_or("--code-file needs a path")?.into())
            }
            "--invite" => a.invite = true,
            "--secs" => {
                a.secs = it
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or("--secs needs a number")?
            }
            "--app" => a.app = Some(it.next().ok_or("--app needs an App ID")?.clone()),
            s if !s.starts_with("--") && a.code.is_none() => a.code = Some(s.to_string()),
            s => return Err(format!("unknown option {s}")),
        }
    }
    Ok(a)
}

fn say(s: impl AsRef<str>) {
    println!("try: {}", s.as_ref());
}

fn start(a: &Args) -> Result<Steam, String> {
    let app = lobby::app_id(a.app.as_deref())?;
    say(format!("starting the Steam API as App ID {app}"));
    let steam = Steam::init(app)?;
    say("steam: init OK");
    let t = steam.wait_relays(Duration::from_secs(30))?;
    say(format!("relays: available after {} ms", t.as_millis()));
    Ok(steam)
}

fn host(a: &Args) -> Result<bool, String> {
    let steam = start(a)?;
    let lobby = steam.host_lobby(Duration::from_secs(20))?;
    let code = lobby.code();
    say(format!(
        "lobby: friends-only lobby made; join code {code}; members {}; data hlamp={:?}",
        steam.members(lobby),
        steam.lobby_data(lobby, lobby::KEY_VERSION)
    ));
    if let Some(f) = &a.code_file {
        std::fs::write(f, &code).map_err(|e| format!("could not write {}: {e}", f.display()))?;
    }
    let mut host = Host::new(steam.host_transport(lobby), "host", ADDON, "try_map");
    let end = Instant::now() + Duration::from_secs(a.secs);
    let mut joined = 0;
    let mut last_members = steam.members(lobby);
    while Instant::now() < end {
        for e in host.pump(Duration::from_millis(20)) {
            match &e {
                HostEvent::Joined { slot, name } => {
                    joined += 1;
                    say(format!("session: {name} joined in slot {slot}"))
                }
                HostEvent::Left { slot } => say(format!("session: slot {slot} left")),
                HostEvent::Pose { slot, pose } => say(format!(
                    "session: pose from slot {slot}, head x {}",
                    pose.head.pos[0]
                )),
                HostEvent::Refused { reason, .. } => say(format!("session: refused one: {reason}")),
                HostEvent::Request { .. } | HostEvent::Match { .. } => {}
            }
        }
        let m = steam.members(lobby);
        if m != last_members {
            say(format!("lobby: now {m} members"));
            last_members = m;
        }
    }
    if let Some(f) = host.transport().wire().last_failure() {
        say(format!("steam: last session failure: {f}"));
    }
    drop(host);
    steam.pump(Duration::from_millis(500));
    steam.leave(lobby);
    say("lobby: left it");
    if let Some(f) = &a.code_file {
        let _ = std::fs::remove_file(f);
    }
    say(format!("{joined} player(s) joined"));
    Ok(joined > 0)
}

fn join(a: &Args) -> Result<bool, String> {
    let mut steam = start(a)?;
    let joined = if a.invite {
        say(format!(
            "waiting {}s for a Steam invite to reach this process",
            a.secs
        ));
        let end = Instant::now() + Duration::from_secs(a.secs);
        let mut got = None;
        while Instant::now() < end && got.is_none() {
            steam.pump(Duration::from_millis(50));
            got = steam.invites().try_recv().ok();
        }
        let id = got.ok_or("no invite reached this process")?;
        say("invite: received one; joining its lobby");
        steam.join_lobby(id, Duration::from_secs(20))?
    } else {
        let code = match (&a.code, &a.code_file) {
            (Some(c), _) => c.clone(),
            (None, Some(f)) => {
                // The host may still be starting: wait for its file.
                let end = Instant::now() + Duration::from_secs(60);
                loop {
                    if let Ok(c) = std::fs::read_to_string(f) {
                        break c.trim().to_string();
                    }
                    if Instant::now() > end {
                        return Err(format!("no code in {} within 60s", f.display()));
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
            (None, None) => return Err("join needs a code, --code-file or --invite".into()),
        };
        say(format!("joining lobby {code}"));
        steam.join_code(&code, Duration::from_secs(20))?
    };
    let (lobby, info) = joined;
    say(format!(
        "lobby: joined; {} members; host's session version {}; host is this same account: {}",
        steam.members(lobby),
        info.version,
        info.host == steam.my_id()
    ));

    let t = steam.client_transport(info.host, Duration::from_secs(20));
    let mut client = Client::new(t, "joiner", ADDON);
    let start = Instant::now();
    let mut ok = false;
    while start.elapsed() < Duration::from_secs(a.secs.min(30)) {
        for e in client.pump(Duration::from_millis(20)) {
            match &e {
                ClientEvent::Welcomed { slot, map } => {
                    say(format!(
                        "session: welcomed in slot {slot}, map {map}, after {} ms",
                        start.elapsed().as_millis()
                    ));
                    ok = true;
                }
                ClientEvent::Disconnected => say("session: disconnected"),
                other => say(format!("session: {other:?}")),
            }
        }
        if ok {
            let t = Transform {
                pos: [42.0, 0.0, 64.0],
                ang: [0.0; 3],
            };
            client.send_pose(Pose {
                seq: 0,
                head: t,
                left: None,
                right: None,
            });
            say("session: sent a pose");
            steam.pump(Duration::from_secs(2));
            break;
        }
    }
    if !ok {
        let w = client.transport().wire();
        say(format!(
            "steam: session with the host: {}",
            w.session_state(info.host)
        ));
        say(format!(
            "steam: messages that came back from this account's own Steam ID: {}",
            w.from_self()
        ));
        if let Some(f) = w.last_failure() {
            say(format!("steam: last session failure: {f}"));
        }
    }
    client.leave();
    client.pump(Duration::from_millis(500));
    drop(client);
    steam.pump(Duration::from_millis(500));
    steam.leave(lobby);
    say("lobby: left it");
    Ok(ok)
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() || argv.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "hlamp-steam-try host [--secs N] [--code-file F] [--app ID]\n\
             hlamp-steam-try join (CODE | --code-file F | --invite) [--secs N] [--app ID]\n\
             Tries HLA-MP's Steam lobby and transport under the signed-in account.\n\
             host makes a friends-only lobby and prints its join code; join joins it\n\
             and connects to the host over Steam's relays. The App ID is Half-Life:\n\
             Alyx's (546560) unless --app or {APP_ID_VAR} says otherwise."
        );
        return;
    }
    let a = match parse(&argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("hlamp-steam-try: {e}");
            std::process::exit(2);
        }
    };
    let r = if a.cmd == "host" { host(&a) } else { join(&a) };
    match r {
        Ok(true) => println!("PASS"),
        Ok(false) => {
            println!("FAIL: see the lines above");
            std::process::exit(1);
        }
        Err(e) => {
            println!("FAIL: {e}");
            std::process::exit(1);
        }
    }
}
