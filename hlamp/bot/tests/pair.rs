//! The two-game check (`pair`) against two fake games: one hosting app and
//! one joining app over the local transport, players moved with `setpos`,
//! then bots.

use std::time::Duration;

mod common;

use common::FakeGame;
use hlamp_app::{App, Config};
use hlamp_bot::pair::{self, Options, Report};
use hlamp_check::check::Failure;
use hlamp_net::local::{LocalClient, LocalHost};
use hlamp_net::Conditions;

const WAIT: Duration = Duration::from_secs(10);

fn config(game: &FakeGame, name: &str) -> Config {
    let mut cfg = Config::new(game.fake.addr(), name);
    cfg.console.retry_delay = Duration::from_millis(50);
    cfg.probe_timeout = Duration::from_millis(400);
    cfg
}

fn run_pair(stuck_client: bool, opts: Options) -> (Result<Report, Failure>, Vec<String>) {
    let (r, lines, _) = run_pair_cmds(stuck_client, opts);
    (r, lines)
}

/// Also every command the two games were sent.
fn run_pair_cmds(
    stuck_client: bool,
    opts: Options,
) -> (Result<Report, Failure>, Vec<String>, Vec<String>) {
    let host_game = FakeGame::start();
    let client_game = FakeGame::start_with(stuck_client);
    let net = opts.net;
    let transport = LocalHost::bind_with("127.0.0.1:0", net.for_end(0)).unwrap();
    let host_addr = transport.local_addr();
    let mut cfg = config(&host_game, "host");
    cfg.map = Some("a1_intro_world".into());
    let mut host = App::host(transport, cfg, Box::new(|_| {}));
    let mut client = None;
    let mut started = 0;
    let mut start_client = || {
        started += 1;
        let t = LocalClient::connect_with(host_addr, net.for_end(1)).map_err(|e| e.to_string())?;
        Ok(App::join(
            t,
            config(&client_game, "client"),
            Box::new(|_| {}),
        ))
    };
    let mut lines = Vec::new();
    let r = pair::run(
        &mut host,
        host_addr,
        &mut client,
        &mut start_client,
        &opts,
        &mut |l| lines.push(l.to_string()),
        &mut || true,
    );
    assert_eq!(started, 1, "the second game is started once");
    assert!(client.is_some(), "the client app is handed back");
    let mut cmds = host_game.fake.commands();
    cmds.extend(client_game.fake.commands());
    (r, lines, cmds)
}

fn fast() -> Options {
    Options {
        load: WAIT,
        reply: Duration::from_secs(5),
        join_after: Duration::ZERO,
        ..Options::default()
    }
}

#[test]
fn two_games_see_each_other_move_and_the_bots() {
    let (r, lines) = run_pair(false, fast());
    let report = r.unwrap_or_else(|f| panic!("{f}\n{}", lines.join("\n")));
    let log = lines.join("\n");
    // 3 moves, then one more with the bots.
    assert_eq!(report.moves, 4, "{log}");
    assert_eq!(report.bots, 2);
    // The fake draws exactly what it is sent.
    assert!(report.worst_player < 0.05, "{}", report.describe());
    assert!(report.worst_bot < 0.5, "{}", report.describe());
    assert!(report.shortest_move >= 31.0, "{}", report.describe());
    assert_eq!(report.dropped, 0);
    for want in [
        "both games run the addon",
        "each game draws the other player where it stands",
        "move 3:",
        "both games draw 3 others",
        "the 2 bots left",
        "the client left and the host game draws nobody",
    ] {
        assert!(log.contains(want), "missing {want:?} in\n{log}");
    }
}

/// The same run with both ends of every connection on a bad network
/// (`--net bad`): late, lost, reordered and duplicated poses.
#[test]
fn two_games_see_each_other_on_a_bad_network() {
    let (r, lines) = run_pair(
        false,
        Options {
            net: Conditions::bad(39),
            ..fast()
        },
    );
    let report = r.unwrap_or_else(|f| panic!("{f}\n{}", lines.join("\n")));
    assert_eq!(report.moves, 4);
    assert_eq!(report.bots, 2);
    assert!(report.worst_player < 0.05, "{}", report.describe());
    assert!(report.worst_bot < 0.5, "{}", report.describe());
}

#[test]
fn no_bots_is_allowed() {
    let (r, lines) = run_pair(
        false,
        Options {
            bots: 0,
            moves: 1,
            ..fast()
        },
    );
    let report = r.unwrap_or_else(|f| panic!("{f}\n{}", lines.join("\n")));
    assert_eq!(report.moves, 1);
    assert!(!report.describe().contains("bots"), "{}", report.describe());
}

#[test]
fn the_check_fails_when_setpos_does_not_move_a_player() {
    let (r, _) = run_pair(true, fast());
    let f = r.unwrap_err();
    assert_eq!(f.step, "move", "{f}");
    assert!(f.reason.contains("client game"), "{f}");
}

/// HM-54: every run ends with where its time went, by phase; and a check
/// that measures how well the games follow each other (the moves, the
/// bots) never changes the games' time scale, even with --fast on.
#[test]
fn the_run_says_where_its_time_went_and_moves_stay_at_real_time() {
    let (r, lines, cmds) = run_pair_cmds(
        false,
        Options {
            fast: 4.0,
            ..fast()
        },
    );
    r.unwrap_or_else(|f| panic!("{f}\n{}", lines.join("\n")));
    let table = lines
        .iter()
        .find(|l| l.starts_with("timing (s):"))
        .unwrap_or_else(|| panic!("no timing table in\n{}", lines.join("\n")));
    for phase in [
        "load the map",
        "see each other",
        "move",
        "bots join",
        "all of the check",
    ] {
        assert!(table.contains(phase), "no {phase:?} in\n{table}");
    }
    assert!(
        !cmds.iter().any(|c| c.contains("host_timescale")),
        "a plain pair run changed the time scale: {cmds:?}"
    );
}
