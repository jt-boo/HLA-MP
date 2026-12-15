//! `hlamp-bot join` (fake players join a session), `hlamp-bot check` (the
//! one-game check with up to 10 players) and `hlamp-bot pair` (two real
//! copies of the game see each other). See `docs/systems/bots.md`.

use std::cell::RefCell;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use hlamp_app::{cli::DEFAULT_LISTEN, App, Config};
use hlamp_bot::pair::{self, Options as PairOptions};
use hlamp_bot::scenario::{self, Options};
use hlamp_bot::{connect_local, Pattern};
use hlamp_check::view::{self, Copy, Mode, View};
use hlamp_check::{addon, game, protocol};
use hlamp_net::local::{LocalClient, LocalHost};
use hlamp_net::Conditions;

const USAGE: &str = "\
usage: hlamp-bot join [ADDR] [options]
       hlamp-bot check [options]
       hlamp-bot pair [options]
       hlamp-bot chapter [options]
       hlamp-bot runs [options]

hlamp-bot join: fake players join the session at ADDR (default 127.0.0.1:27100,
where `hlamp host` listens) over the local transport. Each one moves its head
and hands in a scripted pattern in front of the host player, 30 times a
second, and every 5 seconds it says what it received from the others.
  --count N        how many bots (1 to 15, default 1)
  --pattern P      circle, wave or walk for all of them (default: by slot)
  --name PREFIX    names are PREFIX_1, PREFIX_2, ... (default bot)
  --at X,Y,Z       play in front of this point instead of the host player
  --seconds S      leave after S seconds (default: run until the host goes)

hlamp-bot check: starts the game in the remembered mode (`hlamp-check mode`;
quiet means no window, no sound, never the keyboard focus), hosts a session
for it with the hlamp app, adds bots in stages (1 bot, then 9: 10 players in
all), checks every avatar follows its bot and every bot receives the host
player's pose, prints the console command rate, then PASS or FAIL. Exit code 0 on PASS, 1 on FAIL, 2 for a setup problem.
  --bots A,B,...   bots in the session at each stage, growing (default 1,9)
  --join-after S   seconds to wait after the addon starts before the first
                   bots join (default 0)
  --map NAME       the map to load (default: a1_intro_world)
  --game-dir DIR   the game folder (default: $HLAMP_GAME_DIR, or Steam's
                   default install folder)
  --addon DIR      the addon to test (default: addon/hlamp in this repo)
  --port N         VConsole port (default: 29000)
  --show           show the game's window (watch mode) for this run
  --quiet          keep the game hidden for this run
  --attach         use a game that is already running with -vconsole
                   (on --port) instead of starting one; it is left running
  --keep-addon     leave the addon in the game's addon folder afterwards
  --net NET        run the session over a simulated network instead of a
                   perfect one (see NET below)

hlamp-bot pair: starts two copies of the game in the remembered mode (in
watch mode side by side, sound from the first only; the second once the
first runs the addon, after closing its instance lock), one hlamp app hosting
for the first and one joining for the second over the local transport; the
second game loads the host's map. Both players are moved with setpos and
each game must draw the other where it stands; then bots join and both games
must draw every other player. Prints PASS or FAIL; exit code 0, 1, or 2 for a setup
problem. Both games are closed and the addon taken out afterwards.
  --moves N        moves of both players before the bots join (default 3)
  --world          also check the shared world (HM-29): both games list and
                   match the map's shared entities, an entity removed in the
                   host's game is removed in the client's, and nothing comes
                   back to the host
  --doors          also check doors, buttons and triggers (HM-30; use a map
                   with all three: --map a2_hideout): presses, a press in
                   both games at once, a door opened and a trigger touched by
                   the client's player, and every door and button the same
                   in both games at the end
  --props          also check physics props (HM-31; use a map with many:
                   --map a2_quarantine_entrance): a prop the client's player
                   picks up and throws, one knocked in the host's game, one
                   both games pick up at once, 20 knocked at once, and a
                   breakable the client's player breaks; each must end at
                   the same rest in both games
  --enemies        also check enemies (HM-32; use --map a2_pistol): every
                   enemy drawn by a puppet in the client's game, a zombie
                   going after the client's player (walked near it, then
                   its own AI swiping the stand-in; HM-322) and followed
                   there with its animation, 20 a swipe to the client, and
                   five quick hits by the client's player killing it once;
                   HM-52: each puppet, copy and ragdoll looking like the
                   host's enemy (body parts, material group, clothing)
  --crabs          the armored, poison and fast headcrabs (HM-94; with
                   --world, on a2_headcrabs_tunnel): each made by the
                   host's game is drawn alike in the client's, its puppet
                   plays only its own model's animations while it goes
                   after the client's avatar, its hit hurts the client's
                   player, and the client's shots kill it in as many as one
                   game's values give; the map's battery is in both games
  --manhacks       manhacks (HM-95; with --world, on a2_drainage): one made
                   by the host's game is drawn in the client's, its puppet
                   follows it in the air (height too) spinning its blades
                   while it goes after the client's avatar, its hit hurts
                   the client's player, and the client's shots kill it in
                   as many as one game's values give; the pieces it breaks
                   into are in both games
  --grunts         Combine grunts (HM-96; with --world, on a2_train_yard):
                   one made by the host's game is drawn in the client's and
                   fights a zombie there (its firing played and heard in the
                   client's game, the zombie dead in both), then fights the
                   client's player with its own AI (HM-322: its stand-in;
                   its puppet following its path, 7 a bullet, a grenade of
                   its own whose blast hurts the client's player), and the
                   client's shots kill it in as many as one game's values
                   give; what it drops is in both games
  --thrown        thrown objects on enemies (HM-56; with --world, on
                   a2_pistol): the client's player throws a prop at a
                   zombie's puppet, slowly then fast; the host's zombie
                   loses what one game deals at the speed it struck, once
                   per throw, and the fast one kills it in both games
  --hits           a client's attacks against the host's (HM-336; with
                   --world, on a2_train_yard): for each kind of chapters
                   1 to 3, two held still in the host's game; one takes
                   the client's shots, drum and grenade, the other the
                   host's same attack (a soldier's bullets for a shot);
                   one line per kind and attack, host and client, equal
                   or not; fails while any differs
  --hits-only C,...  --hits for these classes only (npc_zombie,
                   npc_combine_s, npc_headcrab, npc_headcrab_armored,
                   npc_headcrab_black, npc_headcrab_fast, npc_manhack)
  --glass          the glass-smasher zombie (HM-69; with --world, on
                   a2_hideout): its scripted action begun in the host's
                   game plays on the client's puppet, and the window it
                   smashes breaks in both games
  --panes          windows the client's player breaks (HM-70; with
                   --world, on a2_pistol): a shot and a thrown prop each
                   break a window in both games, by the host's state
  --busy           the act-busy zombie (HM-60; with --world, on a2_hideout):
                   after its window, the glass smasher pounds a fence the
                   players stand behind; the client's puppet plays the
                   same loop, then the same exit once it stops
  --tied           a hinged lid held by its constraint (HM-74; with
                   --world, on a2_pistol): opened in the host's game it
                   opens in the client's; knocked in the client's game by
                   nobody it goes back; swung by the client's player the
                   host's follows; it stays tied in both
  --shove SOLID    props a puppet walks through (HM-62; with --world, on
                   a2_pistol): props set in a zombie's way, the zombie
                   walking through them to the client's player, with the
                   client's puppets' collision SOLID (1, 0 or auto); counts
                   the props the client's game froze, put back, took or
                   left elsewhere than the host's
  --shots DIR      with --enemies in watch mode (HM-52): pictures of up to
                   three of the host's enemies from the same place in both
                   games, saved in DIR as <id>-host.jpg and <id>-client.jpg
                   (keep DIR out of the repo)
  --puzzles WHO    also check the map's puzzles (HM-33; with --world, on
                   a2_quarantine_entrance, a2_pistol or a2_hideout), solved
                   in the client's (client) or the host's (host) game, their
                   steps fired by console: each must be solved in the other
                   game too, a client's solve one request applied once, the
                   wheels watched half way, and what they open (the locker,
                   the powered door, the tunnel, the roller doors, the eye
                   door) open in both games
  --levels         also check level changes, checkpoints and respawn (HM-34;
                   with --world, on a2_quarantine_entrance): the host's
                   player put in the level change takes both games to
                   a2_pistol (each keeping its player's health) where each
                   draws the other; an autosave in the host's game moves
                   the client's player to the host's; the client's player
                   killed by console comes back with full health at that
                   checkpoint, and neither game loads anything. After the
                   level change the host's game must be held still (game
                   time and a test enemy standing) until the client's game
                   has loaded, and both let go within a second (HM-46)
  --slow-client SECS
                   with --levels: the client's game starts following the
                   level change SECS later, so it loads well after the
                   host's (HM-46)
  --late           join late (HM-35; use --map a2_pistol): before the second
                   game starts, the host's game fires a trigger_once, opens a
                   door, solves the crank wheel, knocks a prop to a new rest,
                   breaks a breakable, kills an enemy and makes a zombie;
                   once the second game joins, every shared entity must be
                   the same in both games and every living enemy drawn
  --resin          resin (HM-43; with --world, on a map with resin such as
                   a2_quarantine_entrance): the client's player stores a
                   resin item, then the host's (hlamp_wresin stands in for
                   the backpack): each find raises both players' resin by
                   the same amount, once, and the item is gone in both
                   games; with --late the host's player stores three before
                   the second game starts, and its player must get all three
  --weapons client|host
                   a weapon found in the world (HM-91; with --world, on
                   a1_intro_world_2 or a2_headcrabs_tunnel): that game's
                   player picks it up (hlamp_wtake stands in for the hands);
                   it must be gone in both games, both players given it, and
                   the host's game must run its pickup outputs once
  --after-load    start the second game only once the host's game runs the
                   addon in its map (the order before HM-213). By default it
                   starts right after the host's (HM-57), so it boots while
                   the host loads (about 9 s sooner) and waits at its main
                   menu until its app joins and loads the host's map, as a
                   friend's game often does. --late always starts it after
                   the host has played alone. (--early is still taken and
                   does nothing.)
  --desync         desync repair (HM-40; with --world, on a map with doors
                   and props such as a2_quarantine_entrance): in the
                   client's game a door is opened, a prop moved and one
                   removed behind the sync's back and a headcrab made by
                   console; within 5 s the repair puts each back (the lost
                   prop made again) and removes the headcrab
  --bots N         bots that join afterwards (0 to 13, default 2)
  --map NAME       the map to load (default: a1_intro_world)
  --setpos CMD     the command that moves a player, before X Y Z
                   (default: \"sv_cheats 1;setpos\"; setpos is a cheat)
  --game-dir DIR   the game folder (as for check)
  --addon DIR      the addon to test (default: addon/hlamp in this repo)
  --port N         the host game's VConsole port; the client's is N+1
                   (default: 29000)
  --show           show both games' windows side by side for this run
  --quiet          keep both games hidden for this run
  --keep-addon     leave the addon in the game's addon folder afterwards
  --net NET        run the session over a simulated network (see NET below)
  --fast N         run the games N times faster (host_timescale, 1 to 16;
                   default 4) where only game time passes: a prop flying to
                   its rest, the late join's host playing alone, the desync
                   check's set-up, the chapter's walking, waits and settling.
                   Anything that measures how well the games follow each
                   other stays at real time.
                   Each run ends with a table of where its time went.
  --real-time      everything at real time (as before HM-54)
                   A chapter route with a `speed real` line (HM-217: routes of
                   scenes, whose delays are game time) runs at real time
                   without --real-time, and refuses --fast above 1.
  --app-log FILE   where the two apps' own log goes (HM-218; default
                   target/hlamp-bot/pair-apps.log, or chapter-apps.log for
                   chapter). The console keeps the steps and the verdict,
                   and names the file at the start and the end.
  --verbose        print the apps' log on the console too

hlamp-bot chapter: the chapter run (HM-36). Starts two games as pair does,
in the route's first map, with --world and 2 bots (four players), then drives
everyone through the route: players moved with setpos, doors, puzzles and the
rest by console, every level change to the end. After each step it compares
the two games' map, avatars and every shared entity (doors, buttons, props,
puzzles, enemies) and prints what differs; entities the client's own game
removed are listed apart, grouped by name. Every difference is labelled
\"known (HM-n)\" when crates/bot/routes/known.txt lists it for the route (one
line each: ROUTE | STEP | TEXT | TICKET | WHAT; the format is in
crates/bot/src/known.rs), or \"new\". PASS if no step differed (exit code 0);
\"PASS except known differences HM-a, HM-b\" if every difference was known
(exit code 3); FAIL if any was new (exit code 1). Listed entries the run never
matched are named at the end, so the list can't go stale.
Takes pair's --bots, --setpos, --game-dir, --addon, --port, --show, --quiet,
--keep-addon, --net, --fast, --real-time, --after-load, --app-log and
--verbose, and:
  --route FILE     the route to drive (default: crates/bot/routes/chapter2.route;
                   the format is in crates/bot/src/route.rs)
  --from STEP      run the route from this step on (P-6-F-21): its number
                   as the run prints it (step 12/42) or its whole name. The
                   games start in the map that step is in; the steps before
                   it are not run, so what they did is not done. For a fix's
                   first runs around the step it fixes; `runs` refuses it
  --no-tracks      no whole-world track compare (HM-263; on by default: both
                   games record every visible entity's track during each
                   step and the bot compares them, with the rules in
                   expected.txt next to the route). To time a run without
                   it, or for runs that don't need it

hlamp-bot runs: a chapter's three runs (HM-85): the chapter run plain, then
with --net bad under seed A, then seed B, one after the other, each with its
own games. Each run writes a results file (JSON: route, maps, network setting
and seed, the time scale, PASS/FAIL, the steps that differed and what differed in them, the
repairs, missed story cues, run time; no personal data), and the end prints
one line per run and a row for the table in docs/projects/P-2.md, each
naming the time scale (real time, or 4x speed). Exit code 0
if all three passed, 1 if not, 3 if all passed but some only with known
differences, 2 for a setup or usage problem (the game already running, the
addon not copied, a mistyped option): runs stops after the first run that
ends with one, as the others would only repeat it.
  --route FILE     as chapter's (default: the chapter 2 route)
  --seeds A,B      the two seeds (default: the route's line in seeds.txt next
                   to the routes)
  --out DIR        where the results files go (default: target/chapter-runs);
                   each run's apps' log goes beside its results file, with
                   the same name ending .log (HM-218)
  --chapter N      the chapter number for the table row (default ?)
Every other option goes to each chapter run as is (not --net), checked once
before the first run starts.

NET: off (the default), good (30 ms +/- 5, 0.5% loss), bad (80 ms +/- 30 one
way, 5% of unreliable packets lost, 5% reordered, 2% duplicated; reliable ones
only late), or settings such as latency=80,jitter=30,loss=5,reorder=5,dup=2
(ms and percent), after a preset or alone. Each end of each connection gets
its own share of the conditions. Add seed=N to replay a run: the run prints
the full setting, seed included.
";

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if wants_help(&argv) {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match argv.first().map(String::as_str) {
        Some("join") => join(&argv[1..]),
        Some("check") => check(&argv[1..]),
        Some("pair") => pair(&argv[1..], false, None),
        Some("chapter") => pair(&argv[1..], true, None),
        Some("runs") => runs(&argv[1..]),
        Some(other) => usage_error(&format!("unknown command {other}")),
        None => usage_error("no command given"),
    }
}

/// `-h` or `--help` anywhere (`hlamp-bot --help`, `hlamp-bot pair --help`)
/// prints the full help; nothing else does (P-6-F-9).
fn wants_help(argv: &[String]) -> bool {
    argv.iter().any(|a| a == "-h" || a == "--help")
}

/// What a usage problem prints: the error, the short synopsis and where the
/// full help is, not the whole 200-line help, which buried the one useful
/// line (P-6-F-9).
fn usage_error_text(e: &str) -> String {
    let synopsis = USAGE.split("\n\n").next().unwrap_or("");
    format!("hlamp-bot: {e}\n{synopsis}\nRun `hlamp-bot --help` for every option.")
}

fn usage_error(e: &str) -> ExitCode {
    eprintln!("{}", usage_error_text(e));
    ExitCode::from(2)
}

fn parse_point(text: &str) -> Option<[f32; 3]> {
    let v: Vec<f32> = text
        .split(',')
        .map(|x| x.trim().parse().ok())
        .collect::<Option<_>>()?;
    (v.len() == 3).then(|| [v[0], v[1], v[2]])
}

fn join(argv: &[String]) -> ExitCode {
    let mut addr: SocketAddr = DEFAULT_LISTEN.parse().expect("valid default");
    let mut count = 1usize;
    let mut pattern = None;
    let mut prefix = "bot".to_string();
    let mut at = None;
    let mut seconds = None;
    let mut it = argv.iter();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        let r: Result<(), String> = (|| {
            match arg.as_str() {
                "--count" => {
                    count = value("--count")?
                        .parse()
                        .ok()
                        .filter(|n| (1..=protocol::MAX_SLOT as usize).contains(n))
                        .ok_or("--count takes 1 to 15")?
                }
                "--pattern" => {
                    let v = value("--pattern")?;
                    pattern = Some(Pattern::parse(&v).ok_or(format!("no pattern called {v}"))?)
                }
                "--name" => prefix = value("--name")?,
                "--at" => at = Some(parse_point(&value("--at")?).ok_or("--at takes X,Y,Z")?),
                "--seconds" => {
                    seconds = Some(
                        value("--seconds")?
                            .parse::<u64>()
                            .map_err(|_| "--seconds needs a number")?,
                    )
                }
                a if !a.starts_with('-') => {
                    addr = a.parse().map_err(|_| format!("{a} is not an address"))?
                }
                a => return Err(format!("unknown option {a}")),
            }
            Ok(())
        })();
        if let Err(e) = r {
            return usage_error(&e);
        }
    }

    let mut bots = match connect_local(addr, count, &prefix, pattern) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("hlamp-bot: can't reach the host at {addr}: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(p) = at {
        for b in &mut bots {
            b.set_anchor(p);
        }
    }
    println!("{count} bot(s) connecting to {addr} (local transport)");
    let start = Instant::now();
    let end = seconds.map(|s| start + Duration::from_secs(s));
    let mut next_report = start + Duration::from_secs(5);
    loop {
        let now = Instant::now();
        for b in &mut bots {
            for line in b.step(Duration::ZERO, now) {
                println!("[{:8.2}] {line}", start.elapsed().as_secs_f32());
            }
        }
        if bots.iter().all(|b| b.ended().is_some()) {
            println!("hlamp-bot: every bot has stopped");
            return ExitCode::FAILURE;
        }
        if now >= next_report {
            next_report += Duration::from_secs(5);
            for b in &bots {
                println!("[{:8.2}] {}", start.elapsed().as_secs_f32(), report(b));
            }
        }
        if end.is_some_and(|e| now >= e) {
            for b in &mut bots {
                b.leave();
            }
            println!("hlamp-bot: left after {}s", seconds.unwrap_or(0));
            return ExitCode::SUCCESS;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn report<T: hlamp_net::Transport>(b: &hlamp_bot::Bot<T>) -> String {
    let mut s = format!(
        "{} (slot {}, {}): sent {} poses; received",
        b.name(),
        b.slot().map_or("-".to_string(), |s| s.to_string()),
        b.pattern().map_or("-", |p| p.name()),
        b.sent()
    );
    if b.seen().is_empty() {
        s.push_str(" nothing yet");
    }
    for (slot, seen) in b.seen() {
        s.push_str(&format!(" {} from {} (slot {slot})", seen.poses, seen.name));
        if let Some(p) = seen.last {
            s.push_str(&format!(
                " head at {}",
                protocol::format_transform(Some(&p.head))
            ));
        }
        s.push(';');
    }
    s
}

fn say(text: &str) {
    println!("hlamp-bot: {text}");
}

fn check(argv: &[String]) -> ExitCode {
    let mut game_dir = std::env::var_os("HLAMP_GAME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(game::DEFAULT_GAME_DIR));
    let mut addon_dir = hlamp_check::repo_addon_dir();
    let mut opts = Options::default();
    let mut port: u16 = 29000;
    let mut mode: Option<Mode> = None;
    let mut copy = Copy::default();
    let mut attach = false;
    let mut keep_addon = false;
    let mut it = argv.iter().cloned();
    while let Some(arg) = it.next() {
        let r: Result<(), String> = (|| {
            if view::parse_option(&arg, &mut || it.next(), &mut mode, &mut copy)? {
                return Ok(());
            }
            let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
            match arg.as_str() {
                "--bots" => {
                    let v = value("--bots")?;
                    let stages: Option<Vec<usize>> =
                        v.split(',').map(|x| x.trim().parse().ok()).collect();
                    let stages = stages
                        .filter(|s| !s.is_empty() && s[0] > 0 && s.windows(2).all(|w| w[0] < w[1]))
                        .ok_or("--bots takes growing counts such as 1,9")?;
                    if *stages.last().expect("not empty") > protocol::MAX_SLOT as usize {
                        return Err("at most 15 bots in all".into());
                    }
                    opts.stages = stages;
                }
                "--map" => opts.map = value("--map")?,
                "--join-after" => {
                    opts.join_after = Duration::from_secs_f32(
                        value("--join-after")?
                            .parse()
                            .map_err(|_| "--join-after needs seconds")?,
                    )
                }
                "--game-dir" => game_dir = value("--game-dir")?.into(),
                "--addon" => addon_dir = value("--addon")?.into(),
                "--port" => {
                    port = value("--port")?
                        .parse()
                        .map_err(|_| "--port needs a number")?
                }
                "--attach" => attach = true,
                "--keep-addon" => keep_addon = true,
                "--net" => opts.net = Conditions::parse(&value("--net")?)?,
                a => return Err(format!("unknown option {a}")),
            }
            Ok(())
        })();
        if let Err(e) = r {
            return usage_error(&e);
        }
    }
    if opts.map.is_empty() || opts.map.contains(char::is_whitespace) || opts.map.contains(';') {
        return usage_error("--map takes one map name");
    }
    let started = Instant::now();

    if !attach && game::already_running() {
        println!("FAIL: setup: the game is already running. Close it first, or use --attach if it was started with -vconsole.");
        return ExitCode::from(2);
    }
    let installed = match addon::install(&addon_dir, &addon::addons_dir(&game_dir)) {
        Ok(i) => i,
        Err(e) => {
            println!("FAIL: setup: could not copy the addon into the game: {e}");
            return ExitCode::from(2);
        }
    };
    say(&format!("addon copied to {}", installed.path.display()));

    let mut game = None;
    if !attach {
        // The remembered mode (`hlamp-check mode`) unless --show or --quiet.
        let launch = game::Launch {
            port,
            view: View::for_screen(mode.unwrap_or_else(view::load), copy),
        };
        match game::Game::start(&game_dir, &launch) {
            Ok(g) => {
                say(&format!(
                    "started the game ({}), process {}",
                    launch.view.describe(),
                    g.id().unwrap_or(0)
                ));
                game = Some(g);
            }
            Err(e) => {
                println!("FAIL: setup: could not start the game: {e}");
                let _ = installed.remove();
                return ExitCode::from(2);
            }
        }
    }

    if !opts.net.is_none() {
        say(&format!("network: --net {}", opts.net));
    }
    let transport = match LocalHost::bind_with("127.0.0.1:0", opts.net.for_end(0)) {
        Ok(t) => t,
        Err(e) => {
            println!("FAIL: setup: could not open the session: {e}");
            return ExitCode::from(2);
        }
    };
    let host = transport.local_addr();
    let mut cfg = Config::new(SocketAddr::from(([127, 0, 0, 1], port)), "host");
    cfg.map = Some(opts.map.clone());
    cfg.game_dir = Some(game_dir.clone());
    let t0 = Instant::now();
    let mut app = App::host(
        transport,
        cfg,
        Box::new(move |line: &str| {
            println!(
                "hlamp-bot: [app {:6.1}s] {line}",
                t0.elapsed().as_secs_f32()
            )
        }),
    );
    say(&format!("the app hosts on {host}"));

    let result = scenario::run(&mut app, host, &opts, &mut |line| say(line), &mut || {
        game.as_mut().map(|g| g.alive()).unwrap_or(true)
    });

    // Close what we started, pass or fail.
    app.shutdown();
    if let Some(mut g) = game.take() {
        app.command(&format!("addon_disable {}", addon::NAME));
        app.command("quit");
        if g.wait_or_kill(Duration::from_secs(30)) {
            say("closed the game");
        } else {
            say("the game did not quit within 30s; ended its process");
        }
    }
    drop(app);
    if keep_addon {
        say(&format!("addon left in {}", installed.path.display()));
    } else {
        match installed.remove() {
            Ok(()) => say("addon removed from the game folder"),
            Err(e) => say(&format!("could not remove the addon: {e}")),
        }
    }

    let total = started.elapsed().as_secs();
    match result {
        Ok(stages) => {
            let parts: Vec<String> = stages.iter().map(|s| s.describe()).collect();
            println!("PASS: {} ({total}s in all)", parts.join(" | "));
            ExitCode::SUCCESS
        }
        Err(f) => {
            println!("FAIL: {f} ({total}s in all)");
            ExitCode::from(1)
        }
    }
}

/// HM-85: `hlamp-bot runs`. The three runs share this process, one after
/// the other; each starts and closes its own games, as `chapter` does.
fn runs(argv: &[String]) -> ExitCode {
    use hlamp_bot::runs::{self, Private, Record};
    use std::sync::{Arc, Mutex};
    let mut route_file: Option<PathBuf> = None;
    let mut seeds: Option<(u64, u64)> = None;
    let mut out = hlamp_check::repo_root().join("target").join("chapter-runs");
    let mut chapter = "?".to_string();
    let mut pass: Vec<String> = Vec::new();
    let mut it = argv.iter().cloned();
    while let Some(arg) = it.next() {
        let r: Result<(), String> = (|| {
            let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
            match arg.as_str() {
                "--route" => route_file = Some(value("--route")?.into()),
                "--seeds" => seeds = Some(runs::parse_seed_pair(&value("--seeds")?)?),
                "--out" => out = value("--out")?.into(),
                "--chapter" => chapter = value("--chapter")?,
                "--net" => {
                    return Err("runs sets --net itself (plain, then bad with each seed)".into())
                }
                "--app-log" => {
                    return Err(
                        "runs writes each run's apps' log beside its results file (--out)".into(),
                    )
                }
                // P-6-F-21: a set is the whole route, as P-2's table counts
                // it; a part is run with chapter --from.
                "--from" => {
                    return Err("runs does a whole route's three runs; run part of a route with `hlamp-bot chapter --from STEP`".into())
                }
                _ => pass.push(arg.clone()),
            }
            Ok(())
        })();
        if let Err(e) = r {
            return usage_error(&e);
        }
    }
    let path = route_file.unwrap_or_else(hlamp_bot::route::default_route_path);
    let route = match std::fs::read_to_string(&path)
        .map_err(|e| format!("could not read the route {}: {e}", path.display()))
        .and_then(|t| hlamp_bot::route::Route::parse(&t))
    {
        Ok(r) => r,
        Err(e) => return usage_error(&e),
    };
    // HM-215: a broken known-differences list stops here, not in each run.
    if let Err(e) = hlamp_bot::known::load_for(&path) {
        return usage_error(&e);
    }
    // HM-263: and a broken expected-differences list.
    if let Err(e) = hlamp_bot::tracks::load_expected_for(&path) {
        return usage_error(&e);
    }
    // HM-216: the options passed on to each chapter run are checked once
    // here, as chapter reads them, so a mistyped one stops before any game
    // starts instead of failing all three runs.
    // HM-217: and the time scale they and the route give, so a `speed real`
    // route given --fast stops here too.
    let time_scale = match parse_pair_args(&pass, true)
        .and_then(|a| route.time_scale(a.fast_asked, a.opts.fast))
    {
        Ok(s) => s,
        Err(e) => return usage_error(&e),
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let seeds = match seeds {
        Some(s) => s,
        None => {
            let file = path.with_file_name(runs::SEEDS_FILE);
            let listed = std::fs::read_to_string(&file)
                .map_err(|e| format!("could not read {}: {e}", file.display()))
                .and_then(|t| runs::parse_seeds(&t));
            match listed.map(|m| m.get(&name).copied()) {
                Ok(Some(s)) => s,
                Ok(None) => {
                    return usage_error(&format!(
                        "no seeds for {name}: give --seeds A,B or add a line to {}",
                        file.display()
                    ))
                }
                Err(e) => return usage_error(&e),
            }
        }
    };
    if let Err(e) = std::fs::create_dir_all(&out) {
        return usage_error(&format!("could not make {}: {e}", out.display()));
    }
    let private = Private::from_env();
    let mut records: Vec<Record> = Vec::new();
    let mut lines = Vec::new();
    let mut stopped = false;
    for run in runs::plan(seeds) {
        say(&format!(
            "runs: {name} {} ({} of 3){}",
            run.label(),
            run.index + 1,
            run.net().map_or(String::new(), |n| format!(", --net {n}"))
        ));
        let sink = Arc::new(Mutex::new(Record {
            route: name.clone(),
            maps: route.maps(),
            run: run.label().to_string(),
            net: "off".into(),
            seed: run.seed,
            time_scale,
            steps: route.steps.len(),
            ..Record::default()
        }));
        let file = out.join(run.file_name(&name));
        let mut args = pass.clone();
        args.push("--route".into());
        args.push(path.to_string_lossy().into_owned());
        if let Some(n) = run.net() {
            args.push("--net".into());
            args.push(n);
        }
        // HM-218: the apps' log beside the results file (same name, .log).
        args.push("--app-log".into());
        args.push(file.with_extension("log").to_string_lossy().into_owned());
        let t = Instant::now();
        let code = pair(&args, true, Some(sink.clone()));
        // HM-216: a setup or usage problem (exit 2) would only repeat in
        // the next runs, so the runs stop here.
        stopped = code == ExitCode::from(runs::EXIT_SETUP);
        let mut rec = sink.lock().map(|r| r.clone()).unwrap_or_default();
        rec.seconds = t.elapsed().as_secs();
        rec.finished = runs::now_utc();
        if !rec.passed && rec.failure.is_none() {
            rec.failure =
                Some("setup: the run stopped before the route (see its console output)".into());
        }
        let shown = shown_path(&file);
        if let Err(e) = std::fs::write(&file, rec.to_json(&private)) {
            say(&format!("could not write {}: {e}", file.display()));
        }
        lines.push(private.scrub(&rec.summary_line(&shown)));
        records.push(rec);
        if stopped {
            break;
        }
    }
    println!(
        "hlamp-bot: runs of {name} (seeds {}, {}):",
        seeds.0, seeds.1
    );
    for l in &lines {
        println!("  {l}");
    }
    if stopped {
        // No table row: a setup problem isn't a chapter result.
        println!(
            "  stopped after run {} of 3: a setup or usage problem (exit code 2, see its console output); the other runs were not started",
            records.len()
        );
        return ExitCode::from(runs::final_exit_code(&records, true));
    }
    println!("  {}", runs::games_line(&records));
    println!("table row for docs/projects/P-2.md:");
    println!("{}", private.scrub(&runs::table_row(&chapter, &records)));
    ExitCode::from(runs::final_exit_code(&records, false))
}

/// What `pair` and `chapter` read from their options, before anything
/// starts.
struct PairArgs {
    game_dir: PathBuf,
    addon_dir: PathBuf,
    opts: PairOptions,
    port: u16,
    mode: Option<Mode>,
    keep_addon: bool,
    route_file: Option<PathBuf>,
    shots: Option<PathBuf>,
    /// HM-217: the time scale asked for (`--fast N`, or 1 for
    /// `--real-time`), `None` when neither was given: a `speed real` route
    /// refuses a `--fast` above 1 but not the default.
    fast_asked: Option<f32>,
    /// HM-218: print the two apps' log on the console too (`--verbose`).
    verbose: bool,
    /// HM-218: the file the two apps' log goes to (`--app-log FILE`;
    /// default [`default_app_log`]).
    app_log: Option<PathBuf>,
    /// P-6-F-21: `chapter --from STEP`: run the route from this step on.
    from: Option<String>,
}

/// HM-218: where `pair` and `chapter` write the two apps' log when no
/// `--app-log` is given: `target/hlamp-bot/pair-apps.log` or
/// `chapter-apps.log`.
fn default_app_log(chapter: bool) -> PathBuf {
    hlamp_check::repo_root()
        .join("target")
        .join("hlamp-bot")
        .join(if chapter {
            "chapter-apps.log"
        } else {
            "pair-apps.log"
        })
}

/// HM-218: a path as the console shows it: relative to the repo when it is
/// inside it, with forward slashes.
fn shown_path(p: &std::path::Path) -> String {
    p.strip_prefix(hlamp_check::repo_root())
        .unwrap_or(p)
        .display()
        .to_string()
        .replace('\\', "/")
}

/// HM-218: the two apps' log lines go to a file (one line each, written as
/// it comes so a crash keeps what was logged), and to the console only
/// with `--verbose`. The console keeps hlamp-bot's own step lines and the
/// verdict.
#[derive(Clone)]
struct AppLog {
    file: Option<std::sync::Arc<std::sync::Mutex<std::io::LineWriter<std::fs::File>>>>,
    verbose: bool,
}

impl AppLog {
    /// Opens `path` (making its folder). If it can't, the log goes to the
    /// console as before, and the error says why.
    fn open(path: &std::path::Path, verbose: bool) -> (AppLog, Result<(), String>) {
        let opened = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::File::create(path))
            .map_err(|e| format!("could not write the apps' log to {}: {e}", path.display()));
        match opened {
            Ok(f) => (
                AppLog {
                    file: Some(std::sync::Arc::new(std::sync::Mutex::new(
                        std::io::LineWriter::new(f),
                    ))),
                    verbose,
                },
                Ok(()),
            ),
            Err(e) => (
                AppLog {
                    file: None,
                    verbose: true,
                },
                Err(e),
            ),
        }
    }

    fn line(&self, text: &str) {
        if self.verbose || self.file.is_none() {
            println!("{text}");
        }
        if let Some(f) = &self.file {
            if let Ok(mut f) = f.lock() {
                use std::io::Write;
                let _ = writeln!(f, "{text}");
            }
        }
    }
}

/// HM-216: reads `pair`'s or `chapter`'s options without starting anything,
/// so `runs` can check the options it passes on once, before its first run.
fn parse_pair_args(argv: &[String], chapter: bool) -> Result<PairArgs, String> {
    let mut game_dir = std::env::var_os("HLAMP_GAME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(game::DEFAULT_GAME_DIR));
    let mut addon_dir = hlamp_check::repo_addon_dir();
    let mut opts = PairOptions::default();
    let mut port: u16 = 29000;
    let mut mode: Option<Mode> = None;
    let mut keep_addon = false;
    let mut route_file: Option<PathBuf> = None;
    let mut shots: Option<PathBuf> = None;
    let mut fast_asked: Option<f32> = None;
    let mut verbose = false;
    let mut app_log: Option<PathBuf> = None;
    let mut from: Option<String> = None;
    let mut it = argv.iter().cloned();
    while let Some(arg) = it.next() {
        let r: Result<(), String> = (|| {
            let mut copy = Copy::default();
            if arg != "--copy" && view::parse_option(&arg, &mut || it.next(), &mut mode, &mut copy)?
            {
                return Ok(());
            }
            let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
            match arg.as_str() {
                "--moves" | "--map" | "--world" | "--doors" | "--props" | "--enemies"
                | "--crabs" | "--manhacks" | "--grunts" | "--thrown" | "--hits" | "--glass"
                | "--panes" | "--busy" | "--tied" | "--shove" | "--shots" | "--levels"
                | "--late" | "--puzzles" | "--desync" | "--resin" | "--weapons"
                | "--slow-client"
                    if chapter =>
                {
                    return Err(format!("{arg} is for hlamp-bot pair, not chapter"))
                }
                "--moves" => {
                    opts.moves = value("--moves")?
                        .parse()
                        .map_err(|_| "--moves needs a number")?
                }
                "--bots" => {
                    opts.bots = value("--bots")?
                        .parse()
                        .ok()
                        .filter(|n| *n <= protocol::MAX_SLOT as usize - 2)
                        .ok_or("--bots takes 0 to 13")?
                }
                "--map" => opts.map = value("--map")?,
                "--world" => opts.world = true,
                "--doors" => opts.doors = true,
                "--props" => opts.props = true,
                "--enemies" => opts.enemies = true,
                "--crabs" => opts.crabs = true,
                "--manhacks" => opts.manhacks = true,
                "--grunts" => opts.grunts = true,
                "--thrown" => opts.thrown = true,
                "--hits" => opts.hits = true,
                "--hits-only" => {
                    opts.hits = true;
                    opts.hits_only = value("--hits-only")?
                        .split(',')
                        .map(|c| c.trim().to_string())
                        .filter(|c| !c.is_empty())
                        .collect();
                }
                "--glass" => opts.glass = true,
                "--panes" => opts.panes = true,
                "--busy" => opts.busy = true,
                "--tied" => opts.tied = true,
                "--shove" => {
                    let v = value("--shove")?;
                    if !matches!(v.as_str(), "1" | "0" | "auto") {
                        return Err("--shove takes 1, 0 or auto".into());
                    }
                    opts.shove = Some(v);
                }
                "--shots" => shots = Some(PathBuf::from(value("--shots")?)),
                "--levels" => opts.levels = true,
                "--slow-client" => {
                    let secs: f32 = value("--slow-client")?
                        .parse()
                        .ok()
                        .filter(|s: &f32| (0.0..=80.0).contains(s))
                        .ok_or("--slow-client takes seconds, 0 to 80")?;
                    opts.slow_client = Some(Duration::from_secs_f32(secs));
                }
                "--late" => opts.late = true,
                "--resin" => opts.resin = true,
                "--weapons" => {
                    opts.weapons = Some(match value("--weapons")?.as_str() {
                        "client" => pair::Solver::Client,
                        "host" => pair::Solver::Host,
                        _ => return Err("--weapons takes client or host".into()),
                    })
                }
                "--early" => opts.early = true,
                "--after-load" => opts.early = false,
                "--desync" => opts.desync = true,
                "--puzzles" => {
                    opts.puzzles = Some(match value("--puzzles")?.as_str() {
                        "client" => pair::Solver::Client,
                        "host" => pair::Solver::Host,
                        _ => return Err("--puzzles takes client or host".into()),
                    })
                }
                "--setpos" => opts.setpos = value("--setpos")?,
                "--game-dir" => game_dir = value("--game-dir")?.into(),
                "--addon" => addon_dir = value("--addon")?.into(),
                "--port" => {
                    port = value("--port")?
                        .parse()
                        .ok()
                        .filter(|p| *p < u16::MAX)
                        .ok_or("--port needs a number")?
                }
                "--keep-addon" => keep_addon = true,
                "--net" => opts.net = Conditions::parse(&value("--net")?)?,
                "--real-time" => {
                    opts.fast = 1.0;
                    fast_asked = Some(1.0);
                }
                "--fast" => {
                    opts.fast = value("--fast")?
                        .parse()
                        .ok()
                        .filter(|s: &f32| (1.0..=16.0).contains(s))
                        .ok_or("--fast takes a time scale from 1 to 16")?;
                    fast_asked = Some(opts.fast);
                }
                "--route" if chapter => route_file = Some(value("--route")?.into()),
                // P-6-F-21: run the route from a later step on.
                "--from" if chapter => from = Some(value("--from")?),
                // HM-263: no whole-world track compare (to time runs
                // without it, or for runs that don't need it).
                "--no-tracks" if chapter => opts.tracks = false,
                // HM-218: where the two apps' log goes, and whether it is
                // printed here too.
                "--verbose" => verbose = true,
                "--app-log" => app_log = Some(value("--app-log")?.into()),
                a => return Err(format!("unknown option {a}")),
            }
            Ok(())
        })();
        r?;
    }
    Ok(PairArgs {
        game_dir,
        addon_dir,
        opts,
        port,
        mode,
        keep_addon,
        route_file,
        shots,
        fast_asked,
        verbose,
        app_log,
        from,
    })
}

fn pair(argv: &[String], chapter: bool, sink: Option<hlamp_bot::runs::Sink>) -> ExitCode {
    let PairArgs {
        game_dir,
        addon_dir,
        mut opts,
        port,
        mode,
        keep_addon,
        route_file,
        shots,
        fast_asked,
        verbose,
        app_log,
        from,
    } = match parse_pair_args(argv, chapter) {
        Ok(a) => a,
        Err(e) => return usage_error(&e),
    };
    if let Some(to) = shots {
        let from = game_dir.join("game");
        opts.shots = Some((from, to));
    }
    if chapter {
        let path = route_file.unwrap_or_else(hlamp_bot::route::default_route_path);
        let route = match std::fs::read_to_string(&path)
            .map_err(|e| format!("could not read the route {}: {e}", path.display()))
            .and_then(|t| hlamp_bot::route::Route::parse(&t))
        {
            Ok(r) => r,
            Err(e) => return usage_error(&e),
        };
        // P-6-F-21: only the part from a later step, started in its map.
        let route = match from {
            None => route,
            Some(which) => match route.from_step(&which) {
                Ok((part, n)) => {
                    say(&format!(
                        "--from: starting at step {n} of {} (\"{}\") in {}; the steps before it are not run, so what they did is not done",
                        route.steps.len(),
                        part.steps[0].name,
                        part.map
                    ));
                    part
                }
                Err(e) => return usage_error(&e),
            },
        };
        say(&format!(
            "route {}: {} steps through {}",
            path.display(),
            route.steps.len(),
            route.maps().join(" -> ")
        ));
        // HM-215: the route's known differences (known.txt next to it).
        opts.known = match hlamp_bot::known::load_for(&path) {
            Ok(k) => k,
            Err(e) => return usage_error(&e),
        };
        if !opts.known.is_empty() {
            let tickets: Vec<&str> = opts.known.iter().map(|k| k.ticket.as_str()).collect();
            say(&format!(
                "{} known difference(s) for this route in {} ({}): labelled known, they don't fail the run",
                opts.known.len(),
                hlamp_bot::known::KNOWN_FILE,
                tickets.join(", ")
            ));
        }
        // HM-263: what is meant to differ in the track compare
        // (expected.txt next to the route), each rule printed with what it
        // covered as each step ends.
        if opts.tracks {
            opts.expected = match hlamp_bot::tracks::load_expected_for(&path) {
                Ok(e) => e,
                Err(e) => return usage_error(&e),
            };
            say(&format!(
                "whole-world track compare on (--no-tracks turns it off): every visible entity recorded in both games during each step, {} expected-difference rule(s) in {}",
                opts.expected.len(),
                hlamp_bot::tracks::EXPECTED_FILE
            ));
        } else {
            say("whole-world track compare off (--no-tracks)");
        }
        // HM-217: a `speed real` route runs at real time, and refuses --fast.
        opts.fast = match route.time_scale(fast_asked, opts.fast) {
            Ok(s) => s,
            Err(e) => return usage_error(&e),
        };
        if route.real_time {
            say("the route says `speed real`: it runs at real time");
        }
        opts.map = route.map.clone();
        opts.world = true;
        opts.chapter = Some(route);
    }
    if let Some(s) = &sink {
        if let Ok(mut r) = s.lock() {
            r.net = opts.net.to_string();
            r.time_scale = opts.fast;
            r.tracks_on = chapter && opts.tracks;
        }
        opts.record = Some(s.clone());
    }
    if opts.map.is_empty() || opts.map.contains(char::is_whitespace) || opts.map.contains(';') {
        return usage_error("--map takes one map name");
    }
    let started = Instant::now();
    let mode = mode.unwrap_or_else(view::load);

    if game::already_running() {
        println!("FAIL: setup: the game is already running. Close it first.");
        return ExitCode::from(2);
    }
    let installed = match addon::install(&addon_dir, &addon::addons_dir(&game_dir)) {
        Ok(i) => i,
        Err(e) => {
            println!("FAIL: setup: could not copy the addon into the game: {e}");
            return ExitCode::from(2);
        }
    };
    let addon_path = installed.path.clone();
    say(&format!(
        "addon copied to {} (shared by both games)",
        addon_path.display()
    ));

    // The host's game first, in the remembered mode (`hlamp-check mode`)
    // unless --show or --quiet.
    let launch = |index: usize, port: u16| game::Launch {
        port,
        view: View::for_screen(mode, Copy { index, count: 2 }),
    };
    let first = launch(0, port);
    let mut games: Vec<game::Game> = Vec::new();
    match game::Game::start(&game_dir, &first) {
        Ok(g) => {
            say(&format!(
                "started the host's game ({}) on port {port}, process {}",
                first.view.describe(),
                g.id().unwrap_or(0)
            ));
            games.push(g);
        }
        Err(e) => {
            println!("FAIL: setup: could not start the game: {e}");
            let _ = installed.remove();
            return ExitCode::from(2);
        }
    }

    if !opts.net.is_none() {
        say(&format!("network: --net {}", opts.net));
    }
    let transport = match LocalHost::bind_with("127.0.0.1:0", opts.net.for_end(0)) {
        Ok(t) => t,
        Err(e) => {
            println!("FAIL: setup: could not open the session: {e}");
            return ExitCode::from(2);
        }
    };
    let host_addr = transport.local_addr();
    // HM-218: the two apps' own log (thousands of lines in a chapter) goes
    // to a file, so the console keeps the steps and the verdict.
    let app_log_path = app_log.unwrap_or_else(|| default_app_log(chapter));
    let (app_log, opened) = AppLog::open(&app_log_path, verbose);
    let logged_to_file = opened.is_ok();
    match opened {
        Ok(()) => say(&format!(
            "the apps' log goes to {}{}",
            shown_path(&app_log_path),
            if verbose {
                " and here"
            } else {
                " (--verbose prints it here too)"
            }
        )),
        Err(e) => say(&format!("{e}; it is printed here instead")),
    }
    let t0 = Instant::now();
    let log = move |who: &'static str| -> Box<dyn FnMut(&str) + Send> {
        let app_log = app_log.clone();
        Box::new(move |line: &str| {
            app_log.line(&format!(
                "hlamp-bot: [{who} {:6.1}s] {line}",
                t0.elapsed().as_secs_f32()
            ))
        })
    };
    let mut cfg = Config::new(SocketAddr::from(([127, 0, 0, 1], port)), "host");
    cfg.map = Some(opts.map.clone());
    cfg.game_dir = Some(game_dir.clone());
    let mut host = App::host(transport, cfg, log("host app"));
    say(&format!("the host app hosts on {host_addr}"));

    // Called once the host game runs the addon in the map: the second
    // game can't start until the first one's instance lock is closed.
    let first_pid = games[0].id().unwrap_or(0);
    let second: RefCell<Option<game::Game>> = RefCell::new(None);
    let client_port = port + 1;
    let client_net = opts.net.for_end(1);
    // The second game starts right away (HM-57, the default since HM-213),
    // so it boots while the host loads and waits at its main menu until its
    // app joins and loads the host's map; with --after-load or --late it
    // starts once the host's game runs the addon in the map.
    let start_second = || -> Result<(), String> {
        game::close_instance_lock(first_pid, Duration::from_secs(60))
            .map_err(|e| format!("could not let a second copy start: {e}"))?;
        say("closed the first game's instance lock");
        let l = launch(1, client_port);
        let g = game::Game::start(&game_dir, &l)
            .map_err(|e| format!("could not start the second game: {e}"))?;
        say(&format!(
            "started the client's game ({}) on port {client_port}, process {}",
            l.view.describe(),
            g.id().unwrap_or(0)
        ));
        *second.borrow_mut() = Some(g);
        Ok(())
    };
    if pair::starts_early(&opts) {
        if let Err(e) = start_second() {
            println!("FAIL: setup: {e}");
            for g in games.iter_mut() {
                g.wait_or_kill(Duration::ZERO);
            }
            let _ = installed.remove();
            return ExitCode::from(2);
        }
    }
    let mut start_client = || -> Result<App<LocalClient>, String> {
        if second.borrow().is_none() {
            start_second()?;
        }
        let t = LocalClient::connect_with(host_addr, client_net)
            .map_err(|e| format!("the client can't reach the host: {e}"))?;
        let mut cfg = Config::new(SocketAddr::from(([127, 0, 0, 1], client_port)), "client");
        cfg.game_dir = Some(game_dir.clone());
        // HM-46: a client whose game loads late.
        cfg.follow_delay = opts.slow_client.unwrap_or(Duration::ZERO);
        Ok(App::join(t, cfg, log("client app")))
    };
    let mut client: Option<App<LocalClient>> = None;
    // HM-214: the addon copied and the games launched count as starting
    // them; pair::run adds the wait for the host's game to answer.
    let setup = started.elapsed();
    if let Some(Ok(mut r)) = sink.as_ref().map(|s| s.lock()) {
        r.start_seconds += setup.as_secs_f64();
    }
    let result = {
        let first_game = &mut games[0];
        pair::run(
            &mut host,
            host_addr,
            &mut client,
            &mut start_client,
            &opts,
            &mut |line| say(line),
            &mut || first_game.alive() && second.borrow_mut().as_mut().map_or(true, |g| g.alive()),
        )
    };
    if let Some(g) = second.into_inner() {
        games.push(g);
    }

    // Close what we started, pass or fail.
    let closing = Instant::now();
    host.shutdown();
    if let Some(c) = client.as_mut() {
        c.shutdown();
    }
    for app in [&mut host as &mut dyn pair::Side]
        .into_iter()
        .chain(client.as_mut().map(|c| c as &mut dyn pair::Side))
    {
        app.command(&format!("addon_disable {}", addon::NAME));
        app.command("quit");
    }
    for (i, g) in games.iter_mut().enumerate() {
        let who = if i == 0 { "host's" } else { "client's" };
        if g.wait_or_kill(Duration::from_secs(30)) {
            say(&format!("closed the {who} game"));
        } else {
            say(&format!(
                "the {who} game did not quit within 30s; ended its process"
            ));
        }
    }
    drop(host);
    drop(client);
    if keep_addon {
        say(&format!("addon left in {}", addon_path.display()));
    } else {
        match installed.remove() {
            Ok(()) => say("addon removed from the game folder"),
            Err(e) => say(&format!("could not remove the addon: {e}")),
        }
    }

    // Nothing may be left behind.
    let mut left = Vec::new();
    if game::already_running() {
        left.push("a copy of the game is still running".to_string());
    }
    if !keep_addon && addon_path.exists() {
        left.push(format!("the addon is still in {}", addon_path.display()));
    }

    let closed = closing.elapsed();
    say(&format!(
        "starting the games took {:.1}s before the check, closing them {:.1}s",
        setup.as_secs_f32(),
        closed.as_secs_f32()
    ));
    if logged_to_file {
        say(&format!("the apps' log: {}", shown_path(&app_log_path)));
    }
    let total = started.elapsed().as_secs();
    if let Some(Ok(mut r)) = sink.as_ref().map(|s| s.lock()) {
        r.close_seconds = closed.as_secs_f64();
        match &result {
            Ok(_) if !left.is_empty() => r.failure = Some(format!("cleanup: {}", left.join("; "))),
            Ok(rep) => {
                r.passed = true;
                r.known = rep.known.clone();
            }
            Err(f) => r.failure = Some(format!("{}: {}", f.step, f.reason)),
        }
    }
    match result {
        Ok(_) if !left.is_empty() => {
            println!("FAIL: cleanup: {} ({total}s in all)", left.join("; "));
            ExitCode::from(1)
        }
        Ok(report) if !report.known.is_empty() => {
            // HM-215: only differences an open ticket already tracks.
            println!(
                "PASS except known differences {}: {}; both games closed and the addon removed ({total}s in all)",
                report.known.join(", "),
                report.describe()
            );
            ExitCode::from(hlamp_bot::runs::EXIT_KNOWN)
        }
        Ok(report) => {
            println!(
                "PASS: {}; both games closed and the addon removed ({total}s in all)",
                report.describe()
            );
            ExitCode::SUCCESS
        }
        Err(f) => {
            if !left.is_empty() {
                say(&format!("after the failure: {}", left.join("; ")));
            }
            println!("FAIL: {f} ({total}s in all)");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    /// HM-216: `runs` checks the options it passes on with this before any
    /// game starts, so a mistyped one is a usage problem once, not three
    /// failed chapter runs.
    #[test]
    fn the_apps_log_goes_to_a_file_unless_verbose() {
        // HM-218
        let a = parse_pair_args(&args(&["--bots", "2"]), true).expect("parses");
        assert!(!a.verbose);
        assert!(a.app_log.is_none());
        assert!(default_app_log(true).ends_with("target/hlamp-bot/chapter-apps.log"));
        assert!(default_app_log(false).ends_with("target/hlamp-bot/pair-apps.log"));
        let a =
            parse_pair_args(&args(&["--verbose", "--app-log", "x/y.log"]), false).expect("parses");
        assert!(a.verbose);
        assert_eq!(a.app_log, Some(PathBuf::from("x/y.log")));
        assert!(parse_pair_args(&args(&["--app-log"]), true).is_err());

        let dir = std::env::temp_dir().join(format!("hlamp-hm218-{}", std::process::id()));
        let path = dir.join("sub").join("apps.log");
        let (log, opened) = AppLog::open(&path, false);
        assert!(opened.is_ok());
        log.clone()
            .line("hlamp-bot: [host app    1.0s] story cue 1 on 1");
        log.line("hlamp-bot: [client app    1.2s] joined");
        drop(log);
        let text = std::fs::read_to_string(&path).expect("log written");
        assert_eq!(
            text.lines().collect::<Vec<_>>(),
            [
                "hlamp-bot: [host app    1.0s] story cue 1 on 1",
                "hlamp-bot: [client app    1.2s] joined"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// P-6-F-9: a usage problem prints the error, the five-line synopsis and
    /// a pointer to --help, never the whole help text.
    #[test]
    fn a_usage_error_is_short_and_points_to_help() {
        let text = usage_error_text("unknown option --fats");
        assert!(text.starts_with("hlamp-bot: unknown option --fats\nusage: hlamp-bot join"));
        assert!(text.ends_with("Run `hlamp-bot --help` for every option."));
        assert!(text.lines().count() <= 8, "{text}");
        assert!(!text.contains("--route FILE"));
        assert!(USAGE.lines().count() > 100);
        assert!(wants_help(&args(&["pair", "--bots", "2", "--help"])));
        assert!(wants_help(&args(&["-h"])));
        assert!(!wants_help(&args(&["pair", "--bots", "2"])));
    }

    #[test]
    fn options_passed_to_chapter_runs_are_checked_without_starting_anything() {
        let a = parse_pair_args(&args(&["--fast", "4", "--bots", "2", "--quiet"]), true)
            .expect("chapter's own options parse");
        assert_eq!(a.opts.fast, 4.0);
        assert_eq!(a.opts.bots, 2);
        assert_eq!(
            parse_pair_args(&args(&["--fats", "4"]), true)
                .err()
                .as_deref(),
            Some("unknown option --fats")
        );
        assert!(parse_pair_args(&args(&["--moves", "3"]), true)
            .err()
            .is_some_and(|e| e.contains("not chapter")));
        assert!(parse_pair_args(&args(&["--fast", "40"]), true).is_err());
        // HM-217: what was asked for, apart from the default, so a `speed
        // real` route can refuse --fast but not the default.
        assert_eq!(a.fast_asked, Some(4.0));
        assert_eq!(
            parse_pair_args(&args(&["--quiet"]), true)
                .unwrap()
                .fast_asked,
            None
        );
        assert_eq!(
            parse_pair_args(&args(&["--real-time"]), true)
                .unwrap()
                .fast_asked,
            Some(1.0)
        );
        assert!(parse_pair_args(&args(&["--port"]), true).is_err());
        // --route is chapter's alone.
        assert!(parse_pair_args(&args(&["--route", "x.route"]), false).is_err());
        // P-6-F-21: so is --from.
        assert_eq!(
            parse_pair_args(&args(&["--from", "12"]), true)
                .unwrap()
                .from
                .as_deref(),
            Some("12")
        );
        assert!(parse_pair_args(&args(&["--from", "12"]), false).is_err());
        assert!(parse_pair_args(&args(&["--from"]), true).is_err());
        // HM-263: the track compare is on unless --no-tracks, chapter's alone.
        assert!(parse_pair_args(&args(&[]), true).unwrap().opts.tracks);
        assert!(
            !parse_pair_args(&args(&["--no-tracks"]), true)
                .unwrap()
                .opts
                .tracks
        );
        assert!(parse_pair_args(&args(&["--no-tracks"]), false).is_err());
    }
}
