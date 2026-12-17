//! Bots in a session over the local transport, and the one-game check run
//! against a fake game (`common`: a fake console that plays the addon).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

mod common;

use common::FakeGame;
use hlamp_app::{App, Config, ADDON_VERSION};
use hlamp_bot::pattern::{center_for, distance};
use hlamp_bot::scenario::{self, best_match, Options};
use hlamp_bot::{connect_local, Pattern};
use hlamp_net::local::LocalHost;
use hlamp_net::{Conditions, Host, HostEvent, Pose, Transform};

const WAIT: Duration = Duration::from_secs(10);

fn host_pose(seq: u32) -> Pose {
    Pose {
        seq,
        head: Transform {
            pos: [10.0, 20.0, 64.0],
            ang: [0.0, 90.0, 0.0],
        },
        left: None,
        right: None,
        ..Default::default()
    }
}

#[test]
fn bots_join_play_their_patterns_and_hear_everyone() {
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let addr = transport.local_addr();
    let mut host = Host::new(transport, "host", ADDON_VERSION, "a1_intro_world");
    let mut bots = connect_local(addr, 3, "bot", None).unwrap();
    let mut got: BTreeMap<u8, Pose> = BTreeMap::new();
    let mut seq = 0;
    let end = Instant::now() + WAIT;
    let mut last_host_pose = Instant::now();
    loop {
        assert!(
            Instant::now() < end,
            "timed out; host got poses from {:?}",
            got.keys()
        );
        for ev in host.pump(Duration::from_millis(1)) {
            if let HostEvent::Pose { slot, pose } = ev {
                got.insert(slot, pose);
            }
        }
        if last_host_pose.elapsed() >= Duration::from_millis(33) {
            seq += 1;
            host.set_pose(host_pose(seq));
            last_host_pose = Instant::now();
        }
        let now = Instant::now();
        for b in &mut bots {
            b.step(Duration::ZERO, now);
        }
        let everyone_heard = bots
            .iter()
            .all(|b| b.seen().len() == 3 && b.seen().values().all(|s| s.poses > 5));
        if got.len() == 3 && everyone_heard {
            break;
        }
    }

    for b in &bots {
        let slot = b.slot().unwrap();
        // Slots 1 to 3, patterns by slot, standing in front of the host.
        assert!((1..=3).contains(&slot));
        assert_eq!(b.pattern(), Some(Pattern::for_slot(slot)));
        assert_eq!(b.anchor(), Some([10.0, 20.0, 64.0]));
        assert_eq!(b.center(), Some(center_for([10.0, 20.0, 64.0], slot)));
        // What the host got is the bot's pattern at some recent moment.
        let pose = got[&slot];
        let now = Instant::now();
        let (d, _) = best_match(b, &pose, now - Duration::from_secs(1), now);
        // Within what 5 ms steps of the search can miss.
        assert!(d < 0.5, "slot {slot}'s pose is {d} from its pattern");
        assert!(pose.left.is_some() && pose.right.is_some());
        // The host player's pose reached it.
        assert_eq!(b.host_pose().unwrap().head, host_pose(0).head);
    }
}

#[test]
fn a_frozen_bot_keeps_its_pose_and_moves_on_from_it() {
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let addr = transport.local_addr();
    let mut host = Host::new(transport, "host", ADDON_VERSION, "m");
    let mut bots = connect_local(addr, 1, "bot", Some(Pattern::Circle)).unwrap();
    bots[0].set_anchor([0.0, 0.0, 0.0]);
    let end = Instant::now() + WAIT;
    while !bots[0].is_playing() {
        assert!(Instant::now() < end);
        host.pump(Duration::from_millis(1));
        bots[0].step(Duration::ZERO, Instant::now());
    }
    let t = Instant::now();
    bots[0].freeze(t);
    let held = bots[0].pose_at(t).unwrap();
    let later = t + Duration::from_millis(700);
    assert_eq!(distance(&bots[0].pose_at(later).unwrap(), &held), 0.0);
    bots[0].unfreeze(later);
    // Picks up where it stopped, then moves on.
    assert!(distance(&bots[0].pose_at(later).unwrap(), &held) < 1e-3);
    assert!(
        distance(
            &bots[0].pose_at(later + Duration::from_millis(500)).unwrap(),
            &held
        ) > 5.0
    );
}

#[test]
fn the_check_passes_against_a_fake_game() {
    check_against_a_fake_game(Conditions::none());
}

/// The same check with both ends of every connection on a bad network
/// (`--net bad`): late, lost, reordered and duplicated poses.
#[test]
fn the_check_passes_against_a_fake_game_on_a_bad_network() {
    check_against_a_fake_game(Conditions::bad(39));
}

fn check_against_a_fake_game(net: Conditions) {
    let game = FakeGame::start();
    let transport = LocalHost::bind_with("127.0.0.1:0", net.for_end(0)).unwrap();
    let host = transport.local_addr();
    let mut cfg = Config::new(game.fake.addr(), "host");
    cfg.console.retry_delay = Duration::from_millis(50);
    cfg.probe_timeout = Duration::from_millis(400);
    cfg.map = Some("a1_intro_world".into());
    let mut app = App::host(transport, cfg, Box::new(|_| {}));
    let opts = Options {
        stages: vec![1, 3],
        load: WAIT,
        reply: Duration::from_secs(5),
        join_after: Duration::ZERO,
        net,
        ..Options::default()
    };
    let mut lines = Vec::new();
    let stages = scenario::run(
        &mut app,
        host,
        &opts,
        &mut |l| lines.push(l.to_string()),
        &mut || true,
    )
    .unwrap_or_else(|f| panic!("{f}\n{}", lines.join("\n")));
    assert_eq!(stages.len(), 2);
    assert_eq!(stages[0].players, 2);
    assert_eq!(stages[1].players, 4);
    for s in &stages {
        assert!(s.worst_follow < 0.5, "{}", s.describe());
        assert!(s.worst_still < 0.05, "{}", s.describe());
        assert_eq!(s.dropped, 0);
        // 30 pose writes a second (give or take), one hlamp_pose per 3 slots.
        assert!(
            s.packets_per_sec > 15.0 && s.packets_per_sec < 40.0,
            "{}",
            s.describe()
        );
        assert!(s.commands_per_sec >= s.packets_per_sec, "{}", s.describe());
        assert!(s.fewest_received > 0);
    }
    assert!(
        lines.iter().any(|l| l.contains("avatars are gone")),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn the_check_fails_when_an_avatar_does_not_move() {
    let game = FakeGame::start();
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let host = transport.local_addr();
    let mut cfg = Config::new(game.fake.addr(), "host");
    cfg.console.retry_delay = Duration::from_millis(50);
    cfg.probe_timeout = Duration::from_millis(400);
    cfg.map = Some("a1_intro_world".into());
    // Writes poses so rarely that the avatars trail far behind.
    cfg.pose_interval = Duration::from_secs(5);
    let mut app = App::host(transport, cfg, Box::new(|_| {}));
    let opts = Options {
        stages: vec![1],
        load: WAIT,
        reply: Duration::from_secs(5),
        ..Options::default()
    };
    let f = scenario::run(&mut app, host, &opts, &mut |_| {}, &mut || true).unwrap_err();
    assert_eq!(f.step, "follow", "{f}");
}
