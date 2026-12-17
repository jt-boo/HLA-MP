# Bots and chapter runs

covers: crates/bot/, tools/close_instance_lock.py

## What it does

`hlamp-bot` tests HLA-MP's syncing with one PC, one Steam account and no
headset. It has five commands:

- **`join`**: fake players (bots) join a running session and move their head
  and hands in scripted patterns, so a tester sees other players without
  anyone else playing.
- **`check`**: the one-game check. One real game hosts a session, bots join
  it in stages (by default 2 players, then 10), and the addon must draw every bot's avatar where
  the bot is.
- **`pair`**: the two-game check. Two real copies of Half-Life: Alyx run on
  one PC, one hosting and one joining, and each must draw the other player
  where it stands. Options add checks of the shared world (props, doors,
  puzzles, enemies, level changes, late joins, the desync repair and more).
- **`chapter`**: two games and two bots (four players) driven through a
  chapter, step by step, from a route file in `crates/bot/routes/`, with
  both games' shared worlds compared after every step.
- **`runs`**: a chapter's three recorded runs (plain, then a bad network
  under two fixed seeds), each saved as a results file, with a row for the
  table in [P-2](../projects/P-2.md).

```
cargo run --release -p hlamp-bot -- join 127.0.0.1:27100 --count 3
cargo run --release -p hlamp-bot -- check
cargo run --release -p hlamp-bot -- pair --world
cargo run --release -p hlamp-bot -- chapter --route crates/bot/routes/chapter2.route
cargo run --release -p hlamp-bot -- runs --route crates/bot/routes/elevator.route --chapter 1
```

Every check prints PASS or FAIL with its numbers; exit code 0, 1, or 2 for a
setup or usage problem (a chapter run whose differences all have an open
ticket prints "PASS except known differences" with exit code 3). Unless told otherwise (`--attach`, `--keep-addon`),
each check closes the games it started and takes the addon out of the game
folder again.

## How it works

### Fake players (`join`)

**`hlamp-bot join [ADDR]`** connects bots to a session (default
127.0.0.1:27100, where `hlamp host` listens) over the local transport. Each
bot waits for the host player's pose and plays its pattern in front of it
(slot by slot in two rows, 70 units apart, so ten players don't overlap),
sending its head and both hands 30 times a second. Every 5 seconds each bot
prints how many poses it received from every other player and where the
host player's head is. Options: `--count N` (1 to 15), `--pattern
circle|wave|walk` (default: by slot: circle, wave, walk, circle, ...),
`--name PREFIX`, `--at X,Y,Z` (play in front of this point instead of the
host player), `--seconds S` (leave after S seconds).

The patterns (`crates/bot/src/pattern.rs`) are functions of time, 4 seconds a loop,
all under 80 units a second:
- **circle**: the head goes round a 30-unit circle, facing the way it moves,
  hands in front;
- **wave**: the head stands still facing the host; the right hand waves
  above the shoulder, the left hangs down;
- **walk**: side steps 35 units either way facing the host, with a small
  bob and swinging hands (side steps, because turning on the spot would
  swing the hands faster than an avatar can follow).

### The one-game check (`check`)

**`hlamp-bot check`** is the one-game check. It starts the game in the
saved mode, as `hlamp-check` does (quiet: no window, no sound, never the
keyboard focus; watch: a window; `--show` and `--quiet` pick for one run),
copies the addon in, hosts a
session for it with the `hlamp` app (which loads the map with the addon),
then for each stage (default `--bots 1,9`: 2 players, then 10):
1. the bots join; each gets a slot, the app draws its avatar, and each must
   receive the host player's pose: the same head as the game's `POSE` line;
2. three times a second apart, `hlamp_dump` must show every avatar's head
   and hands within 4 units of where its bot's pattern was at some moment
   in the second before (the avatar trails its bot a little);
3. the app's console writes are counted, and the game must not drop any;
4. the bots stand still; after 0.6 s every avatar must be at its bot's last
   pose (0.5 units, 1 degree, as `hlamp-check`);
5. every bot must have poses from every other player.

At the end the bots leave and the dump must be empty. It prints PASS or
FAIL with each stage's numbers; exit code 0, 1, or 2 for a setup problem.
Other options: `--map`, `--game-dir`, `--addon`, `--port`, `--attach`,
`--keep-addon`, `--net NET` (see below), and `--join-after S` (wait S seconds after the addon starts
before the first bots join, default 0: the addon holds avatars added in its
first second until its models have loaded, HM-22).

What it measured (HM-17, release build, about 35 seconds a run, six runs):
avatars followed their bots within 0.12 to 0.18 units and stood within 0.01
units of their last pose; with 10 players the app wrote about 65 `hlamp_pose`
commands a second in 22 packets a second, and the game dropped none. The
app wrote 22 updates a second rather than 30, because each wait was counted
from the moment of the last write and the loop wakes late on Windows. HM-23
fixed it: writes keep a steady beat (each is due one `pose_interval` after
the last was due). Two runs since: 31 packets a second with 2 and with 10
players (83 commands a second with 10), none dropped.

### The two-game pair check (`pair`)

**`hlamp-bot pair`** is the two-game check: two real copies of the game on
one PC see each other. It copies the addon in once (both copies share it)
and starts the host's game in the saved mode (watch mode puts the two
windows side by side, sound from the first only). The host's `hlamp` app
loads the map with the addon; 2 seconds after the addon starts, the tool
closes the first game's instance lock (`tools/close_instance_lock.py`, so
Python must be on the PATH, or named by `HLAMP_PYTHON`) and starts the
second game on the next VConsole port, with a second app that joins the
host's session over the local transport. One map load at a time, and the
host adds the client's avatar well after its addon started (HM-22). Then:
1. the client app loads the host's map with the addon;
2. each game must draw the other player where it stands: without a headset
   the addon reports a player as its eyes and no hands, so the other game's
   `hlamp_dump` must show that avatar's head at the eyes the player's own
   `POSE` line gives (0.5 units, 1 degree, once both stand still);
3. three times, both players are moved 32 units with `setpos` over their own
   consoles (the host along x, the client along y, back and forth), and each
   game's avatar of the other must follow. `setpos` is a cheat: without
   `sv_cheats 1` the game ignores it without a word, so the command sent is
   `sv_cheats 1;setpos X Y Z` (`--setpos CMD` changes the part before X Y Z);
4. 2 bots join the host (`--bots N`, 0 for none): both games must draw 3
   others, the bots within 4 units of their patterns and the other player
   where it stands; the players move once more;
5. the bots leave (each game draws 1 other again), then the client leaves
   (the host game draws nobody).

Both games are then closed, the addon taken out, and the tool checks that no
copy of the game is left and the addon folder is gone. It prints PASS or
FAIL; exit code 0, 1, or 2 for a setup problem. Other options: `--moves N`
(default 3), `--world`, `--doors`, `--map`, `--game-dir`, `--addon`, `--port N` (the host's; the
client's is N+1), `--show`, `--quiet`, `--keep-addon`, `--net NET`,
`--props`, `--enemies`, `--levels`, `--late`.

### What `pair` can add

**`--world`** (HM-29) adds the shared world after step 2: both games must
list the map's shared entities and the client must match them to the host's
list; every physics prop the host's game made after load and shared as a
spawn (a template's) must then be in the client's game too, and the tool
names them ("spawned props the host shared, all in the client's game": on
`a2_headcrabs_tunnel`, the shotgun bar for the wheel, HM-370); then a prop
both games have is removed in the host's game (`ent_fire
<name> kill` when it has a name only it has, otherwise `hlamp_wdo <id>
remove`), and the client's game must lose it (`hlamp_winfo`), with nothing
coming back: no request from the client for that entity, and the entity
changed once in the host's world (so nothing was applied to it). Requests for
other entities don't count (HM-185, as HM-59): the map keeps playing, and on
`a2_quarantine_entrance` the host reaches its first checkpoint about when the
step ends, which moves the client's player into a trigger whose touch goes to
the host as a request. The pass line names any such request ("asked about
other things meanwhile").

Then the authority step (HM-41): a prop both games have, more than 512 units
from the client player, gets `OnUser1` hooked in both games
(`hlamp_whook`). The client's game fires it with no activator, as its own
map logic would (`hlamp_wtest <id> OnUser1 world`): the client app must
count it as local drift and send no request for that prop, and the host's
world must not change (HM-59: only the prop's own requests count; the
client app counts requests per entity, and any other entity the client's
player asked about meanwhile is named in the result). The client's player then fires it from where it stands (`...
player`): the host must refuse it (out of reach) and the client app must put
the entity back. Last the client player is moved next to the prop
(`setpos`; put there again, up to 3 times, when the host's start
checkpoint moves it away first) and fires it again: the host's game must do it (the entity is
marked fired in the host's world); then the player is moved back.

**`--doors`** (HM-30; a map with doors, buttons and triggers: `--map
a2_hideout`) adds, after that (or after step 3 without `--world`):

1. The client player is put next to a button both games have and presses it
   (`hlamp_wtest <id> OnIn player`): the host's world must count exactly one
   press, its game must have done one request, and the client's addon must
   count 1 (`hlamp_winfo ... count=1`).
2. Both games press another button at the same moment: both must count 1
   (the host's app refuses the client's press as made against an older
   state, or its addon drops it as the same press).
3. The client player is put next to a closed, named door and opens it
   (`ent_fire <name> Open` in its game): the host's world must end with it
   open and settled, from exactly one request, and the client's door must
   have started opening once (its own `Open`; the host's open state does
   nothing to a door already open).
4. The client player is put inside `trigger_once`s the host hasn't fired,
   one by one, until one fires in the host's game (a trigger disabled there
   doesn't): exactly one request applied, and the trigger is gone from both.
5. Every door and button must end the same in both games: the same door
   state, angles within 3 degrees, the same press count.

**`--puzzles client|host`** (HM-33; with `--world`, on
`a2_quarantine_entrance`, `a2_pistol` or `a2_hideout`) adds, after the
world steps, the map's puzzles solved in the client's (`client`) or the
host's (`host`) game. Without hands their steps are fired by console in the
solver's game; with `client` the client player is first put next to each
(each side tried until it stays standing, and with `god`, since some spots
drop it out of the map or by a barnacle):

1. Every holo hacking plug (`hlamp_wtest <id> OnHackSuccess player`), the
   Combine console (`OnCompleted`) and each wire path in turn (`OnPowerOn`,
   standing at the port's plug): the host's world must have it solved (or
   powered), changed exactly once, from at least one client request with
   `client`, and the other game's addon must show it solved (`hlamp_winfo
   ... solved=1`, `on=1`); a plug's trigger must be found and removed in the
   game that replayed it.
2. Each crank wheel: turned half way (`hlamp_wturn <id> 0.5 player`): the
   host's world must have it at 500 and the other game's wheel there too,
   with the roller door at the same height in both (watched); then turned
   all the way and done (`OnCompletionA`): solved in both.
3. The winch panel (`a2_hideout`): its two right buttons pressed
   (`8271_winch_buttons_c`, `_o`): every winch button's count the same in
   both games.
4. Every puzzle both games share must end the same (solved, powered, turn
   within 10 thousandths), and what they open must be open in both
   (`hlamp_wnamed`): the locker and the powered door playing `open`,
   `block_quarantine_tunnel` gone, the roller doors and the eye door moved
   from where they were and within 2 units of each other.

`HLAMP_PAIR_CONSOLE=<folder>` writes every console line of each game to
`<folder>/host_game.log` and `client_game.log`, to find out why a step
failed (they can show the Steam name: keep them outside the repo).

**`--props`** (HM-31; a map with many props: `--map
a2_quarantine_entrance`) adds, after `--world`'s steps (or after step 3),
checks of physics props, standing in for the hands with the addon's check
commands (`hlamp_wgrab`, `hlamp_wthrow`, `hlamp_wpush`, `hlamp_wbreak`).
Props are taken from those both games have at the same place, nearest
the client player first (maps keep some in rooms nobody can reach);
breakables only for step 5. "The same in both" means the two games have it
within 0.1 units (and degrees) of each other and within 1 unit of the rest
(a rest taken while a prop still crept may relax a little, alike in both).
Each step waits up to 8 seconds after the rest for that.

1. The client player is put next to a prop (trying each side) and picks it
   up: the host's world must make the client its owner. The player steps
   back (a body is solid only in its own game, so a prop resting against it
   would rest differently in the other) and the prop is thrown
   (`hlamp_wthrow <id> 0 250 220`): it must fly at least 8 units, the host's
   game must play it back, the host's world must take it back with the
   client's rest, and it must rest the same in both.
2. A prop more than 300 units from the client is knocked in the host's game
   (`hlamp_wpush`): the client's game must play it back and it must rest the
   same in both.
3. Both games pick up one prop at the same moment: exactly one claim is
   lost, the winner's game has it (`mode=mine`), the loser's has dropped it
   and follows (`mode=player`, frozen); dropped, it rests the same in both.
4. 20 props far from the client are knocked at once in the host's game (one
   packet): all must rest the same in both games.
5. A breakable next to the client player is broken by it (`hlamp_wbreak
   <id> player`): the host's world must mark it broken or removed and the
   host's game must lose it.

Measured results are in `docs/research/puzzles-and-physics.md` ("As built
(HM-31)").

**`--enemies`** (HM-32; `--map a2_pistol`) adds checks of enemies, with
the addon's check commands standing in for a gun (`hlamp_whit`; HM-53:
`hlamp_wshoot`, a ray traced as a bullet is) and for a
zombie the map would spawn (`hlamp_wnpcspawn`), and asking each game what
it has (`hlamp_wnpcinfo`, `hlamp_whealth`):

1. Every living enemy of the host's game is drawn in the client's by a
   puppet within 4 units of it, its copy alive with health padded above
   100000 and bone merged onto the puppet (HM-53). HM-330: a scene kind
   (`npc_furniture`, `generic_actor`) is the exception: its copy must not
   be merged (HM-120). a2_pistol's headcrab in the pipe is drawn by one
   (`npc_headcrab_pipe_spawn_prop`, an `npc_furniture`), which failed this
   check in every run until it was told apart.
   HM-52: and each puppet must look exactly like the host's enemy: the look
   read back from both games (`hlamp_wnpcinfo`'s `look`: material group,
   mesh group mask, scale, colour, clothing models) must be equal, and the
   hidden copy's mask and material group too. HM-296: the clothing models
   are compared regardless of order (as a multiset: a missing, extra or
   different piece still differs), since a puppet's clothes are made once
   their model has loaded (HM-268) and can come in another order than the
   host's; the leading fields are compared in order. The ragdoll checks
   (`--enemies` step 4, `--crabs`) and the chapter runs' settled
   compare use the same rule.
   HM-55: every enemy the map holds in a scripted pose (a `scripted_sequence`'s
   idle) must be played by its puppet with the same named animation (the
   puppet's own sequence read back), facing within 10 degrees, its eye point
   within 6 units of the host's enemy's on average over a second (16 for an
   idle that moves by itself, where each game is at its own point of the
   loop). Then (after the pictures of `--shots`) two sequences are begun in
   the host's game (`ent_fire ... BeginSequence`): `ss_surprise_zombie`, which
   ends by itself, and `4517_ss_zombie_lean_on_pillar`, which loops until
   cancelled (`CancelSequence`). For each, the client's puppet must begin the
   host's action at most 200 ms after the host's enemy, face within 10
   degrees, keep its eyes within 12 units of the host's on average while it
   plays, and go back to the animation codes once the host's enemy ends.
   These run before steps 2 to 4 (those enemies stand far from the zombies
   made there).
2. The host's game makes a zombie (`check_zombie` at 450,650,336): the
   client's game must draw it, looking like the host's (HM-52).
3. The client player stands at 450,500,336 (HM-329: 150 units south of
   the zombie, in a clear line from its eyes; from 600,650 the line is
   blocked at eye height), nearer to the zombie than the host's player: the host's zombie must walk at least 64 units towards the
   client's avatar; the client's puppet must stay within 8 units on average
   (24 at worst) of the host's path, playing the host's animation in at
   least 80% of the samples; the zombie must hit the avatar and the client
   player must lose health.
   HM-322 (P-8): the host's game first removes `bullseye_boards` (every
   zombie of `a2_pistol` hates it at rank 4, above any player, until the
   boards break). HM-329: the addon only wakes the zombie (out of the host's
   player's view it would sleep) and walks it nowhere: every
   hit must be its own AI's swipe on the client's stand-in (no scripted
   attack: `hlamp_wnpcinfo`'s `attacks` stays 0), and each must take 20
   from the client's player (`sk_zombie_dmg_one_slash`; `hlamp_whealth`'s
   `dmgs`, the last 16 hits' amounts).
   HM-53: while it walks, the client's player shoots its puppet's head: the
   puppet must be flinching at the bot's next look, and the shot must count
   as a head shot in both games, taking more than the body would.
   HM-66: once the hit is proven, the client's game turns on `god`, so the
   zombies of step 4 can't kill its player (it would come back next to the
   host's player, too far away to shoot them).
4. HM-53: the client's player kills that zombie with head shots, a second
   zombie (`check_zombie2`) with body shots and a headcrab
   (`check_headcrab`): each must take as many shots as one game's own
   values give (health and damage read from the game: 4, 6 and 3 at the
   default skill), every shot placed and applied on the part aimed at, each
   exactly one request; the client's copy stays padded, both games show the
   ragdoll and no puppet is left, and the client's ragdoll looks like the
   host's zombie (HM-52). The run prints how long after the killing shot
   the client's game showed each death (timed by the game).

**`--tied`** (HM-74; with `--world`, `--map a2_pistol`) checks a prop held
by its constraint swinging: the hazmat crate lid `8004_hazmat_crate_lid`,
on a hinge, which an enemy's puppet once shoved open in a client's game
only. Both players stand far off; every 250 ms both lids are read back
(`hlamp_winfo`). (1) The host's game knocks its lid open (`hlamp_wpush`,
as nobody): the client's must open the same way (within 2 degrees, as the
host's rest marked `TIED` in its state). (2) The client's game knocks its
lid shut, as nobody: it must go back to the host's, and the host's must not
move. (3) The client's player, moved next to it, swings its lid shut
(`hlamp_wpush ... player`): the client's app asks the host (a `Swing`
request, checked by reach like a claim), and the host's lid must follow.
The lid must stay tied in both games throughout. The same request from
where both players first stood is refused as out of reach and the client's
lid put back. Passed plain and with `--net bad --bots 2` (the client's lid
followed the host's open in about 1.7 s, was put back in about 1 s, and
the host's followed the client's player in about 1.4 s).

**`--glass`** (HM-69; with `--world`, `--map a2_hideout`) checks the
glass-smasher zombie. The host's game fires the map's own relay
(`logic_relay_start_glass_smash`, which a player looking at the window
fires), so its zombie begins its scripted action and a script event in it
breaks the window. Every 200 ms both games are read back: the host's
script and the client's puppet's animation (`hlamp_wnpcinfo`), and whether
each game's window broke (`hlamp_winfo`'s `shattered`). The client's puppet
must play the host's action, and the window must break in both games within
1.5 s of each other and be broken in the host's state. With `--shots DIR`
(quiet games need `HLAMP_QUIET_WINDOW=1`) both players stand 80 units in
front of the zombie, outside the window, and both games take a picture at
the same moment 1.2 s into the action: `glass-host.jpg` and
`glass-client.jpg` (keep `DIR` out of the repo).

**`--panes`** (HM-70; with `--world`, `--map a2_pistol`) checks windows
the client's player breaks. The client's player stands about 200 units
from a window both games have whole, with nothing solid in the way
(`hlamp_wpanespot`), and shoots it (`hlamp_wshootat`: no gun fires without
a headset and the game's damage doesn't break a window, so it counts as
the player's shot and sends the window `Hit`, as a bullet breaks it). Then
it takes the nearest unbreakable prop both games have at the same place,
stands by another window and throws the prop at it (`hlamp_wthrowat` at
1,500 units a second; up to four props). Each window must break in both
games within 3 s and be broken in the host's state; the report says how
each game told the break (`hlamp_winfo`'s `shatterby`).

**`--busy`** (HM-60; with `--world`, `--map a2_hideout`) checks the
act-busy zombie. Both players stand behind the glass smasher's window
(1190,1096,0, `god` on) and the host's game fires the window's relay; once
its action is over and it can't reach the players, the zombie walks to the
map's `Zombie_Bang_Fence` hint and pounds the fence. Every 200 ms both
games are read back (`hlamp_wnpcinfo`): the client's puppet must play the
host's loop within 1 s, and its eyes are compared with the host's zombie's
(each relative to its origin). Then the host's game turns the goal off
(`@actbusy_zombies Deactivate`): the puppet must play the host's exit and
go back to the animation codes when the host's ends.

**`--crabs`** (HM-94; with `--world`, `--map a2_headcrabs_tunnel`) checks
the classic (HM-323), armored, poison and fast headcrabs (`npc_headcrab`,
`npc_headcrab_armored`, `npc_headcrab_black`, `npc_headcrab_fast`). It runs on the map that holds
them, because made in `a2_pistol` they neither move nor animate (their
models and animgraphs aren't loaded there). For each kind in turn the
host's player stands at 1925,1705,-136 and the client's at 2425,1735,-139,
and the host's game makes one at 2250,1752,-127 (a line along the
corridor a headcrab walks; nearer its middle, rails and rubble stop one).
Then:
1. the client's game must draw it alike (puppet and copy, as `--enemies`);
2. it must go after the client's avatar (64 units at least from where it
   was made, at its farthest: HM-332, as a walking headcrab too near to
   leap backs off, up to about 310 units, and may end near its start;
   the host's player is `notarget` for the step, as a headcrab that backed
   off towards it went for it instead), with the
   client's puppet within 12 units of the host's path on average and 48 at
   worst, playing only that kind's own animations, walking or running among
   them, and its attack (watched up to 2 s after the hit). The puppet's
   sequence is read back from the client's game, and a name the model
   lacks would leave another sequence playing. The fast headcrab doesn't
   walk in this game, so the client's player waits within its reach
   (2320,1752,-135) and it isn't asked to move. Its leap often misses
   and it lands about 80 units past the player and stands there for good,
   as it does against the host's own player (HM-331, probe s188); after 8 s
   idle with no hit since its leap it is removed and made again, up to 5
   times in all, and the run says so. HM-332: so is a walking one, which
   can land on a ledge beside the client's player (2425,1774, 25 units up)
   and stand there, as by the host's own player (probe s192);
3. its hit must hurt the client's player. HM-323 (P-8): the scripted
   chase only walks it near (HM-332: to 120 units short of the avatar,
   and again only once it is beyond 320; the fast one 80 and 160); the
   leap is its own AI's, on the
   client's stand-in, so no scripted attack may be played and every hit
   must take the player's value from the client's player (10, or 25 for
   the poison headcrab). From its first hit the client's player is in
   `god` and the headcrab watched 10 s more; the run prints its leaps
   (attack codes begun in the host's game) and how many hit;
4. the client's shots (8 each, at its middle) must kill it in as many as
   its health over 8 gives, each shot one request, with a ragdoll in both
   games that looks alike. HM-333: the "ledge" is a pipe along the wall
   (crown about y 1768, z -101, x 2372 to 2452, probe s193), and a
   headcrab that leapt behind it can't be seen from the client's spot.
   Then the client's player first steps beside the pipe (y 1746, x
   clamped to 2380 to 2440) and shoots down behind it, and the run says
   so.

Last, the battery the map makes at load (`item_hlvr_prop_battery`) must
be in both games.

**`--manhacks`** (HM-95; with `--world`, `--map a2_drainage`) checks a
manhack (`npc_manhack`), on the low floor (z 114) where the map's first one
comes. The host's player stands at 3500,-3800,114 and is hidden from enemies
(`notarget`) for the step, since a manhack's own AI flies at a player it
sees however far; the client's player stands at 3700,-3600,114, and the
host's game makes a manhack in the air at 3800,-3480,170. Then:
1. the client's game must draw it (its copy asleep and bone merged onto
   the puppet) alike;
2. it must fly after the client's avatar (64 units at least from where it
   was made, on average 32 units or more above the floor), with the
   client's puppet within 12 units of the host's path on average and 48 at
   worst, height included, over at least 8 s, playing only
   `manhack_blade_spin`, and with the attack code once it reaches the
   avatar (HM-323: shown for a second after each of its own cuts);
3. its hit must hurt the client's player. HM-323 (P-8): one scripted
   flight, then its own AI for good (`hlamp_wnpcinfo`'s `own` says it was
   handed over); no scripted attack may be played, and every cut must
   take 15 from the client's player (`sk_manhack_melee_dmg`), who is in
   `god` from the first;
4. the client's shots (8 each) must kill it in as many as its health over 8
   gives (15: two), each shot one request; the client's puppet goes, and
   the client's game must break it into as many pieces (gibs and the camera
   ragdoll, counted by `hlamp_wnpcinfo`'s `pieces`) as the host's game
   broke its manhack into.

**`--grunts`** (HM-96; with `--world`, `--map a2_train_yard`) checks a
Combine grunt (`npc_combine_s`) in the yard by the map's
soldiers-versus-zombies fight. The host's player is hidden from enemies
(`notarget`) for the step. An enemy far from the host's player, out of its
sight, hardly thinks (a grunt made there never saw a zombie), so for the
fight the host's player stands near it, at 1700,131,10, and the client's
player at the map's start (1498,-1775,32, beyond the addon's chase range).
The host's game makes a grunt at 1900,131,10 and a zombie at 2250,200,10.
Then:
1. the client's game must draw the grunt (its copy asleep and bone merged
   onto the puppet) alike;
2. it must kill the zombie within 45 s in the host's game, with the attack
   (firing) code sent by the host and played by the client's puppet, its gun
   heard in the client's game (`hlamp_wnpcinfo`'s `fired`), and the zombie
   dead in the client's game too (puppet gone, ragdoll there);
3. the zombie's headcrab is killed (it would chase the avatar too), the
   host's player goes to 2250,200,10 and the client's to 1720,210,4 (the
   nearer one, checked from where the grunt stands): it must go after the
   client's avatar and shoot it, with the client's puppet within 12 units
   of the host's path on average and 48 at worst, playing only its kind's
   names, its firing heard there, and the shots must hurt the client's
   player (HM-113: god mode goes on for the client's player as soon as they
   do, as a grenade and the shots could kill it). HM-322 (P-8): with its
   own AI only. The host's game tells it where the client's stand-in is
   (`ent_fire check_grunt UpdateEnemyMemory hlamp_sin_<slot>`, as the maps'
   enemy finders do for the player: facing away after its fight it once
   never saw the silent stand-in in 40 s); it must never be sent by the
   scripted chase (`hlamp_wnpcinfo`'s `chase` stays `-`), and each bullet
   must take 7 or 12 from the client's player (its gun's value; blasts
   aside);
3b. (HM-113) once no grenade of its own is in the air, the client's player
   is put to 1000 health (HM-322: its bullets keep coming meanwhile) and
   the check waits up to 25 s (10 on later tries) for a grenade the grunt
   throws by itself; only if none comes does the host's game make it throw
   one at the client's avatar (`hlamp_wnpcthrow <id> <slot>`, said in the
   result; one made to throw with no target dropped at its feet). The
   grenade must be shared once let go (an id in both games), the client's
   copy must stay on the host's grenade's path (16 units on average, 64 at
   worst, over the 1.5 s before each sample, from when the copy starts
   playing the host's motion; how far behind it was is reported), it must
   come to rest within 120 units of the avatar's feet, explode in the host's
   game and be shown exploding in the client's game within 4 units of the
   host's place, and its blast must hurt the client's player exactly once
   (the game's own blast on the stand-in, HM-321). HM-322: a grenade that
   rolls into the rail's gutter 90 units off explodes without reaching the
   stand-in, so up to three grenades are taken; the first that hurts the
   client's player once passes, and the ones before are named;
3c. (HM-113) the host's game makes a second zombie at 2250,200,10 (HM-322:
   or at 1900,131,10, whichever is farther from the grunt, which now goes
   where its own AI takes it) and,
   1.5 s later, the grunt throw a grenade wherever its own AI throws it
   (`hlamp_wnpcthrow <id>`); the zombie is removed once the grenade is in
   the air (it could kill the grunt). The grenade must be shared, followed
   and shown exploding as in 3b;
4. the client's shots (8 each) must kill it in as many as its health (at
   the start of this step: a blast may have hurt it) over 8 gives (70:
   nine), each shot one request (HM-322: a grunt on its own AI takes cover;
   when shots keep meeting the world, the client's player steps out to 120
   units from it, on the side of its spot); the client's puppet goes and a ragdoll
   falls there; every item the host's grunt drops (a new `item_*` within
   160 units of where it died) must be in the client's game within 24
   units (HM-113: its grenade is shared once dropped).

**`--thrown`** (HM-56; with `--world`, `--map a2_pistol`) checks thrown
objects on enemies. The host's game makes a zombie (`check_thrown` at
450,650,336). The client's player takes the nearest unbreakable prop both
games have at the same place (`hlamp_wgrab`), stands at 600,650,336 and
throws it at the zombie's puppet (`hlamp_wthrowat`), first at 650 units a
second, then, if it lives, at 1000. Each throw must be noticed once on the
puppet in the client's game, with the damage one game deals at the speed it
struck (`hlamp_wnpcinfo`'s `thrown`). The host's zombie must lose exactly
that, or die, from one request. A killing throw must show the ragdoll and
no puppet in the client's game. A throw that misses is tried again (four
tries). Each throw's line names the host's zombie's hits
(`hlamp_wnpcinfo`'s `hurts`: time, health after, attacker, and `undone`
for a played-back prop's blow the host put back, HM-342). The run also
says how many props the client's game froze and put back meanwhile. Measured results are in `docs/research/enemies.md`
("Thrown objects (HM-56)").

**`--hits`** (HM-336, P-8 m3; with `--world`, `--map a2_train_yard`)
measures a client's attacks against the host's same attack, side by side
in the host's game, rather than against a formula from the addon's own
convars (RQ-33). It works in the yard strip HM-335 measured in (floor
about -14 at y 300; `docs/research/enemies.md`, "A client's attacks
against the host's (P-8 m3)"). The host's player stands at 1700,131,10
(near the soldier: a far enemy hardly thinks). For each kind of chapters 1
to 3 (zombie, Combine soldier, headcrab, armored, poison and fast
headcrabs, manhack; barnacles stay each game's own until m4) the host's
game makes two with their health padded and every hit's amount kept
(`hlamp_whold ... neutral`: held at their place every tick and neutral to
the players, soldiers and stand-ins, so they neither move nor swing; a
manhack, which a held place doesn't keep (s196; s212: its body flew 830
off while its origin read still), is `free`: padded and neutral, not
held, made 40 above the floor, and it hovers where it drifts to, a few
hundred units east): the host's twin at 1900,300 facing -x, the client's
at 2500,300 facing the client's player, who stands at 2800,300. The
addon's scripted chase is off for the step (`hlamp_sinchase 0`, back on
after it), and a held or free twin is never sent or woken (HM-341: one
flight to the client's stand-in gave a manhack an enemy). Then:
1. **shots:** the client's player shoots its twin's puppet three times at
   each part (`hlamp_wshoot`: head and body for the zombie and the
   soldier, the middle for the rest), each placed on that part in its game
   and applied by the host as a client's shot; a shot placed on another
   part is left out;
2. **a drum:** the host's game makes two traffic drums (`hlamp_whitprop`,
   mass 25). At 620 and then 1250 units a second, from 120 units on the +x
   side and 16 above the twin's middle (`hlamp_wthrowat ... 1 0 16`), the
   host's game throws one at its twin (the game's own physics; its speed
   where it struck read by `hlamp_whitfly`) and the client's player the
   other at its twin's puppet (its game notices the strike, with its
   speed, and asks the host); each side tries five times (HM-372; three before) when its throw
   doesn't strike (the host's: the drum didn't meet the twin first, or
   a free twin's middle didn't come near; the client's: the puppet
   noticed no strike, or its drum didn't meet it first). What each twin took in the 2 s after is summed.
   The host's drum strikes three times at each speed (HM-338: the game's
   physics damage isn't a function of speed alone, so one throw of 1250
   took 100 and the next 500 from a zombie), each tried again when it
   missed, up to fifteen throws (five when none strikes); a host's drum read
   faster than 1.5 times its throw jumped and isn't counted as a strike.
   HM-343: each drum is set again from where its target is when it is let
   go (a hovering manhack moved in the tenth of a second before). A free
   twin (a manhack, made with `physdamagescale` 1 as the maps make theirs)
   is struck when the host's drum's middle came within 32 of the twin's in
   flight (`hlamp_whitfly <drum> <twin>`'s `near`; a jump after that is
   the drum thrown off the manhack and still counts), and each side has
   six throws, not three. HM-372: each drum is stood upright and aimed no
   lower than where its lowest point clears the floor under the twin by 3
   (aimed at a small headcrab's middle it met the floor first, and the
   bounce was read as the strike), and each game follows its own drum
   (`hlamp_whitfly`, on the client too): the speed is read where it first
   met something, and a throw counts only when that was the twin (`first
   met enemy`); one that met the floor, the floor and the twin at once,
   or something else first is thrown again (`not counted, it met floor
   first`). Each try's note says what it met, the point's raise and the
   drum's lowest point over the floor then;
3. **a frag grenade:** each game makes one 40 units from where its twin
   is then (HM-341: a free one has moved), on the -x side and on the
   floor, and pulls its pin 2 s later, once it has settled, with a 0.5 s
   fuse (`hlamp_whitnade`, `ArmGrenade 0.5`: on the game's 6.9 s the
   flying handle rolled the client's by a rail, s208, s209); in the
   client's game it is the client's own grenade, one only its game has (as
   from the backpack), so when it goes off there its game asks the host for
   its blast and the host's game sets off its own grenade there (HM-339).
   What each twin took in 5 s is summed; a twin more than 175 (the blast's
   reach) from its grenade isn't measured, and the client's isn't unless
   its grenade exploded once in each game (`hlamp_wblasts`: one sent by
   the client's game, one blast made by the host's). HM-343: each twin's
   own grenade's hits are told apart in the host's game, and its distance
   is read from where it was the tick before that grenade's first hit
   (`hlamp_wholdinfo`'s `atnade` and `atmade`), not when it was laid; the
   free manhacks drift together, so their grenades go one after the other,
   the client's laid once the host's has gone. HM-345: a free twin's
   grenades go one at a time, each laid on the floor found by a trace down
   from beside the manhack (`hlamp_wfloor`; laid at the yard's height, one
   fell under the floor to z -1183), each grenade's first hit forgotten
   before the next (`hlamp_whold <id> reblast`): the host's until three
   reached its twin, the client's until one did (at most five a side; one
   that went off past the blast's reach or took nothing is dropped and
   laid again). Each host grenade is moved to the client's distance, and
   the client's is equal when it is within 3 of any of them
   (`host 42.7 or 42.8 or 42.6`);
4. **the game's own bullet:** the client's twin goes (the client's game's
   ragdoll and any puppet left of it are removed there, `ent_fire`: the
   next kind's shots and drums met them) and the client's player moves to
   the map's start (1498,-1775,32). A Combine soldier made at 1500,300
   (for a free twin, HM-345: 300 units from where it hovers then, on the
   floor there and facing it, and made again on its next side, -x, +y, -y,
   +x, from where it is then, every 10 s while none of its bullets took
   health; HM-341: at 1500 one fired 30 s and nothing came, and 400 short
   on the -x side alone fired nothing in two runs of three) (held, made to hate the host's twin by name, `hlamp_whate`, and told
   where it is, `UpdateEnemyMemory`, again every 10 s while nothing came)
   fires at the host's twin for up to 30 s (60 for a kind with a head;
   less once it has 3 body hits and, for a kind with a head, 2 head hits).
   No gun fires without VR and a script's damage is never scaled by part
   (HM-335), so the soldier's bullet is the host's reference: its most
   common amount is its gun's on the body, larger ones up to twice that
   met the head, and the host's value for the pistol's 8 is 8 times each
   part's amount over the gun's (no bullet that took health from a held
   twin: 0, said as unseen whether it fired; from a free one: not
   measured).

One line per kind and attack, `hits: <kind> <attack>: host <n>, client
<n>: equal|differ|not measured (why); how each was made`. A shot is equal
within one bullet's rounding (8 over the gun's amount, as the game keeps
the fraction between hits); a grenade within 5 (HM-339: each grenade
lies where it rolled when its handle flew off, so two laid alike go off a
few units apart; HM-335's grenades fit their formula within 3), and a drum must
match one of the host's three strikes exactly (`host 5 or 10 or 5`). The
step fails, listing the lines that aren't equal, while any differs or
couldn't be measured: HM-335 found gaps (the soldier's head, the armored
headcrab's shell, the small kinds' drums, every client grenade) that
HM-337 to HM-339 address. It takes about 12 minutes in all;
`--hits-only npc_zombie,npc_manhack` (classes, comma-separated; it turns
`--hits` on) measures only those kinds. Results, and what varies from run
to run (drums), are in `docs/research/enemies.md`, "The side-by-side check
(HM-336)".

**`--shove 1|0|auto`** (HM-62; with `--world`, `--map a2_pistol`) measures
how much a client's puppets disturb props. It sets the client's puppets'
collision (`hlamp_wpupsolid`: `1` solid, as played; `0` off; `auto` on only
while the client's player is within 150 units or points at the puppet).
The client's player waits at 600,650,336; the host's game sets six props in
the way from 450,650,336 and beside that player (`hlamp_wplace`), and both
games must show them at the same places. Then the host's game makes a
zombie (`check_shove`) that walks through them to the player and stays 5
seconds. The run says how many props the host's zombie moved, and what the
client's game did besides (`hlamp_wprops`): props frozen (and of them, next
to its player with a puppet touching), put back, taken as its player's
push, requests and desync repairs, and which props were ever more than 8
units from the host's place. It fails only when it can't be set up.
Results are in `docs/research/enemies.md` ("Puppets and props (HM-62)").

`--shots DIR` (HM-52, with `--enemies`; in watch mode, or quiet with
`HLAMP_QUIET_WINDOW=1` set, HM-65: otherwise a quiet game draws into a
64 x 36 window, HM-269, too small for a picture worth looking at) then puts each
game's player in front of up to three of the host's living enemies and has
each game take a picture (`jpeg_screenshot`), saved in `DIR` as `<id>-host.jpg` and
`<id>-client.jpg` for comparing side by side. Pictures can show personal
things: keep `DIR` out of the repo (for example under `.board/tmp/`).

Measured results (plain and `--net bad`) are in `docs/research/enemies.md`
("As built (HM-32)", "Looks and exact animation (HM-52)" and "Shots
(HM-53)").

**`--levels`** (HM-34; with `--world`, on `a2_quarantine_entrance`) adds,
after every other step (it takes both games to another map):

1. The client player takes 11 damage (`hlamp_whurt 11 0`), so the two
   players' health differ.
2. The host player is put into the level change `to_tunnels` (`setpos`):
   both games must end in `a2_pistol` with the addon running and the world
   shared in a new map generation, each player with the health it had, the
   client player within 64 units of the host player (it followed from the
   same place), and each game drawing the other player where it stands.
   HM-46: once the host's game has loaded and listed `a2_pistol` it must be
   held still until the client's game has loaded: a test enemy is made
   beside the host player (`hlamp_testnpc`), and every second while held
   the host's game time and the enemy must stand still (`hlamp_time`: at
   most one frame, and 1/500 of the time held, since the game takes
   `host_timescale 0` as 0.001; the enemy within 4 units); both games must
   be let go within a second of each other, and game time must go on
   afterwards. `--slow-client SECS` makes the client's game start following
   SECS later, a slow loader.
3. The host player stands at 450,650,336 and the client player at
   600,650,336; the host's game autosaves (`ent_fire @autosave Save`): the
   host's checkpoint must change and the client player must be moved to
   within 16 units of the host player.
4. The client player is killed (`hlamp_whurt 500 0`): it must come back
   within 16 units of the checkpoint with 100 health, neither game may load
   a map (`has joined the game`), both map generations must stay, and up to
   12 doors and props in the client's game must be as they were (state, and
   place within 16 units: resting props still settle a little).

**The second game starts early** (HM-57; the default since HM-213): right
after the host's, so it boots while the host's game loads and waits at its
main menu until its app joins and loads the host's map, as a player's game
often does when they join a friend. `--after-load` keeps the old order (the
second game starts once the host's game runs the addon in its map), and
`--late` always does, since its host plays alone first; `--early` is still
taken and does nothing. With `--world` the client must still match every
shared entity: such a game runs the addon before the map's `logic_auto`
entities fire, so the addon's list waits for the first second of game time
(`pair --world --map a2_quarantine_entrance --early`: 526 of 526 matched;
515 before the fix). HM-213 measured it again before making it the default
(release build, quiet): `pair --world --map a2_quarantine_entrance` matched
553 of 553 either way, loading the map in 46.0 s instead of 51.8 s (the whole
check 62.2 s instead of 68.1 s), and `chapter --route
crates/bot/routes/elevator.route` passed.

**`--late`** (HM-35; on `a2_pistol`) joins late: before the second game
starts, the host's game plays alone. Its player walks into a `trigger_once`
(one-shot logic), a door is opened (`hlamp_wdo <id> fire OnOpen`), the
crank wheel is turned all the way and done (`hlamp_wturn`, `hlamp_wtest`),
a prop is knocked to a new rest (`hlamp_wpush`), a breakable is broken
(`hlamp_wbreak`), an enemy is killed (`hlamp_wdo <id> damage 10000`), a
zombie is made (`hlamp_wnpcspawn`) and (HM-55) the zombie leaning on the
pillar begins its scripted action, which loops. Then the second game starts and joins.
Once its world is ready, every shared entity of the host's list and every
entity the host made is asked for in both games (`hlamp_winfo`, as many to a
command line as fit) and must be the same: there or gone, a door's state and
place, a button's presses, a puzzle's state and turn, a prop's place (the
knocked one within 0.1 units of the host's; HM-376: a failure names how far
each game's is from the host's rest), others within 1), and the
flags the client has from the host; every living enemy must be drawn by a
puppet where the host's stands, wearing its look (HM-65: material group,
body parts and clothing, as in step 1b of `--enemies`), and every dead one
gone; the roller door the
wheel opens must be at the same height; and (HM-55) the leaning zombie's
puppet must play the host's looping action (past its entry), facing within
10 degrees of the host's. Classes a client removes at load
(rule 4: autosaves, makers, templates) are not compared. A prop still held
by a constraint in both games (a nailed board, a hanging padlock; `tied=1`
in `WINFO`) has no slack of its own (HM-109; it had 8 from HM-44 to
HM-104): once the host's is at its rest (within 0.1 units or degrees),
the client's copy must be at that rest within 0.1 too, as both games keep
it (HM-104); moving, it is compared as any moving prop (1, or at the
client's playback time). An entity the client's own game removed after it joined (local
drift its app logged, not the snapshot's doing) fails the check (HM-44: the
nailed boards by the train used to fall in the client's game by
themselves). Then (HM-44) the client's copy of the nailed board `5822` is
given places 0.2 units off (`hlamp_wown` with a host's rest for its nail,
`hlamp_wpark` for the board, as a snapshot or the desync repair would):
board, nails and `5822_relay_removed_board` must still be there 3 s later,
none of them frozen, since a frozen nail let go can break the board's
constraints. Then (HM-79) its other nail is repaired to a place 40 units
above where it hangs (`hlamp_wpark` with no `tied` and the host's prop not
`LOOSE`, as when a client's copy was knocked off): board and nails must
still be held by their constraints and the relay there 3 s later, since
only the host's `LOOSE` breaks a copy loose. Then (HM-63) the random break-or-fall pick: the client's game
must have no `5823_relay_break_or_fall` (the host's has), and three board
groups are hurt with `hlamp_wdamage`: `5823` in the client's game by the
world (as a puppet's shove: nothing may pick, it hangs in both), `5824` in
the host's game, and `5825` by the client's player (a shot: the client asks,
the host's game picks). 8 s later each must be the same in both games:
hanging, gone, or fallen (no constraint left) and resting within 16 units.
Random pickers a client's addon removed at load (`stripped=1` in `WINFO`)
are not compared, like the classes above.

**`--desync`** (HM-40; with `--world`, on a map with doors and props such
as `a2_quarantine_entrance`) checks the desync repair. A prop is knocked to
a rest in the host's game (`hlamp_wpush`), so the host's world says where it
rests. Then, in the client's game and behind the sync's back
(`hlamp_wdesync`: the addon reports nothing and puts nothing back by
itself), a shut door is opened, that prop is moved 40 units, another prop is
removed and a headcrab is made. The door is given 2.5 s to start opening (a
physics door, `prop_door_rotating_physics`, can take over a second); one that
doesn't is named and passed over for the next shut door, up to 12 (HM-71).
Within 5 s of the prop changes the client's game must be back:
the door shut as in the host's game, the prop within 1 unit of the host's
rest, the removed prop made again, the headcrab removed, each counted in the
client app's repairs; after 5 s more the client's copy of the host's world
must equal the host's (no state left missing).

### Chapter runs (`chapter`)

**`hlamp-bot chapter`** (HM-36) is the chapter run: two games and two bots
(four players) driven through a whole chapter from a route file, with the
shared worlds compared after every step. It starts the games as `pair`
does (in the remembered mode, `--world` on, 2 bots by default) in the
route's first map, then plays the route
(`crates/bot/routes/chapter2.route`, or `--route FILE`; the format is at
the top of `crates/bot/src/route.rs`): `go X Y Z` puts both players there with
`setpos` (the bots play around the host's player), and what a player
without VR can't do is done by console in the game named: `fire` (an
`ent_fire`, such as opening a door), `solve` (a hack, the console, a wire
path, a wheel all the way: HM-33's steps, the player put next to it first),
`press` (a button), `cmd`, `wait`, `change MAP X Y Z [TRIGGER]` (the
host's player into a level change; both games must load the map and share
its world again), and `load MAP` (HM-90: a map the host's own map logic
loads with a `map` command, set off earlier in the step, say by a `fire`;
the run waits for both games as for `change`).
`output host|client NAME OUTPUT` (HM-93) is a hand's doing no console
input stands in for: that game's player sets off the output of the shared
entities of that name (`hlamp_wout`), such as the gravity-glove training's
`OnComplete` or a hands-up listener's `OnHandsUp`. The host's game fires
it with its player as the activator (an entity that isn't shared can be
named for the host's player); a client's asks the host as its player's
doing does, the host's game runs it for that player's stand-in, and the
step waits until the host took or refused it (a refusal is one of the
step's differences). `crates/bot/routes/training.route` has the client's
player finish `a1_intro_world_2`'s training: the host applies the request,
its `pistol_give_relay` runs (Russell's scene starts in both games, the
pistol he hands over is made and shared), and both games agree, plain and
with `--net bad`.
`shoot host|client NAME [head|chest|center] [DAMAGE]` (HM-102) is a fight:
that game's player shoots the living shared enemies of that name (`*`
matches any run of letters) until each is dead, at that part (`center` by
default) for that much damage a shot (25 by default). A client's shot is
`hlamp_wshoot` (HM-53: a gun's ray from its player's eyes on the enemy's
puppet; the host's game applies it, and the run waits until it did, so the
client's player can fight although the route can't know the enemy's shared
id); the host's player's is `hlamp_wdamage ID DAMAGE player` in its own
game. Before each shot the player is put next to the enemy when it is more
than 200 units away (the enemy walks, and a player it killed comes back at
the checkpoint); an enemy still alive after 40 shots, or after 30 misses in a
row (a wall or another enemy in the way), is one of the step's differences.
`on NAME 0|1` (HM-92) checks, once the step settles, that the shared
entities of that name are on or off in both games (`on` in
`hlamp_winfo`: a Combine fence, a wire path).
`crates/bot/routes/fences.route` (HM-92) turns `a2_train_yard`'s Combine
fences by their relays: off in both games, back on in the host's game
only (the client's follows the host's state), off by the client's own
logic only (put back on), and off behind the sync's back with
`hlamp_wdesync NAME off` (the desync repair puts it back); every fence the
same in both games after each step, and on or off as `on` says.
`crates/bot/routes/grunts.route` (HM-96) runs `a2_train_yard`'s own
soldiers-versus-zombies fight from the host's map logic alone (the relay
that makes it, then the train's leaving, which lets the grunts' bullets
hurt the zombie): the two grunts and the zombie alike in both games after
each step, the zombie dead in both.
`crates/bot/routes/intro-load.route` (HM-90) is chapter 1's first map's end:
`fire host relay_stun_player Trigger` and `load a1_intro_world_2`.
`crates/bot/routes/chapter1.route` (HM-86) is chapter 1 in 42 steps, from
`a1_intro_world`'s opening through the refuge, the elevator, the streets and
the Combine stop, the `map` load into `a1_intro_world_2`, and from the van
crash through Russell's lab, the gravity-glove training and the pistol to
the level change into `a2_quarantine_entrance`: handles, doors, hands up,
the headset and the pistol by `solve`, `fire`, `output` and `hlamp_wtake`
(seeds 101 and 102, at real time: `speed real`; `docs/research/campaign.md`,
chapter 1, has what the route stands in for). Chapter 2's route has 43 steps: the paths through
`a2_quarantine_entrance`, `a2_pistol` and `a2_hideout`, mostly the maps' own
`trigger_once` and `trigger_autosave` volumes in the order a player meets
them (checkpoints move everyone), the doors, hacks, wire puzzle, console,
locker, wheels and winch panel, four fights in `a2_pistol` (HM-102: the
client's player shoots the bench zombie by the first train cars with
`shoot client`; HM-87: the host's player kills two zombies and a headcrab
with `cmd host hlamp_wdamage NAME 500 player`, as a shot of its own, and the
client's game must show them dead), and every level change out to `a2_headcrabs_tunnel`, the next
chapter's first map.
`crates/bot/routes/chapter3.route` (HM-88) is chapter 3 in 41 steps, from
`a2_headcrabs_tunnel` through `a2_drainage` and `a2_train_yard` to the level
change into `a3_station_street`: two wire puzzles, the lift and the
shotgun-bar wheel, the shotgun's pickup (`hlamp_wtake`), door hacks, two
crank wheels made by their sockets' relays, the train yard's soldier fight,
the console and the hacks by the exit (seeds 301 and 302;
`docs/research/campaign.md`, chapter 3, has what the route stands in for).

After each step it lets the games settle, then checks: both games in the
route's map with the same map generation, each game drawing the other three
players where they are, and every shared entity the same in both (the
`--late` comparison: there or gone, doors, presses, puzzles, prop places,
the flags the client has, every living enemy drawn by a puppet where the
host's stands); what differs is looked at again twice, 3 s apart, before it
counts, and up to three times more while a prop that differs hasn't settled
in the host's game yet (it stands away from its last rest there: moved again
just before the look, so its new rest hasn't reached the client; HM-50).
A place that differs is printed with both games' positions and angles
(HM-122: a door differs by its turn alone).
A prop the client's game is playing back from the host's samples (HM-76: a
prop still moving in the host's game, afloat say) is compared with the
host's place at the client's playback time, 100 ms behind, not with the
host's newest: the host's app keeps the samples it sent (by its clock), the
client's app the places it wrote into its game (by playback time), and the
client's game shows the last place written before it was asked. A copy that
shows no such place (its own physics moved it) is compared as at rest. The
step line counts these ("N moving props at the client's playback time").
A prop held by a constraint is compared the same way when it is moving in
the host's game (HM-107: `a1_intro_world_2`'s carousel turns for minutes,
and the host now sends its motion), with no slack of its own (HM-109): 1
unit or degree while it moves, and 0.1 once it is at its rest in the
host's game, which both games set exactly (HM-104).
A prop an enemy holds in both games (`carried=1` in `hlamp_winfo`, HM-77:
the leaning zombie's bottle in `a2_headcrabs_tunnel`) moves with the
host's enemy's hand as the enemy idles; HM-105: the host sends that motion
like any moving prop's and the client's copy, in the puppet's hand, plays
it back, so it is compared like any other prop (1 unit or degree, or at the
client's playback time), with no slack of its own.
`crates/bot/routes/hideout-water.route` (HM-76) starts in `a2_hideout`,
knocks the kitchen props into the water in the host's game
(`hlamp_wpush @x,y,z`, the prop nearest a point) and compares them while
they float. `crates/bot/routes/hideout-fall.route` (HM-75) sets the
headcrab tease debris under `a2_hideout`'s floor in the host's game
(`hlamp_wplace @x,y,z`), once deep in the void and once just under the
floor so it falls a while: the host's game must put it back where it
rested (`WFELL` in its log) and both games show it there at the next look
(seed 507341: every step the same).
`crates/bot/routes/pistol-zombies.route` (HM-101) starts in `a2_pistol`
and keeps both players by the zombies at the first train cars and in the
crafting room for about a minute and a half, so the zombies knock the
client's player down several times: the client's game must leave every
copy of a resting prop where the host's rests (P-1, physics rule 4). With
the old 72-unit rule it failed at seed 201 (a prop 28 units apart on the
first train car); since HM-101 it passes plain and at seeds 201 and 202.
`crates/bot/routes/citizens.route` (HM-97) walks `a1_intro_world`'s
courtyard and alley after the opening, past the triggers that make the
citizens and start their scenes (seeds 971 and 972; it runs at real time, `speed real`).
Citizens are shared as passive puppets since HM-97, so after each step each
living one is compared as an enemy is: alive in the host's game and drawn by
a puppet where the host's stands, wearing the host's look.
Each step prints one line: what it did, how many entities were
compared and how many differ, the client's repairs during the step (drift
put back and states restored, HM-41), the desync repair's work (HM-40:
found, repaired, made again, and entities the client's game made by itself
that were removed, with the repaired ones named) and the requests the host
applied or refused. Entities the client's own game removed (local drift its
app logged) are listed apart, and at the end every entity the desync repair
put back and everything the client's game made by itself are grouped by
class and name too, so a group like HM-44's boards shows up by itself.
After a step's line comes "the client's own prop moves" (HM-101): each
prop the client's game moved by itself without owning it, with the cause
it decided and what it did (`by=touch claim`, `by=hurt frozen`,
`by=wait back`: the addon's `WSTIR` lines, P-1 physics rule 4); a step
that differed keeps the same list in its results file (`client_moves`), so
one failing run names the path that moved a copy. A
difference doesn't stop the run; it ends with a summary and PASS only if no
step had one, or "PASS except known differences HM-a, HM-b" if every one
was known (below). HM-119: every entity stuck in the client's game (its ERROR
line) is a difference of the step it first appears in, and `pair --world`
fails the check it appears in; each shared `prop_animinteractable`'s turn
(`prog` in `WINFO`) is compared, more than 10 thousandths apart or one game
giving none is a difference. The run still compares the games directly (`hlamp_winfo`)
rather than trusting the digests, which it checks. Takes `pair`'s `--bots`,
`--setpos`, `--game-dir`, `--addon`, `--port`, `--show`, `--quiet`,
`--keep-addon`, `--net`, `--fast`, `--real-time` (HM-54: at the default
`--fast 4` the run takes about 5.5 minutes instead of 9.5 to 12) and
`--after-load` (HM-213: the second game starts right after the host's by
default), and `--from STEP` (below: the route from a later step on) and
`--no-tracks` (HM-263: no whole-world track compare; "The whole-world
compare", "In the chapter runs").

**The apps' log goes to a file** (HM-218). `pair` and `chapter` write every
line the two hlamp apps log (`[host app ...]`, `[client app ...]`: story
cues, desync repairs, joins; a chapter's run made about 5,000 of them) to
`target/hlamp-bot/pair-apps.log` or `chapter-apps.log`, or to the file
`--app-log FILE` names, one line each as it comes. The console keeps
hlamp-bot's own lines (setup, each step and what differed, the summary) and
the verdict, and names the log file at the start and just before the
verdict. `--verbose` prints the apps' log on the console too, as before
HM-218. If the file can't be written, the log is printed on the console
instead and the run goes on.

**Known differences** (HM-215). A difference that already has an open
ticket shouldn't make every later run of its route just say FAIL, so
`crates/bot/routes/known.txt` lists them, one per line:
`ROUTE | STEP | TEXT | TICKET | WHAT` (the route's file name; the step's
name from the route, or `*` for any step; a piece of the difference line,
such as an entity's class and name; the open ticket, `HM-n`; what differs).
The run still compares everything and prints every difference, each
labelled `differs (known (HM-n))` or `differs (new)`, and the verdict tells
the cases apart: `PASS` (exit code 0); `PASS except known differences HM-a,
HM-b` when every difference was known (exit code 3); FAIL when any was new
(exit code 1, its reason starting "new differences: N new, M known"). The
FAIL reason (HM-218) gives counts only: how many differences were new and
known, in how many steps, and per step how many (the first eight steps
named, then "and N more"). It doesn't repeat the chapter summary or the
differences: each is printed once as its step ends, the summary once before
the verdict, and `runs` keeps them all in its results file. A
known entry that no difference of the run matched is named at the end
("known differences not seen in this run"), so the list can't hide a fixed
or changed difference or go stale; take a line out when its ticket is done
(the bot can't read the board, so a done ticket shows only as its line
going unmatched). A broken line is refused with its line number before any
game starts. Add a line only for a difference an open ticket tracks, with
TEXT narrow enough to match that difference alone. A difference no ticket
tracks yet (one a project's baseline records, say) isn't left only in a
doc: it's filed on the board as a suggestion, and the doc names that
suggestion beside it (HM-230); its line goes in here once it's a ticket.

What it measured (HM-36, release build, four runs, two games and two bots):
every run reached the end of the route, with three level changes (30, 36
and 43 s) and 490 to 1,117 shared entities compared after each step, in 9 to
13 minutes. `a2_quarantine_entrance` had no difference in any run: the
yard and track checkpoints, three doors, the toner port's hack and its 7 wire
paths, the console's hack, the console and the locker each the same in both
games. What the runs found, each now a ticket: the crank wheels a template
makes after a level change aren't shared as puzzles, so the roller door in
`a2_hideout` opened in the host's game only (HM-47); the client's own game
removes `a2_hideout`'s `trigger_mural_far` and cardboard cage and
`a2_pistol`'s ammo crate (HM-48, which stops all three: `docs/research/chapter.md`, "Looks, crates and the cardboard cage") besides HM-44's boards (HM-72 makes it a rule for everything whose damage or break drives map logic, after the train door's rebar: `docs/research/chapter.md`, "Damage and constraint breaks"); once, the client's
sleeping copy of a zombie was killed by its own world (HM-49); under `--net
bad`, a spawned trigger the host's game had fired stayed in the client's,
and props by the train cars rested a few units apart (HM-50: the host's
addon now reports an entity it made that went before its id came back from
the app, which nothing reported before; the props' rests reached the
client, but a leaning prop that creeps in the host's game is re-rested
every second or two and a client's copy, let go at each rest, tipped its
own way: such a copy is now kept parked, and the run looks again while a
prop is still settling in the host's game; props still held by a
constraint had their own tolerance from HM-44 to HM-109). In
`a2_headcrabs_tunnel` (the next chapter) an oil drum and a zombie's bottle
differ on arrival. Under `--net bad` a prop by `a2_pistol`'s start that
nobody moved stood 2 to 2.4 units off in the client's game from the level
change on (HM-73): props nobody moved had no rest, so nothing compared or
put them back. Since HM-73 each `prop_physics` rests at the host's
load-time place from the start (the app's log says "N physics props rest
where they are"); in four runs after it (seeds 520135 twice, 507341 and
762588) that prop never differed, every map's arrival step in chapter 2
had no difference, the oil drum no longer differs, and the desync repair
put 7 to 27 props back during a run. What still differs: the zombie's
bottle in `a2_headcrabs_tunnel`, a hinged locker door in `a2_pistol` once
(HM-74's kind), and, in three runs, props in `a2_hideout` knocked into
the water by the players' path, which float on and are compared mid-drift
(HM-76: the client's copies followed the host's samples all along; the run
now compares them at the client's playback time, and in three runs after
it, seeds 520135, 507341 and 286996, no `a2_hideout` step differed and the
floating props were within 0.83; the water route, seed 214071, passed with
every step's props within 0.62, though a first look caught the tumbling
prop's copy up to 25 degrees behind for a moment, positions within 0.4). Two of the first runs' differences were the run's own:
a level change fired from the middle of a trigger in the air (the players
fell out of the next map), and a button's `count` read from the host's game,
which keeps none.

### The whole-world compare (`tracks.rs`)

P-7 (HM-262) adds a compare over time of everything a player could see,
not only the shared entities after a step settles. The addon's recorder
(`hlamp_wtrack`, HM-261, [The addon](../../addon/README.md), "The
whole-world track recorder") prints both games' `TRK*` lines during a step;
`crates/bot/src/tracks.rs` reads them and reports each difference. Every
chapter run does it in every step (HM-263, "In the chapter runs" below),
next to the settled compare above, which stays as it was.

- **Reading** (`parse_game`): each line comes with when the bot received
  it. A game's times are moved onto the bot's clock by the least (arrival
  minus game time) over its lines, the fastest line, so the client's map
  loading later doesn't matter. Lines it can't read are counted, not
  dropped quietly.
- **Matching** (`compare`): by class and name (without the client's
  `_hlampcue`), map and run-time entities apart, first by place at first
  sight within 16 units, then in the order each game saw them. One left
  over in one game is an `exists` difference, with when it was there.
- **Stand-ins** (HM-270, `stand_ins`): the client's game is compared as
  its player sees it. Its copy of a shared actor (an enemy, a citizen,
  `npc_furniture`, `generic_actor`) is hidden at alpha 0 while a puppet
  (`hlamp_pup_<id>`, the copy's shared id) draws it, so while the puppet
  exists the copy's track is the puppet's (place, attachment, angles,
  sequence, cycle, alpha), under the copy's key, and anything parented to
  the puppet counts as parented to the copy; before the puppet is made or
  after it goes, the copy's own track counts, so a copy hidden with no
  puppet still shows as hidden. An actor whose host track reads one
  sequence at cycle 0 the whole recording (what a script reads of an
  animation-graph actor: a citizen reads `idle_subtle` in a scene or
  walking, [enemies](../research/enemies.md)) is compared with its puppet
  by place, attachment and angles only; one whose cycle moves (a strider,
  a helicopter) by its sequence too. The client's ragdoll of a dead enemy
  (`hlamp_rag_<id>`) takes the enemy's name, or, when the recording never
  saw the enemy, the name of the host's run-time ragdoll nearest it within
  64 units at first sight. What is left unmatched on two matched parents,
  of one class, named in one game and unnamed in the other, is paired in
  the order each game saw it: the clothes a citizen's puppet wears are
  the addon's own unnamed `prop_dynamic`s, the host's citizen's are named
  (`shoes_standard`, `lower_standard`, ...).
- **Times:** an entity the host shares (its lines carry an `id`) is
  compared with the client's game 100 ms later (`DELAY_MS`, HM-76); one
  each game runs alone at the same time. The other game is looked at
  0.05 s either side (`SLACK`), and a moving entity's track is drawn
  as a line between its samples, so a track a fifth of a second behind
  still shows.
- **Fields**, every 0.1 s while both games recorded: `exists`, `visible`
  (alpha 0 in one game), `alpha`, `place` (origin) and `attachment`
  (attachment 1 in the world, what moves for a flyby), both more than 8
  units apart, `angles` (more than 5 degrees), `parent` (the host's
  parent's key matched to the client's), `sequence`, `cycle` (more than a
  tenth of a loop apart, same sequence) and `playback` (the cycle moving
  in one game and not the other). A difference counts only when it lasts
  at least 0.5 s, so one sample's jitter doesn't show. Each tolerance is a
  named constant with why it has that value.
- **A difference line:** `track place: func_tracktrain train [host
  KEY | client KEY]: host (x,y,z), client (x,y,z) (20 apart); for 3.0 s
  between 1.0 s and 4.0 s (1 span)`, times from the host's recording
  start, values at the worst moment. Lines go through `known.txt` like the
  others.
- **What is meant to differ:** `crates/bot/routes/expected.txt`, one rule
  per line, `WHAT | FIELDS | REASON` (`class:PATTERN`, `name:PATTERN`, or
  both split by a space, which must both match (HM-270), with `*`, and `_`
  for no name; `*` or a comma list of the fields above; why). A broken
  line, or a pattern of only `*`, is refused with its line number. No rule
  may cover the tester's three examples: a test lists their entities
  (`no_repo_rule_covers_the_examples`). A covered
  difference isn't reported as one, but every rule is printed after the
  summary with how many differences and entities it covered, so a run
  shows what it didn't compare. A bug goes in `known.txt` with its
  ticket, never here.

`cargo test -p hlamp-bot tracks` runs it on made-up tracks: identical
tracks pass; a different path to the same end, a train 20 units behind
for 3 s, a sequence in one game only, playback stopped in one game, an
entity hidden or missing in one game are caught; one sample of jitter
isn't; a shared entity is compared at the client's playback time; rules
cover what they name and are counted. Since HM-270 also: a hidden copy is
compared through its puppet (a puppet left behind is caught, a copy with
no puppet yet shows as hidden), a graph actor's still read isn't compared
with its puppet's animation while a moving one is, the client's ragdoll
takes its enemy's name, a rule naming class and name covers only both,
and no rule in `expected.txt` covers the examples.

#### In the chapter runs

Since HM-263 every chapter step (in `chapter`, `runs` and `--from`)
records and compares the whole world over time, beside the settled
compare, which is unchanged:

- **When it records:** `hlamp_wtrack start 5 sN` goes to both games as the
  step starts (after the games are sped up), and again in the new map once
  a level change or `load` is done and the games are sped up again; `stop`
  goes after the step's settling, before the settled compare. The bot waits
  up to 3 s for both `TRKSTOP` lines (`TRACK_STOP_WAIT`), then compares.
  The `TRK*` lines go to their own log in the bot, never to the replies the
  rest of the run reads, and the log is cleared as each step starts.
- **Map by map:** a step with a level change has a recording per map in
  each game; each is compared with the other game's recording of the same
  map (`compare_step`). A map one game recorded and the other didn't is a
  difference ("the host's game recorded MAP and the client's game didn't").
- **Game seconds:** a sped-up step (`--fast 4`, the default) is compared
  in game time: each line's arrival is counted from the step's start times
  the time scale, and the client's playback delay (100 ms of wall time) is
  that many game seconds (0.4 s at 4). The times in a difference line, the
  0.5 s a difference must last and the compared span are game seconds.
- **What it prints:** after each step, per recording, the compare's line
  (entities in each game, matched, the span compared, the clocks, how many
  differences and how many the rules covered, unreadable lines; with "(in
  MAP)" when the step had more than one) and each `expected.txt` rule with
  what it covered. Each difference no rule covers is one of the step's
  differences: printed `differs (new)` or `differs (known (HM-n))` through
  `known.txt` as the others are, counted in the step's line and in the
  verdict. A step prints its first 20 differences and how many more there
  were.
- **The results file:** `runs` writes `tracks_on` and `tracks`, one entry
  per step: `step`, `summary` (the lines above), `differences` (each with
  `entity` (class, name and both games' keys), `field`, `host`, `client`,
  `from`, `to`, `secs`, `map` and `label`, known or new) and `missing`
  (maps one game didn't record). The home folder, user name and PC name
  are taken out as everywhere in the file. The differences are also in
  `differed`, with the step's other differences.
- **The switch:** `--no-tracks` (on `chapter`, passed through by `runs`)
  records nothing and compares nothing, for timing a run without it or a
  run that doesn't need it; the run says at the start whether it is on.
  A broken `expected.txt` stops the run before any game starts, in
  `chapter` and in `runs`.
- **What it costs** (HM-263, `chapter2.route` plain at the default
  `--fast 4`, quiet, release build, one run each): 365 s with it, 350 s
  without (5.2 and 5.0 minutes of chapter): about 4% longer, well within
  P-7's quarter. The compare itself took 1.8 s of the run in all (the
  timing table's "chapter: track compare"); the rest is the games
  recording, within the run-to-run spread of walking and comparing. On
  three steps (`--from "the vortigaunt's hideout"`, through the level
  change into `a2_headcrabs_tunnel`) it was 117 s with it and 119 s without.
- **What that run found:** 46 recordings (43 steps and 3 level changes),
  4,783 differences no rule covered and 371 the rules covered (the
  client's puppets). Most are what HM-260's noise list expected: enemies
  and actors hidden in the client's game (alpha 0) while its puppets stand
  in for them, `prop_physics` at alpha 127 in the host's game and 112 in
  the client's, loops out of phase. HM-270 sorted them: the hidden copies
  are seen through their puppets ("Stand-ins" above) and `expected.txt`
  has 19 rules, each with its reason (each game's own player and what
  follows it, invisible helpers, glass pieces, Xen movers and idle loops).
  What they leave (about 3,100 differences in a `chapter1.route` run and
  2,700 in a `chapter2.route` run, the tester's examples among them) is
  listed by kind in [P-7](../projects/P-7.md), "What is meant to differ
  (HM-270)": real differences for P-7's next milestone to file, and the
  ones not explained yet (the alpha 127 against 112 above among them). A
  chapter run with the compare on still fails on them; `--no-tracks`
  gives the verdict of the settled compare alone.
- **The tester's examples** (HM-264): two short routes run the places the
  tester found broken by playing, each with its seeds in `seeds.txt`:
  `crates/bot/routes/flybys.route` (chapter 1's helicopters, dropships
  and striders: `a1_intro_world`'s opening, refuge and balcony steps,
  `intro-load.route`'s level change, then `a1_intro_world_2`'s gate
  flyby and strider, at real time) and
  `crates/bot/routes/cardboard.route` (`a2_hideout`'s floating cardboard,
  `chapter2.route`'s steps from the map's start to the coup gate).
  `arrival.route` (seeds 941, 942) covers the opening train. All three
  are reported by the compare, plain and with `--net bad`; what each
  printed is in [P-7](../projects/P-7.md), "The examples, caught", and the
  flybys' differences are `known.txt` lines for HM-184.

### Story cues

**Story cues** (HM-51). Every chapter run also matches the story cues the
host's game started (`WCUE`) with what the client's game played
(`WCUEPLAY`): each step's line says how many the host started while the
client's game was ready, how many the client played and how much later the
latest took effect, how many came before the client's game was ready for
them (not asked for: a late joiner doesn't replay old cues, and a cue fired
as the host's game starts a level change is cut off with the map), and the
scenes each game
started (`WSCENE`). A cue the client's game didn't play, one that took
effect more than 200 ms plus the network's delay (`--net`'s latency and
jitter) after the host's, or a scene the client's game started by itself is
a difference. Two route lines check where a scene leaves things: `near X Y Z
UNITS` (both players' feet within that many units of the point) and `same
NAME` (the shared entities of that name at the same place in both games,
within 2 units). Three routes run the scenes the tester named; they run at
real time (their `speed real` line: a cue's delay is game time, the
network's is wall time):

- `crates/bot/routes/arrival.route`: chapter 2's opening, arriving as
  players do, by chapter 1's level change (`a1_intro_world_2`'s train car)
  into `a2_quarantine_entrance`: the scene starts in both games, the train
  stops at the same place (`same @traincar_movelinear`) and both players
  end on the platform (`near -865 2452 450 96`).
- `crates/bot/routes/arrival-direct.route`: the same with the map loaded
  directly, so the client's game is ready only after the host's scene
  began, as a late joiner's is: it plays none of it, but the train and the
  players end the same.
- `crates/bot/routes/elevator.route`: chapter 1's elevator in
  `a1_intro_world`: after the opening, both players stand in it, the host's
  player presses its button, and both must come out at the street (`near
  1192 -944 -384 128`).

`elevator.route` waits 50 s first: the map's opening puts the player on the
refuge's balcony 39 s in, so a player moved before that is moved back. The
results are in `docs/research/chapter.md` ("Story cues").

`near host|client X Y Z UNITS` (HM-366) checks one player only, and every
`near` line prints each player's feet. `crates/bot/routes/zombie-clip.route`
uses it on `a2_pistol`'s first zombie clip (turned on by console in the
host's game): the client's player walks into it in short moves and must end
at its teleport's point (-228 1146) while the host's player stays in the
crafting room; then the host's own teleport, fired by console, must still
move the host's player. Run with `--bots 0`. Before HM-366 the client's
touch moved the host's player 439 units and left the client's where it was.
A move after the client's last one would undo its teleport, so the route
ends its walk inside the clip.

If a player turns during a dump, the dump is taken again once it stands
still, up to 5 times. (Watch mode games ignore the tester's mouse and keyboard
since HM-24, so this should now be rare.)

### A chapter's three runs (`runs`)

**A chapter's three runs (`hlamp-bot runs`, HM-85).** P-2 counts a chapter
as passing when its route passes plain and with `--net bad` under two seeds.
`hlamp-bot runs` does the three chapter runs one after the other, each with
its own games started and closed as `chapter` does:

    hlamp-bot runs --route crates/bot/routes/elevator.route --chapter 1

- **Seeds** come from `--seeds A,B`, or else from the route's line in
  `crates/bot/routes/seeds.txt` (`ROUTE SEED_A SEED_B`). A route keeps its
  seeds, so a failed run can be replayed alone with
  `hlamp-bot chapter --route ... --net bad,seed=N`. A route with no line
  and no `--seeds` is refused.
- **Results files** go to `target/chapter-runs/` (`--out DIR` for elsewhere),
  one per run: `elevator-plain.json`, `elevator-bad-seed101.json`,
  `elevator-bad-seed102.json`. Each holds the route's file name, its maps,
  the run (`plain`, `bad (seed A)`, `bad (seed B)`), the network setting in
  full with its seed, the time scale (HM-217: `time_scale`, 1 for real
  time, and `speed`: `real time` or `4x speed`), PASS, `PASS except known differences HM-a, HM-b` or
  FAIL and why, the steps done and every step
  that differed with what differed in it (entity, field, both games'
  values) and, in `labels`, whether each difference was `known (HM-n)` or
  `new` (HM-215), `known`: the tickets of the known differences seen,
  `unseen`: `known.txt` entries for the route that nothing matched, `stuck`: every entity stuck in the client's game (HM-119: the
  desync repair gave up on it, or its game could not make it again), as
  `step: ERROR line` at the step it first appeared in (each is also a
  difference of that step, so the run fails), the repairs (the desync repair's counts and what it put back by
  name, the client's own changes put back), the story cues needed, played
  and missed, the run's time (with `start_seconds` and `close_seconds`, its
  part spent starting and closing the games, HM-214) and when it finished (UTC). They come from the
  run's own data, not its console text, and the home folder, user name and
  PC name are replaced (`<home>`, `<user>`, `<pc>`) in every string.
- **At the end** it prints one line per run (each naming its time scale,
  HM-217), a line with what starting and
  closing the games cost in each run and so what keeping them open between
  runs could save at most (HM-214), and a row in the shape of the
  table in `docs/projects/P-2.md` (`--chapter N` fills its first column;
  the route cell ends with the time scale, `elevator.route` at real time);
  the join/leave/reload and headset columns are left to fill by hand. Exit
  code 0 if all three passed, 1 if not, 3 if all passed but some only with
  known differences (HM-215), 2 for a setup or usage problem.
- **A setup problem stops the runs (HM-216).** A run that ends with exit
  code 2 (the game already running, the addon not copied, the game not
  starting) is the last one: the others would only repeat it. Its results
  file is still written; the end prints the runs done and a "stopped after
  run N of 3" line instead of the games line and the table row, and the
  exit code is 2, so a broken setup never reads as failed chapter runs.
- Every other option (`--bots`, `--fast`, `--real-time`, `--quiet`,
  `--game-dir` and the rest of `chapter`'s) goes to each run as is, checked
  once before the first run as `chapter` reads them, so a mistyped one
  (`--fats 4`) is a usage problem (exit 2) before any game starts (P-6-F-9:
  every `hlamp-bot` usage problem prints the error, the five-line synopsis
  and "Run `hlamp-bot --help` for every option.", not the whole help;
  `--help` or `-h` anywhere, as in `hlamp-bot pair --help`, prints it all);
  `--net` is refused, since the command sets it, and so is `--app-log`:
  each run's apps' log goes beside its results file, with the same name
  ending `.log` (`chapter3-plain.log`, HM-218). The console output is
  `chapter`'s, three times (steps and verdicts, not the apps' log; add
  `--verbose` for that); it can show local paths, so keep a saved copy out
  of the repo.
- `--from` is refused (P-6-F-21): a set is always the whole route, as
  P-2's table counts it.

**A fix's runs: the step first, the set once** (P-6-F-21). A set of three
chapter runs takes 20 to 30 minutes (each run plays the route from its
first map: 363 to 646 s for chapters 2 and 3), so a fix ticket doesn't
prove itself with whole sets over and over:

1. **First, only the part around the step it fixes**, at the run that
   showed the difference (plain, or the `--net bad` seed that failed):
   `hlamp-bot chapter --route crates/bot/routes/chapter3.route --from 17 --net bad,seed=301`.
   `--from STEP` takes the step's number as the run prints it
   (`step 17/41`) or its whole name; the games start in the map that step
   is in (the last `change` or `load` before it, or the route's first
   map), the run prints which, and the route's `speed real` still holds.
   The steps before it are not run, so what they did (a door opened, a
   weapon taken, a scene played) is not done: when the step needs that, a
   short route of its own does it (`pistol-zombies.route`,
   `intro-load.route` are the model), still without copying the chapter
   route by hand. Rerun the part until it passes; a difference that comes
   only some of the time is rerun here, not as whole sets (see "When a fix
   is proved" below).
2. **Then the whole set once** (`hlamp-bot runs`): when the part passes,
   or, for a milestone's several fixes in one chapter, once at the end of
   the milestone (its gate runs every chapter's set again anyway). Its
   results fill the table row. The comparison is the same in both: a part
   that passes is never taken as the chapter passing.

**When a fix is proved, and when a chapter passes** (P-6-F-24). Differences
come and go between sets (P-2's chapter 2 passed a set, then failed the
next), so these are the rules, not each ticket's own judgement:

- **A fix is proved by three passes in a row of its part**, run as in step
  1 at the run where the difference showed (plain, or that `--net bad`
  seed), each with no difference at the fixed step. A failure restarts the
  count. This holds for a difference seen only once too: its ticket closes
  on three passing replays, saying whether it needed a change (HM-103 is
  the model), and is never closed because a later set happened not to
  show it.
- **A chapter passes when one whole set passes after its last fix**: the
  plain run and both seeds, each with no difference. A passing set counts
  even when an earlier set failed, as long as every difference the earlier
  sets showed has a ticket that is either closed by the rule above or still
  open in the milestone. Such an open ticket doesn't fail the chapter's
  row, but it holds the milestone: its gate waits for every open ticket.
- **A failing set is not rerun to get a pass.** Each of its differences
  becomes a ticket (or is added to an open one); the set is run again only
  after those fixes, as in step 2.
- **The table row says what it rests on**: the set it shows (`set 2 of 2`)
  and which parts were replayed (`seed 201 from step 24, 3 passes`), so a
  gate can see how strong the pass is without rerunning it.

### Faster runs

**Faster runs** (HM-54): `pair` and `chapter` run the games 4 times faster
(`host_timescale 4`, a cheat; `sv_cheats 1` is already on) wherever only
game time passes: the chapter's walking, route waits, console actions and
the settling after each step, the late join's host playing alone, and the
desync check's prop knocked to a rest. Everything that measures how well
the games follow each other (moves, bots, avatars, the chapter's compares,
enemies, the desync repair's 5 s) stays at real time, because the app's
network timing (the 100 ms interpolation, the 2 s digest, `--net bad`'s
delays) runs on wall time. `--fast N` picks another scale (1 to 16),
`--real-time` keeps everything at 1. A route with a `speed real` line
(HM-217) runs at 1 without being told and refuses `--fast` above 1, in
`chapter` and before `runs` starts a game. Waits inside sped-up parts are given in
game time and shortened by the scale. The desync check's last 5 s became a
wait for the client's copy of the world to match the host's, with 5 s as
the deadline (most waits already were waits on a condition). Both games are asked about
entities together, as many ids a command as fit (`hlamp_winfo`), with up
to four commands out at once (HM-212: a new one goes as soon as both games
have answered one, rather than a round trip per command; about 100 console
commands a frame at most, a tenth of what the game takes before "Command
buffer full"), and a
chapter step whose only differences are the ones the last step ended with
doesn't look again. Every run ends with a table of where its time went
(phase, fixed waits, waiting on a condition, sped up); its first phase,
"start the host's game", is the host's game booting to its main menu, apart
from "load the map" (HM-214), and a line after it says how long starting
the games took before the check and closing them took after it. The measurements and
why 4: `docs/research/testing-without-vr.md`, "Faster runs".

### A bad network (`--net`)

**A bad network (`--net`).** Both checks run over a perfect loopback by
default. `--net bad` runs the session over a simulated poor connection
instead: every packet 80 ms late, give or take 30, and 5% of the unreliable
ones (poses) lost, 5% reordered and 2% duplicated; reliable ones are only
late. `--net good` is 30 ms +/- 5 with 0.5% loss, and settings can be given
one by one: `--net latency=150,loss=10` or `--net bad,dup=0` (ms and percent).
The run prints the full setting with its seed (`network: --net
latency=80,...,seed=76840`); passing that back replays the same losses and
delays. Each end of each connection (the host app, the client app, every bot)
gets its own share, so both directions are affected. See `crates/net/README.md`,
"Network conditions". World checks (HM-29 on) are run under `--net bad` too.

### What the checks measured

What it measured (HM-29, release build, quiet, one run each): `pair --world`
in `a1_intro_world` listed and matched 976 shared entities (250 had a second
candidate in range, none left over); `ent_fire 205_3366_antique_globe kill`
in the host's game removed it from the client's, nothing came back.
`pair --world --map a2_quarantine_entrance --net bad`: 526 listed and
matched (55 ties, none left over), `stairs_drum` removed the same way. Both
also passed every player and bot step (each game drew the other within 0.00
units, bots within 0.21 units), 0 commands dropped, about a minute a run:

```
PASS: two games: each drew the other player within 0.00 units after 4 moves (each at least 32 units); with 2 bots both drew 3 others, bots within 0.10 units of their patterns; world: 526 listed, 526 matched; entity 103 removed in the host game was removed in the client game, nothing came back (0 echo(es) stopped by the client app); 0 commands dropped; both games closed and the addon removed (59s in all)
```

What it measured (HM-30, release build, quiet): `pair --world --doors --map
a2_hideout` passed three times (once with `--net bad`), 77 to 91 s a run:
the client's press of `8271_winch_buttons_a` was one request, done once,
count 1 in both games; `8271_winch_buttons_b` pressed in both games at once
counted 1 in both (twice the host's app refused the client's press as made
against version 0, once its addon dropped it as the same press); the
client's `ent_fire coup_gate Open` was one request, the host's game opened
its door and the client's door started opening once; the client player put
into a `trigger_once` (684, `trigger_headcrab_toss`) fired it in the host's
game, one request, gone from both; all 18 doors and buttons ended the same.
A `pair --world --map a2_quarantine_entrance --net bad --bots 2` run checked
the HM-29 and HM-41 steps still pass with doors and triggers watched.

What it measured (HM-33, release build, quiet, one run each): `pair --world
--puzzles client` and `--puzzles host` passed on `a2_quarantine_entrance`
(3 hacking plugs, the console, 7 wire paths: each solved in the other game,
the host's state changed once each; the locker, the powered door and the
tunnel open in both), `a2_pistol` and `a2_hideout` (the crank wheels
watched half way, the roller doors at the same height, then done; the winch
panel's counts the same and the eye door open in both), 64 to 112 s a run;
`--puzzles client --net bad --bots 2` on `a2_quarantine_entrance` passed in
120 s with no command dropped. Details in
`docs/research/puzzles-and-physics.md` ("As built (HM-33)").

What it measured (HM-35, release build, quiet): `pair --late --map a2_pistol
--bots 0 --moves 1` passed (74 s): the joiner matched 669 entities with none
left over, and all 668 shared entities were the same in both games (238
doors and props at most 0.02 and 0.28 units apart, 6 living enemies drawn
within 0.01 units, the dead one gone in both, the roller door at z 474.0 in
both); `--net bad --bots 2` passed too (76 s). Each run's client game lost
2 to 5 nailed wooden boards by itself, also when the host did nothing
before the join (HM-44). The first runs found that a client lost the clip a
zombie carries (removing the zombie to put a sleeping copy in its place
removed what it held); the addon now hands it to the copy, and lets it go
when the host's zombie dies.

What it measured (HM-44, release build, quiet): in a plain game of
`a2_pistol` (no addon), freezing a board's nail for a few seconds and
letting it go broke all five constraints of boards `5822` and `5824` (each
fired its `relay_removed_board` and fell; `5825` went with `5824`), while
the same on six other groups left them hanging: the addon's freezes and
put-backs were what knocked the boards loose, and only sometimes, which is
why some runs lost none. With props held by a constraint left alone (40 in
`a2_pistol`, 13 in `a2_quarantine_entrance`), `pair --late --map a2_pistol`
passed plain and with `--net bad --bots 2`, nothing removed by the client's
own game and the board `5822` left hanging, unfrozen, after its places were
set 0.2 units off; with the addon's old handling of those two commands the
same step failed (the board frozen). `pair --world --props --map
a2_quarantine_entrance` passed, and a chapter run had no board, nail or
board relay missing in any step (7 steps with differences, all known ones:
HM-48, HM-50 and the next chapter's oil drum and bottle).

What it measured (HM-34, debug build, quiet): `pair --world --levels --map
a2_quarantine_entrance` passed (90 s), and again with `--net bad --bots 2`
(98 s): both games went to `a2_pistol` in 27 s, map generation 2 to 3,
each player keeping its health (48 and 37), the client's player arriving
0.0 units from the host's and each game drawing the other within 0.00
units; the autosave moved the client's player to 0.0 units from the
host's; the client's player killed by console came back with 100 health at
the checkpoint, no game loaded anything, and 12 doors and props in the
client's game were unchanged. `pair --world` in `a1_intro_world` still
passed. Earlier runs found why clients wait for the host's load and why
the save after a level change is off (`docs/research/chapter.md`, "Level
changes, checkpoints and death (HM-34)").

What it measured (HM-41, release build, quiet, one run each): `pair --world`
in `a1_intro_world` and `pair --world --map a2_quarantine_entrance --net
bad` both passed the authority step: the client's own logic firing a prop's
output was 1 local drift and no request; its player's press from 1,840 (and
3,852) units away was refused by the host ("reach 256") and put back; from
55 units away it was done by the host's game, in one try.

What it measured (HM-43, release build, quiet, one run each): `pair --world
--resin --map a2_pistol`, also with `--net bad`: the client's player stored
a resin item (the `hlamp_wresin` stand-in), the host counted it and gave its
own player 1, the host's player stored another and the client's game gave
its player 1; both ended with 2 and both items were gone in both games.
With `--late`, the host's player stored three items before the second game
started; the joiner was given all 3 at once, then the same two finds left
both with 5. `--resin` needs resin a player can stand by: `a1_intro_world`
has none (the check says so). `pair --world --map a2_quarantine_entrance`
fails its authority step with and without this change (a client request
for entity 186 at version 0), a fault from before HM-43.

What it measured (HM-91, release build, quiet, one run each): `pair --world
--weapons client --map a1_intro_world_2`, also with `--net bad`: the host's
game made the pistol (`ent_fire pistol_template ForceSpawn`, as the glove
training does), the client's player picked it up (the `hlamp_wtake`
stand-in, standing by it: the host takes a pickup only within reach), and
it was gone in both games; the host's game ran its `OnPlayerPickup` once
and gave its own player the pistol (`WWEAPON why=client`). `pair --world
--weapons host --map a2_headcrabs_tunnel`, also with `--net bad`: the
host's player picked up the shotgun; the client's game gave its player the
shotgun (`why=host`) and played the pickup's story cues from the host
(`WCUEPLAY`), none by itself. `--weapons client` on `a2_headcrabs_tunnel`
puts the client's player in a filtered kill trigger under the shotgun,
which the host then fired on its own player, and its game ended; since
HM-110 the host refuses that trigger (`WTOUCH ok=0 why=filter`, a player
never sets it off) and the run passes.
Without VR no weapon can be held, so these runs show what each game did,
not the weapon in a hand.

What it measured (HM-111, release build, quiet, one run each): before the
pickup, `--weapons` now removes the found weapon from the client's game
with no pickup (`hlamp_wvanish`, as its own map logic, a template or physics
would) while the client's player stands right by it. HM-91 took a weapon
gone from beside our player for its pickup; now only an explicit sign
counts (the VR `item_pickup` event, the weapon's own `OnPlayerPickup` with
our player the activator, or our player gaining a gun of its kind), so this
is the client game's drift: no request, the host kept the weapon, nobody
was given it, and the desync repair made the client's copy again (0.1 to
3.3 s) before the pickup went on as before. Passed: `--weapons client --map
a1_intro_world_2` plain and with `--net bad`, `--weapons host --map
a2_headcrabs_tunnel` plain. With HM-91's addon the same step fails (the
client never reported the weapon as drift: it asked the host to remove it).
Which of the three signs a real VR pickup gives is a headset check.

What it measured (HM-39, debug build, one quiet run each): `pair --net bad`
passed, each game drawing the other within 0.00 units after 4 moves and the
bots within 0.14 units of their patterns, none dropped; `check --net bad`
passed, avatars following within 0.20 units (2 players) and 0.19 (10
players), every bot getting at least 81 poses from each other player.

What it measured (HM-18, release build, about 56 seconds a run, one run
quiet and one in watch mode): each game drew the other player within 0.00
units after 4 moves of 32 units, both games drew the 2 bots within 0.13 to
0.25 units of their patterns, and neither game dropped a command:

```
PASS: two games: each drew the other player within 0.00 units after 4 moves (each at least 32 units); with 2 bots both drew 3 others, bots within 0.25 units of their patterns; 0 commands dropped; both games closed and the addon removed (56s in all)
```

### Tests

`cargo test -p hlamp-bot` covers the patterns, bots in a session (poses,
the host player's pose, freezing), and both checks against fake games
(`crates/bot/tests/common`: a fake console that plays the addon and takes
`setpos`), each also on a bad network (`Conditions::bad`).

## Limits

- **Windows and the real game only.** `check`, `pair`, `chapter` and `runs`
  start Half-Life: Alyx itself; only `cargo test -p hlamp-bot` runs without
  it, against fake games. A second copy of the game needs
  `tools/close_instance_lock.py`, which uses Windows calls and needs Python
  on the PATH (or named by `HLAMP_PYTHON`).
- **No headset.** Without VR the addon reports a player as its eyes and no
  hands, players are moved with `setpos` (a cheat, so `sv_cheats 1` is on in
  every two-game run), and what only hands can do is stood in for by
  console: route lines such as `solve`, `fire`, `output`, `shoot` and
  `hlamp_wtake`. A weapon can't be held, so the weapon runs show what each
  game did, not the weapon in a hand; which signs a real VR pickup gives is
  a headset check.
- **Bots are not real games.** A bot sends poses and receives them; it has
  no game of its own, so it never loads a map, holds a prop or sends a world
  update. `join` takes 1 to 15 bots.
- **One map load at a time.** The second game starts only after the first
  game's addon is running, so a two-game run takes about a minute at least,
  and a chapter run several minutes (about 5.5 at the default `--fast 4`).
- **Routes of scenes run at real time** (HM-217: their `speed real` line,
  which the run obeys; `--fast` above 1 is refused): a cue's or scene's
  delay is game time and the network's is wall time, so a sped-up run would
  count cues as late. Six routes carry it: `chapter1`, `elevator`,
  `intro-load`, `citizens`, `arrival` and `arrival-direct`; a test keeps the
  list and the files in step. Before HM-217 this was only a comment in each
  route, and a run without `--real-time` went fast and failed.
- **The console output can show local paths.** Keep saved copies of a
  run's console text and the apps' log files (under `target/`) out of the
  repo; only the results files of `runs` have the home folder, user name
  and PC name replaced.

## Where it lives

```
crates/bot/Cargo.toml        the hlamp-bot crate (library and binary)
crates/bot/src/lib.rs        the module list, and joining a session over the
                             local transport
crates/bot/src/pattern.rs    the circle, wave and walk patterns
crates/bot/src/bot.rs        one fake player: joins, plays its pattern, keeps
                             the poses it receives
crates/bot/src/scenario.rs   the one-game check (check)
crates/bot/src/pair.rs       the two-game check (pair), its world options and
                             the chapter run (chapter)
crates/bot/src/route.rs      the route file format and its parser, and a
                             route's part from a later step (--from)
crates/bot/src/runs.rs       a chapter's three runs: seeds, results files,
                             the P-2 table row
crates/bot/src/known.rs      the known-differences list (HM-215): its format,
                             labelling each difference known or new
crates/bot/src/tracks.rs     the whole-world compare over time (P-7, HM-262):
                             both games' TRK tracks, matched and compared,
                             and the expected.txt rules
crates/bot/src/main.rs       the command line for all five commands
crates/bot/routes/           the route files, seeds.txt (each route's two
                             --net bad seeds), known.txt (differences an
                             open ticket tracks) and expected.txt (what the
                             whole-world compare is meant to find different)
crates/bot/tests/            bots, the one-game check and the two-game check
                             against fake games (tests/common: the fake game)
tools/close_instance_lock.py closes the game's one-copy lock so a second
                             copy can start
```

It uses the `hlamp` app ([App core](app-core.md)) to host and join, the
session protocol and its simulated networks
([crates/net/README.md](../../crates/net/README.md)), the game setup of the
[In-game check](check.md), and the fake console of the
[Console link](console-link.md) in its tests. What the checks compare in the
shared world is on [Shared world](shared-world.md) and
[Level changes](levels.md). The crate list is in
[crates/README.md](../../crates/README.md). Why the runs are built this way,
and how fast they are, is in
[testing without VR](../research/testing-without-vr.md); what the chapter
runs found is in [the chapter research](../research/chapter.md) and what
each route stands in for in [the campaign research](../research/campaign.md).

## Decisions

- **Fake players and a second copy of the game, not a second PC or
  account** (HM-4, HM-17, HM-18). Bots test many players with one game; two
  copies of the game on one PC test what only real games show. The game
  refuses a second copy through a named lock that `-allowmultiple` doesn't
  get past, so the tool closes that one lock in the first game and touches
  nothing else.
- **Patterns are functions of time,** so a check knows where an avatar
  should be at any moment and compares the game's dump with it, allowing for
  the avatar trailing its bot a little.
- **Compare the games directly.** The chapter run asks both games about
  every shared entity (`hlamp_winfo`) rather than trusting the app's
  digests, which it checks too. A difference is looked at again before it
  counts, so a prop still settling or played back 100 ms behind isn't taken
  for a fault.
- **A difference doesn't stop a chapter run.** The run plays on to the end
  of the route and lists every step that differed, so one run finds many
  faults; it passes only if no step had one, or every one is a known
  difference (HM-215).
- **Known differences are labelled, never hidden** (HM-215). A difference
  an open ticket tracks is still compared and printed, only labelled
  `known (HM-n)`, and its run says `PASS except known differences` with its
  own exit code; a new difference still fails. Without this, every run of a
  route with one open difference failed, and each worker had to read the
  differences by hand to argue that none was theirs.
- **Speed up only game time** (HM-54). Walking, route waits and settling
  run 4 times faster with `host_timescale`; everything that measures how
  well the games follow each other stays at real time, because the app's
  network timing runs on wall time.
- **Fixed seeds per route** (HM-85). A bad network is random, so each route
  keeps two seeds in `seeds.txt`: a failed run replays exactly with
  `--net bad,seed=N`, and the P-2 table can name the seeds it passed under.
- **Results files from the run's own data,** not its console text, with
  personal parts replaced, so they can be kept and compared.

## History

- HM-4 (2026-12-09): the research into running and checking the game without
  a headset found the one-copy lock; `close_instance_lock.py` was written.
- HM-17 (2026-12-10): `hlamp-bot` with fake players and the one-game check.
- HM-18 (2026-12-10): `pair`, two real copies of the game seeing each other;
  world options followed (HM-29 to HM-35 and on).
- HM-36 (2026-12-10): `chapter`, the chapter run from a route file, first
  through chapter 2; HM-54 made runs faster.
- HM-51 (2026-12-11): story cues are compared in every chapter run.
- HM-85 (2026-12-11): `runs`, a chapter's three recorded runs with fixed
  seeds; routes for chapters 1 and 3 followed (HM-86, HM-88).
- HM-98 (2026-12-11): the repo moved to the top level; the code moved with
  it.
- HM-119 (2026-12-12): an entity stuck in the client's game fails the run.
- HM-141 (2026-12-13): the Bots sections moved here from
  [Workspace and building](../../crates/README.md).
- HM-152 (2026-12-13): this page was written as the whole Bots and chapter
  runs page of the living docs.
- HM-215 (2026-12-13): the known-differences list (`known.txt`): a chapter
  run labels each difference known or new, and passes as "PASS except known
  differences" (exit code 3) when none is new.
- HM-262 (2026-12-14): the whole-world compare over time (`tracks.rs`)
  and its rules file (`expected.txt`), for P-7.
- HM-263 (2026-12-14): every chapter run records and compares every
  visible entity's track in every step (`--no-tracks` turns it off), with
  a `tracks` field in `runs`' results files.
- HM-366 (2026-12-17): `near host|client` checks one player, `near` lines
  print where each player stands, and `zombie-clip.route` checks a zombie
  clip moves only the client who walked in.
