# Shared world

covers: crates/net/src/world.rs, crates/net/src/props.rs, crates/net/src/enemies.rs, crates/net/src/cues.rs, crates/net/src/matching.rs, crates/net/src/resin.rs, crates/net/src/digest.rs, crates/net/tests/world.rs, crates/app/src/world.rs, crates/app/src/desync.rs, crates/app/tests/world.rs

## What it does

The Shared world keeps the things in a map the same in every player's game:

- doors, buttons, triggers and one-shot map logic (open, locked, fired);
- the chapter's puzzles (hacks, the Combine console, wheels and handles,
  wire puzzles, switches, Combine fences);
- breakables and physics props, including props a player holds, throws, or
  swings on a hinge (a lid), and boards pulled off their nails;
- enemies (zombies, headcrabs, manhacks, Combine grunts) and citizens: their
  place, what they are doing, how they look, their scripted animations,
  their health and their death;
- story cues: scenes, sounds, music, speech and radio lines, fades, moving
  parts and teleports the story starts, and background events (a pigeon
  flying off, a skybox flyby, sparks, lights; HM-355);
- resin: by default every player gets all the resin anyone finds.

The host's game is the only one that runs the shared logic. Every other game
shows the host's result. When a client's game drifts from it anyway (a lost
message, map logic that ran there only, a physics knock), the desync digest
finds the difference and puts it back.

It runs inside the [App core](app-core.md) of each player's `hlamp`, between
the HLA-MP addon in the game ([the addon](../../addon/README.md): its world
lines and `hlamp_w*` commands) and the
[session](../../crates/net/README.md), which carries the world messages.
Players never drive it directly; what they notice is that a door one player
opens is open for everyone.

Moving from map to map, checkpoints and respawns use the same world
messages but are their own part (Level changes, on [the map](../README.md)).

## How it works

### The host's world

The host keeps one `World` (`crates/net/src/world.rs`) per map
**generation**: the list of shared entities, and for each one an id, a
version (`ver`) and its whole shared state (`EntState`). That one structure
is what the session routes from, what a late joiner gets as a snapshot, and
what the desync digest hashes.

- **Ids.** After each map load the host's app asks its addon for the shared
  entities (`hlamp_wlist host`); the addon numbers them in its walk order and
  that list (`Listed`: id, class, name, where it stood at load) is kept for
  the whole generation. An entity the host's game makes later gets the next
  id and goes out as a `Spawn` (class, name, model, place, template), which
  other games make (`hlamp_wspawn`). Clients never hand out ids. HM-328: a
  named physics prop a template makes (`MAP_KEYS.made`, from
  `tools/mapkeys.py --lua`) is never listed by the host, even when its
  template ran just before the listing (`a2_headcrabs_tunnel`'s shotgun bar,
  made about a second after load): it goes out as a spawn, with its model,
  so a client, whose templates are removed, can make it (or binds its own
  copy, as `hlamp_wspawn` does). A prop an enemy carries is still listed.
- **State, not events.** `EntState` holds the flags (`REMOVED`, `OPEN`,
  `LOCKED`, `FIRED`, `SOLVED`, `BROKEN`, `ON`, `MOVING`, `TIED`, `LOOSE`; the
  addon uses the same numbers), the owner and epoch of a prop, health, the
  rest transform, a spawn, a press count, a wheel's turn or which way a door
  turned (`count`), a held
  prop's hand, and an enemy's look, scripted animation and story cue. Every
  STATE message carries all of it with the version the host bumped. A game
  takes it only when the version is newer than the one it has, so a
  duplicate, a late copy or a repeat changes nothing (`Applied::Stale`).
- **Generations.** The host bumps `gen` on every map load, level change or
  reload. Every world message carries it, and one from another generation is
  dropped (`Applied::WrongGen`), so old ids never land on the new map.
- **Fixed point.** Positions travel and are kept in 1/32 units and angles in
  hundredths of a degree (`QTransform`), so every game ends on exactly the
  same numbers.
- **Two kinds of message.** STATE goes reliable and in order. MOTION (moving
  props and enemy poses, `Moving`) goes unreliable, newest wins.
- **Snapshots.** A player who joins mid-map gets the whole world as a
  `Snapshot`; the desync repair sends a partial one with only the entities
  it needs.

### Matching a client's entities

A client's game has its own copy of every entity, with its own numbering.
The client's app asks its addon for its list too and matches it to the
host's (`crates/net/src/matching.rs`): for each class and name, every pair
within `MATCH_RANGE` (16 units) is a candidate and the closest pairs are
taken first; what is left of that class and name is paired in walk order.
Anything still without a partner is a leftover, never guessed. The app
gives the addon the host's ids (`hlamp_wid`) and sends the host a
`MatchReport` (matched, leftovers on each side, ties, up to 8 samples), so a
mismatch shows in the host's log at load instead of later as a desync. Then
it writes every state the host has into its game (`hlamp_wset`,
`hlamp_wspawn`) and keeps writing new ones. That first write can be
hundreds of commands, more than the game runs in a frame, so it goes out in
chunks the game confirms (HM-375, [App core](app-core.md)): before that,
the game dropped the end of it, and an entity the host made between its
listing and the join (Jeff on `a3_distillery`) never reached the client.

### Changes: who may cause what

- **On the host** every change the addon reports becomes the entity's new
  state, which goes to everyone once.
- **On a client** the report is compared with the host's state first. One
  that only repeats what the host said is an echo and stops there. One the
  client's own player caused (`by=player`: the player, a hand or weapon, or
  something they hold or threw), and that fits the entity's class, becomes a
  request to the host (`Action`: remove, fire an output, damage, a shot, a
  prop claim, rest, hold, loose or swing, a wheel's turn, resin stored).
  Anything else that differs is **local drift**: counted, logged, and put
  back to the host's state (`hlamp_wset ... force`). A removal can't be put
  back that way and waits for the desync repair.
- **The host checks each request** (`check_request`, `check_stale`) before
  its game does it: the entity is in this generation and not gone, the
  action fits its class, it isn't already in that state, and the asking
  player is within reach (`REACH_USE` 256 units for a press, `REACH_THROW`
  1,024 for a removal, `REACH_SHOT` 4,096 for damage, `REACH_TOUCH` 4,096
  for a trigger, whose avatar the host's addon also checks is inside it,
  `REACH_PATH` 2,048 for a wire puzzle's path). A passed request is done in
  the host's game (`hlamp_wdo`) and its result comes back as a report like
  any other. A refused one is logged with the reason, and the asking client
  is sent the host's state for that entity again.
- A trigger's output aimed at the activator reaches only that player's game.
- **Doors open the same way in every game** (HM-360). A door that opens
  either way picks its side from where the player stands, so a plain `Open`
  in the other game could swing it the other way, and the placement once
  both had settled snapped it across. Every `WDOOR` says which way the door
  turned from closed (`side`: its yaw grew or shrank). The host's goes into
  the door's state as its `count` (a door has no other use for it), and a
  client opens its own that way; a client's player's push asks the host for
  `OnOpenCcw` or `OnOpenCw` instead of `OnOpen`. The addon turns the door
  with `OpenAwayFrom` a helper placed on the other side of the leaf
  (`openToward` in `hlamp_doors.lua`).

### Physics props

`crates/net/src/props.rs` decides who simulates each prop (`is_prop`:
`prop_physics`, `func_physbox`, `item_*`, and whiteboard markers,
`prop_dry_erase_marker`, HM-358; the whiteboard erasers are the same class
with an eraser model, so they're shared too, HM-359):

- **Ownership with an epoch.** A prop belongs to the host's game
  (`NO_OWNER`) until a player picks it up, pulls or pushes it. That player's
  game takes it at once and claims it with the epoch it had; the host grants
  the first claim for that epoch and bumps the epoch, so a second claim on
  the same epoch is refused and its game lets go. HM-377: a client's game
  told its claim was refused (`hlamp_wown ... refused`) follows the host's
  copy and forgets the shot that made it claim; a claim it still makes on
  that epoch within `CLAIM_QUIET_MS` (1 s) is not sent but answered with
  the same let-go (`quiet_claims`). Before, a board the client's player
  shot from 2,900 units away fell by the client's own physics while its
  game claimed it 30 times a second. Motion from a game that
  isn't the owner, or under an older epoch, is ignored everywhere
  (`takes_motion`). A player who leaves loses their props to the host
  (`orphaned`).
- **Held props** ride the holder's avatar hand in other games (`Hold`:
  which hand, and where in it) instead of following a stream. HM-358: the
  place in the hand is measured against the hand as the holder's game read
  it with the prop (`WHOLD hat=`), not the app's newest pose, and the hold
  is sent again whenever that place changes (it settles into the grip, a
  new grip), so the prop stays at the right spot and angle. A prop in or on
  a held one counts as touched by its holder, so it is claimed and streamed
  like the held one.
- **Rest is the truth.** The owner keeps a thrown prop until it settles,
  then sends where it came to rest; ownership goes back to the host and
  every game sets exactly that transform. A prop no constraint holds that
  settles more than 0.04 units or degrees off its rest (`REST_HOLD`,
  HM-376; a tied one 0.1, `REST_TOL`) is put back there, up to three
  times, then kept frozen there (a client's copy) or given a new rest (the
  host's own, unless it only creeps), so any two games have it within 0.1
  of each other. HM-362: a push or grab never
  loses to a rest. A client whose player moves or takes its prop again
  before its rest comes back claims it anew from where it is, instead of
  being set back at that rest; and a touch or the player's own input
  claims a copy even in the second after a rest was set, which otherwise
  only lets the copy settle by itself and puts it back once still.
- **Tied props** (held by constraints, such as a hinged lid or a nailed
  board) are never claimed. A swing is sent as where it settled and the
  host's game sets its own there (`TIED`). Only the host's `LOOSE` unties a
  client's copy; a tied copy that is merely elsewhere is put back on its
  constraints.
- **Budget.** Only props that moved are sent: held and thrown ones 30 times
  a second, others 10, chosen each beat by a priority that grows with time
  since a prop was last sent and how far it moved (`Budget`). They share
  the pose write's console packets in the App core, at most
  `COMMANDS_PER_PACKET` (100) commands to a packet.
- **Playback.** Games that don't simulate a prop play its samples back
  `DELAY_MS` (100 ms) behind, interpolated; past the newest sample they
  carry it on with its velocity for at most `EXTRAPOLATE_MS` (200 ms), then
  hold it. Small corrections blend in; jumps over `SNAP_UNITS` (32) are
  taken at once (`Playback`). `Trail` and `check_shown` let tests measure how
  closely the shown path follows the sent one. Each beat a played-back
  prop's place and velocity are written to the game only when they changed:
  the place by 0.01 units or more, the speed by 1 unit a second or more, or
  the prop stopped or started (HM-243: a stop whose place lands next to the
  last one is still written, so the game doesn't keep it moving).

### Enemies

`crates/net/src/enemies.rs` and the enemy parts of the app's world link:

- **Enemies think only in the host's game.** A client's game keeps its copy
  of each enemy asleep and hidden (the thing its player's shots hit) and
  draws it with a puppet that follows the host's samples, played back
  100 ms behind (`hlamp_wnpc`).
- **Motion:** each enemy's place and what it is doing (`anim`) ride the
  motion batches, 20 a second while it moves or changes and at least once a
  second otherwise. The animation is repeated in every sample, so a lost one
  never leaves a puppet stuck in an attack.
- **State:** health and death go as the entity's state. The host's look
  (`Look`: body parts, material group and clothing the game picked at
  random) and its scripted animations (`Script`, from a map's
  `scripted_sequence`) are state too, so every puppet looks and moves the
  same.
- **Damage a client deals** is a request: a shot at the puppet is an
  `Action::Shot` (the part hit, the point relative to it, the direction), so
  the host applies it at the same place on its own enemy, scaled for that
  part. The client's copy is kept far above the host's health, so it never
  dies by itself. The scale is the kind's own skill value where the game
  has one (HM-337, `KINDS` `headScale` and `bodyScale`): a zombie's head
  `sk_zombie_dmg_head` (1.75), a soldier's head `sk_combine_dmg_head`
  (1.5) and body `sk_combine_dmg_chest` (1); any other part, and every
  kind without a head (headcrabs, manhacks), `sk_npc_head` or
  `sk_npc_chest` (1), as the game's own bullets measured (HM-335). Two
  are open: the armored headcrab's shell stops the game's bullets from the
  front but a script's damage goes through it, so a client's shot on it
  still counts until m5's VR checks show which shots it stops; and
  `sk_dmg_inflict_scale<skill>` is still applied though the game doesn't
  apply it to a script's damage (1 at Normal; whether a VR bullet gets it
  needs a headset).
  A thrown object that strikes a puppet in a client's game (HM-56) is plain
  damage by the speed it struck at, from a table per kind (HM-338,
  hlamp_npcs.lua's `DAMAGE`): what the host's game took most often near
  that speed from a drum, since its physics damage isn't a function of
  speed alone. HM-372 measured again with the check's drum kept off the
  floor (the earlier drums often bounced off it first): a zombie takes 5
  from 450, 100 from 650, then 500 from 1050; a soldier 100 from 450 and
  500 from 1050; the four headcrabs 5 from 450, then 100 from 650 and
  never 500; the manhack nothing (HM-344: the host's drum strikes a
  hovering manhack and takes no health, HM-343). A prop under 5 hurts at most 5 and one under 2 nothing. A
  frame whose speed jumps far past the one before (a jump of place) is
  not taken as flight. The host's game plays that prop back as a real
  physics prop, which can strike the host's own enemy too and deal the
  game's impact damage on top of the request (HM-342: one run in four
  took 10 for a request of 5). So a blow on a host's enemy whose
  attacker is a prop another player's game moves (mode `player` there) is
  undone: its health goes back to what it was after its last other hit
  (`S.hurtLog`, which also keeps each hit for `hlamp_wnpcinfo`'s
  `hurts`). A blow that kills can't be undone.
  A client's own frag grenade (HM-339) goes off in its thrower's game, as
  the game makes it there, and that game asks the host for its blast
  (`WBLAST`, `Action::Blast` with the place, protocol 19). A grenade is the
  player's own once they held it, and it counts when it goes while armed.
  One from the backpack exists only in that game and has no id, so the
  request carries the place, and the grenade's id only when it is shared (a
  map's grenade the player picked up; no removal is then asked for). The
  host checks the place is within a throw (1,024 units) of the player and
  a shared one is a frag grenade not yet exploded (`check_blast`), then its
  game makes the blast there at once (`hlamp_wblast`): its own frag
  grenade, made there and armed with a 0.1 s fuse (`ArmGrenade 0.1`), so
  the blast is exactly the host's own grenade's (75 to none at 175, the
  world in the way stopping it). It is armed by the thrower's stand-in, so
  an enemy it hurts turns on that player. The stand-ins count none of it,
  and the host's player, when within its reach, is put back to the health
  it had (a blow that kills can't be undone), so players take only what
  they took before: the thrower its own game's blast, nobody else anything
  (question 42, m4, decides grenades between players). A shared
  grenade's copy on the host then goes as an exploded grenade, so other
  clients show the explosion; one only its thrower's game had is seen
  exploding there and in the host's game only.
- **Scripted props and stand-ins** (HM-120): `npc_furniture` (scanners,
  scene cops, the strider, dropships, pigeons, bikes) and `generic_actor`
  (Olga, the van's scanner) are shared as enemies of a passive "scene"
  kind. They have no AI, only the map's scripted sequences, so only the
  host's sequences run and a client's puppet plays them by name, as for
  citizens (HM-97); a script can't play a sequence on the entity itself.
  A client's hidden copy is moved with the puppet, never bone merged onto
  it (merging one model closed the game), and what rides one (a van
  grenade) stays HM-108's riding prop, never carried.
- **The host's enemies and other players.** The host's addon sends an enemy
  after another player's avatar when that avatar is the nearest player; a
  hit on it goes to that player's game only (`hlamp_whurt`), which owns its
  player's health. HM-322 (P-8): soldiers (`npc_combine_s`) are never sent:
  they notice, chase, shoot and throw grenades at the player's stand-in
  (below) with their own AI. HM-329: zombies (`npc_zombie`) aren't sent
  either. An enemy out of the host's player's view doesn't think at all
  (HM-327) and goes back to sleep there once idle, so while another
  player's avatar is a zombie's or soldier's nearest player, in a clear
  line from its eyes, and it stands still with no hit of its own, the
  host wakes it every 5 s at most with one short scripted schedule that
  gives it that player's stand-in as its enemy; the rest is its own AI.
  The addon plays no attack of theirs. Every hit of both
  comes from the stand-in, and a soldier's grenade hurts a player only
  through it. HM-323: headcrabs (all four kinds) are only walked to within
  80 units, then left to leap at the stand-in until beyond 160; a manhack
  gets one scripted flight to the avatar, then its own AI for good. Neither
  has a scripted attack or hit any more. Jeff (`npc_zombie_blind`) is a
  passive kind of his own (HM-369): never sent after another player, no
  scripted attack or hit, and a client's shot is never dealt to him (no
  damage hurts him in the game either). His own AI hunts only the host's
  game's noises; a client's player's noises don't reach it yet. A
  client's puppet plays his model's own wander, aware and kill
  animations, never a zombie's.
- **Stand-ins for other players** (P-8, HM-319; `hlamp_standins.lua`): the
  host's game keeps one awake `npc_vr_citizen_male`, named
  `hlamp_sin_<slot>`, at the feet of every other player in the map (a
  client's player or a bot), so its enemies' own AI can see that player.
  The enemies hate it (HM-320): one `ai_relationship` per enemy kind that
  takes a stand-in (zombie, the four headcrabs, soldier, manhack; never the
  barnacle), target `hlamp_sin_*`, disposition 1, at rank 0 as for the
  host's player, made once per map and applied once (the game applies an
  active relationship to enemies and stand-ins made after it). Each of the
  map's relationships at `!player` has a copy aimed at the stand-ins under
  the same name, so the map's own inputs apply and revert both: where the
  map spares the host's player (`a2_train_yard`'s fights), it spares the
  other players too. A reverted copy goes back to what it held before, so
  the host watches what makes the map revert one (a death, a relay) and
  applies the hate again to its subjects. It is put on the player's
  feet every tick, not solid, padded to 100,000 health, not drawn
  (`rendermode 10` on it and its five children: four clothes and a
  `TeleportBuffer`), neutral to the enemies and the host's player
  (`ai_relationship`s, never `SetRelationship`), made again when the map
  removes it and removed when the player leaves. It lives in the host's
  game only: nothing named `hlamp*` is shared, the enemy sharing skips it,
  and the whole-world recorder leaves it and its children out.
  Its hits are that player's damage (HM-321): each tick the host reads
  what the stand-in lost and who its `OnDamaged` output named, puts its
  health back, and sends each hit by a zombie, headcrab, soldier (bullet or
  grenade) or manhack to that player's game as the player's value for that
  attack (a zombie's swipe 20, a headcrab's leap 10, a poison headcrab's
  bite 25, a bullet 7, a grenade's blast as read, a manhack's cut 15),
  through the same path as the scripted hits (`WNPCHIT`, then that game's
  `hlamp_whurt`, a blast for a grenade). Hits by the host's player, the
  world, triggers or other NPCs are dropped, and so is a soldier's hit of 2
  or less that isn't its gun's: its grenade bouncing off the stand-in
  (HM-322).
- **Barnacles** (HM-353; `hlamp_barnacles.lua`) keep their own AI in every
  game: each game's barnacle grabs, lifts and bites its own player, and
  nobody else. Whether one lives is the host's. A client's barnacle is kept
  100,000 health above the host's, so nothing in its game kills it: a hit
  by its own player is sent as a plain hit (`WHIT`, `Action::Damage`) and
  the padding goes back; any other hit there is dropped. The host deals it
  as the game's damage (`S.barnHurt`; `SetHealth` alone kills nothing),
  dealing a dropped killing blow again, and the new health is the entity's
  state as for any entity. When that health is 0 or less, the client's
  barnacle is killed too (`S.barnState`), so it lets go of its player and
  what hung on it in that game as well. Its tongue tips
  (`npc_barnacle_tongue_tip`, two per barnacle) are its own parts, never
  shared: shared, a client's kill left the host's tips listed and the
  client's gone, reported stuck for the rest of the map (the 2026-12-16 VR
  session). A player who goes down held by a barnacle is let go when it
  comes back ([Levels](levels.md)). Measured in a desktop pair on
  `a2_pistol`: the client's player grabbed, its three 8-damage hits killed
  both games' barnacle and freed it; the host's kill of another barnacle
  holding the client's player killed the client's and freed the player at
  the health it had.

### Story cues

`crates/net/src/cues.rs`: a client's game doesn't run the story; its addon
renames its own cue entities so its own logic can't start one, and plays the
host's. The host's cue on an entity is part of that entity's state: how many
cues the host started on it (`n`), the last one's input and parameter, when
the host's game reported it and the wiring's delay. A game plays a cue only
when `n` is newer than the last it played (`decide`), so a doubled message
plays nothing and a lost one is made up by the next state. A cue that
arrives during play is played at once after the wiring's delay. A late
joiner doesn't replay old cues: a line, sound or scene (`Kind::Once`) is
skipped unless its delay is still to come or it is under `LATE_MS` (2 s)
old; music plays from its start while younger than `MUSIC_KEEP_MS`
(3 minutes); what leaves something set (`Kind::State`: a moving part's last
input, a teleport on or off, a sound stopped) is always applied.

**Background events** (HM-355) are story cues too: what the host's logic
does to an animated prop (`prop_dynamic`: a pigeon flying off, a skybox
flyby, a footstep prop cracking, a skin, a body group, on or off),
particles and sparks, wired lights, `func_brush`, `func_rotating` and
`env_shake` (`anim`, `particle`, `light`, `brush`, `shake` in
`tools/storycues.py`; each still travels as once, music or state). Each
map's 3D skybox is read with it, since its logic runs in the same game.
Parenting, `Kill` (the shared `REMOVED` instead), trains and idle loops are
not cues. What is matched, what stays each game's own and why:
[background events](../research/background-events.md).

### Resin

`crates/net/src/resin.rs`, with the host's `--resin everyone|first` (see the
[Launcher](launcher.md)). With `everyone` (the default) a stored resin item
is still removed for everyone, but the game whose player stored it asks the
host to count it (`Action::Resin`, at most `MAX_ITEM` per item). The host
counts each item once and tells everyone the campaign's total (`Resin`,
versioned, carried across level changes and sent to a late joiner). Each
game keeps a `Ledger` of how much of that total it already gave its own
player (its own finds count as given) and gives the difference
(`hlvr_addresources`, through the addon). The ledger is saved in that
game's own files (`hlamp_resin.txt`), so a level change, crash or restart
never gives the same resin twice, and a player joining mid-campaign gets
everything found so far. Spending stays each player's own. With `first`,
whoever stores an item keeps it.

### The desync digest

`crates/net/src/digest.rs` and `crates/app/src/desync.rs`:

1. About every `DIGEST_EVERY` (2 s) the host sends everyone a digest of its
   world for the current generation: `BUCKETS` (32) hashes, each over the
   entities whose id falls in that bucket, of id, version and whole state.
2. A client asks its addon how every shared entity looks in its game
   (`hlamp_wobs`: there or gone, a door open, shut or on its way, a puzzle
   solved or powered, a wheel's turn, a button's presses, where a prop is).
   `desync::compare` holds each look against the host's state. It compares
   only where a look can be trusted: a door moving in the host's state, a
   prop someone holds or that still moves, and what an enemy's copy does are
   left out; a wheel may be 10 thousandths off and a resting prop 0.5 units
   and 1 degree. A state just written isn't compared for
   `REPAIR_GRACE_MS` (3 s).
3. The client works out the digest from its copy of the host's world, with
   every entity that looks different hashed differently (`digest_with`), and
   answers with the buckets that differ and the entities it found different.
4. The host sends that client every entity in those buckets again (a
   partial snapshot, versioned, which makes good any missed message) and a
   restate for each entity named, which the client's game is put back to
   even when the version isn't newer. A lost prop or enemy is made again
   (`revivable`: props, items and enemies; doors, buttons and logic are only
   logged).
5. An entity put back `REPAIR_TRIES` (3) times in one map is left as it is
   and named once as stuck; a stuck one that still differs is reported again
   about every 30 s, not every pass. One our game can't make again is stuck
   once a look `REPAIR_GRACE_MS` after the first that found it gone still
   finds it so, and its ERROR line says why when the addon gave a reason
   (HM-114: "knows nothing to make it from" when it has no class, model or
   place for it). HM-376: logic gone here waits that grace for the host's
   removal, since our game's own wiring that follows the host's (a board's
   constraints broken on the host's `LOOSE` fire its fire-once
   `relay_removed_board`) can remove it a moment before the host's removal
   of its own arrives; in `pair --late --map a2_pistol` the client's look
   came between the two in 1 run of 25 and named `5824_relay_removed_board`
   stuck.

Entities a client's game made by itself that the host doesn't know are
removed there when they are enemies or physics objects (`unknown_goes`),
except what is each game's own: break pieces, gibs and ragdolls. For the
same reason the host doesn't share those as spawns either (`spawn_shared`):
each game breaks its own copy and keeps its own pieces and ragdolls.
A break piece is told by its model's file name only (piece, gib, chunk,
shard, debris, broken), never by its folders (HM-370): a whole prop in a
`misc_debris` folder, such as the shotgun bar a template makes for the
wheel in `a2_headcrabs_tunnel`
(`models/props/misc_debris/vort_winch_pipe.vmdl`), is shared as a spawn
like any other prop.

Clothing a model attaches by itself (a zombie's jacket) is never a shared
entity: the addon leaves it out of the list, the spawns and the unknowns
when it hangs on an enemy, its puppet or copy, or a corpse of the map
(`prop_ragdoll`). Each game picks it at random (HM-114: on `a2_train_yard`
the host's game put a jacket on one map corpse and the client's on two
others, so the host's jacket had no partner and the repair could not make
it); an enemy's clothing goes out as part of its look instead.

`WorldStats` counts what the world link did (requests, refusals, drift,
repairs, stuck entities) for the log, the [bots and chapter runs](bots.md)
and the tests.

## Limits

- **The host's game is the only truth.** If the host's game does something
  wrong, every game shows it; a client can't overrule the host.
- **Only listed classes are shared.** Entities the addon doesn't list stay
  each game's own; enemy sharing covers zombies, headcrabs, manhacks,
  Combine grunts, citizens and the scripted props and stand-ins
  (`npc_furniture`, `generic_actor`) (`is_enemy`).
- **A scene puppet shows the host's scripted sequences only.** A
  choreographed scene's gestures on a citizen, scanner or Olga, and a
  sequence's own effects (its particles, its sounds' timing), are each
  game's own or not shown; the scene kind's idle is the client entity's
  own when the host's plays no sequence. HM-361: an actor only its
  animgraph drives (`a1_intro_world`'s snark) is the exception: a client's
  game keeps its own, awake and drawn (a puppet can't run the graph), and
  the host's map logic's inputs to it come as story cues.
- **Only the aim's yaw is shared.** A `point_grabbable` that steers a
  `point_aimat` (the refuge's tripod camera) is a turning puzzle whose turn
  is the aimer's yaw; its pitch stays each game's own.
- **A client's entities must match the host's map.** Leftovers from
  matching are reported, never guessed, and stay unshared.
- **Removals can't be undone by force.** A thing gone in a client's game
  comes back only through the desync repair, and only when it can be made
  again (props, items, enemies).
- **Repairs give up** after three tries per entity per map, so a prop the
  game's physics won't keep at the host's rest isn't put back forever.
- **Not exact in motion.** Props and enemies are shown 100 ms behind, and a
  resting prop may sit up to 0.5 units and 1 degree off before it counts as
  different.
- **Requests are checked loosely by distance.** The reach limits are wide
  (a trigger up to 4,096 units); the host's addon adds its own check for
  triggers.
- **A map corpse's clothing is each game's own.** Whether a dead zombie
  of the map wears a jacket is picked in each game, and nothing shares it
  (an enemy's clothing is shared through its look).
- **A late joiner's music starts from its beginning,** since the game can't
  seek a sound.
- **Background scenery nothing wires stays each game's own** (HM-355): idle
  loops play out of phase, flocks and cats on paths are startled by each
  game's own player, and a cue target's parent isn't replayed. A late
  joiner gets only each entity's last cue.

## Where it lives

| File | What's in it |
| --- | --- |
| `crates/net/src/world.rs` | `World`, `EntState` and its `flags`, `QTransform`, `Spawn`, `Listed`, `Action`, `Moving`, `Hold`, `Resin`, `Shot`, `MatchReport`, `Snapshot`, `newer`; versions, generations and snapshots |
| `crates/net/src/props.rs` | prop ownership (`claim`, `rest`, `host_rest`, `hold`, `loose`, `orphaned`, `takes_motion`), the send `Budget`, `Clock`, `Playback`, `Trail` and `check_shown` |
| `crates/net/src/enemies.rs` | `is_enemy`, animation codes (`anim`), hit groups, `Look`, `Script`, shot text |
| `crates/net/src/cues.rs` | `Cue`, `Kind`, `decide`: when a game plays the host's story cue |
| `crates/net/src/matching.rs` | `match_entities`: a game's own entities against the host's list |
| `crates/net/src/resin.rs` | resin `Mode`, `Ledger`, `LEDGER_FILE` |
| `crates/net/src/digest.rs` | `digest`, `digest_with`, `differing`, `ids_in`, `unknown_goes`, `spawn_shared`, `REPAIR_TRIES` |
| `crates/app/src/world.rs` | `WorldLink`: between the addon's world lines and the session's world messages, on host and client; `check_request`, the reach limits, `WorldStats` |
| `crates/app/src/desync.rs` | `Obs` (a look from `hlamp_wobs`), `compare`, `revivable`, the tolerances |
| `addon/hlamp/scripts/vscripts/hlamp_story.lua` | the addon's story cues (`WCUE`, `hlamp_wcue`, `hlamp_wact`) and the world's look each tick (`pollWorld`, `scanWorld`, `worldThink`), a module of `hlamp_main.lua` (P-5) |
| `addon/hlamp/scripts/vscripts/hlamp_world.lua` | the addon's shared world itself: the flag bits (`WF_*`), the shared classes (`SHARED`), what a client's game must not run (`CLIENT_DISABLE`, `CLIENT_REMOVE`, `RANDOM_LOGIC`), the per-map key tables (`S.MAP_KEYS`), the world state (`S.world`, `W`, `assign`), the listing (`hlamp_wlist`, `WENT`, `WLIST`, `hlamp_wids`, `hlamp_wready`, `hlamp_wid`) and a client's guards and held constraints, a module of `hlamp_main.lua` (P-5) |
| `addon/hlamp/scripts/vscripts/hlamp_doors.lua` | the addon's doors, buttons and triggers (`DOORS`, `PRESS`, `TOUCH`, `applyDoor`, `applyPress`, `touchRequest`, the trigger stand-ins) and the helpers the later modules share (`hookOut`, `by`, `within`, `playerPoints`), a module of `hlamp_main.lua` (P-5) |
| `addon/hlamp/scripts/vscripts/hlamp_mechanisms.lua` | the addon's puzzles (`w.puz`, hacking plugs, the console, wire paths, wheels and handles, fences) and the per-entity commands (`hlamp_wset`, `hlamp_wmove`, `hlamp_wspawn`, `hlamp_wdo`, `hlamp_whook`, `hlamp_winfo`), a module of `hlamp_main.lua` (P-5) |
| `addon/hlamp/scripts/vscripts/hlamp_repair.lua` | the addon's side of the desync repair (`hlamp_wobs`, `WOBS`, `hlamp_wrevive`, `hlamp_wkill`, `hlamp_wdesync`), a module of `hlamp_main.lua` (P-5) |
| `addon/hlamp/scripts/vscripts/hlamp_cause.lua` | who caused a change (`byPlayer`, `watchCauses`, `localPlayer`) and the commands that act as the player or the world (`hlamp_wtest`, `hlamp_wout`, `hlamp_wnamed`, `hlamp_wturn`), a module of `hlamp_main.lua` (P-5) |
| `addon/hlamp/scripts/vscripts/hlamp_props.lua` | the addon's physics props (modes, `WCLAIM`, `WMOVE`, `WREST`, `hlamp_wown`, `hlamp_wride`, `hlamp_wthrow`, `hlamp_wpush`, `hlamp_wbreak`, `hlamp_wprops`, drift, ties and glass), a module of `hlamp_main.lua` (P-5) |
| `addon/hlamp/scripts/vscripts/hlamp_npcs.lua` | the addon's enemies (`WNPC`, `hlamp_wnpc`, `KINDS`, puppets and copies, looks, what they carry, grenades, shots and throws on them), a module of `hlamp_main.lua` (P-5) |
| `addon/hlamp/scripts/vscripts/hlamp_barnacles.lua` | the addon's barnacles (HM-353): the client's padding and hits (`S.barnThink`), the host's damage (`S.barnHurt`), the host's death on a client (`S.barnState`), letting go on respawn (`S.barnLetGo`) and `hlamp_wbarnacle`, a module of `hlamp_main.lua` |
| `addon/hlamp/scripts/vscripts/hlamp_items.lua` | the addon's resin (`hlamp_resin_add`, `hlamp_resinq`, `hlamp_wresin`) and weapons found in the world (`S.WEAPON`, `hlamp_wtake`, `hlamp_wvanish`, `hlamp_wweapons`), a module of `hlamp_main.lua` (P-5) |
| `addon/hlamp/scripts/vscripts/hlamp_core.lua`, `hlamp_players.lua`, `hlamp_commands.lua` | the helpers and state every module uses, the avatars and the think (which runs `S.worldThink`), and the check commands; see [The addon](../../addon/README.md), "Modules", for every module |

Tests (`cargo test -p hlamp-net` and `cargo test -p hlamp`, no game or Steam
needed):

- `crates/net/tests/world.rs`: host and clients over the local transport.
  Clients converge on a good and a bad simulated network (the bad one
  must really lose and reorder packets); each of their 600 scripted rounds
  lasts about 1 ms, pumped without a timed wait; a request comes
  back as the host's result; another generation's request is dropped; each
  change reaches a client once; a restate and a hurt go to one player only;
  only the owner's motion goes through; level changes, checkpoints and
  loading; snapshots, partial snapshots and late joiners; a digest finds a
  desync and the repair comes back; resin is counted once and reaches
  everyone, and a reloaded map's resin doesn't count twice.
- `crates/app/tests/world.rs`: two apps on fake game consoles. The client
  matches the host's entities; untouched props rest where the host's do;
  host changes reach the client and nothing comes back; a moving prop is
  the host's place at the client's playback time; only the client's player
  drives the host; doors, buttons and triggers; a prop the client takes
  rests the same in both; enemies follow the host and hits go both ways; an
  activator-only output reaches one game; every player gets all resin
  found; a repair the client's game refuses is named as stuck. That last
  test sets `Config::repair_grace` and `Config::digest_every` (the client's
  grace and the host's digest interval, `REPAIR_GRACE_MS` and
  `DIGEST_EVERY` in play) to 300 ms and 250 ms, and counts look passes
  instead of sleeping, so it takes about 3 s instead of 19 (HM-224).

The [In-game check](check.md) and [bots and chapter runs](bots.md) test the
shared world in the real game.

## Decisions

- **Host authority.** Only the host's game runs shared logic, AI and the
  story; clients ask and show. Two games running the same logic would
  disagree sooner or later, and nothing could say which is right.
- **Whole state with a version, not events.** Duplicates, late copies,
  snapshots and repairs all use the same rule (take it only if newer), so
  nothing is applied twice and a lost message is made good by the next.
- **Fixed point everywhere,** so a resting prop is the same number in every
  game and the digest can compare exactly.
- **Only the player's own doings become requests** (HM-41). Otherwise a
  client's own map logic or physics would drive the host, the reverse of
  host authority; everything else is drift and is put back.
- **Whoever holds a prop simulates it,** so it feels right in their hands,
  and the rest it comes to is what every game takes.
- **Match by class, name and place, never guess.** A wrong match would
  silently tie two different entities together; a leftover is reported.
- **Find drift with a digest, not by sending everything.** 32 bucket hashes
  every 2 s cost little; only differing buckets are sent again.
- **Each game keeps its own debris and ragdolls,** which nobody can interact
  with in a way that matters, rather than streaming them.
- The rules were set in the shared-world project's design doc
  ([P-1's history](../projects/P-1-history.md)) and measured in
  [puzzles and physics](../research/puzzles-and-physics.md),
  [enemies](../research/enemies.md) and [chapter](../research/chapter.md).

## History

- HM-26 (2026-12-10): entities matched by class, name and place.
- HM-29 (2026-12-10): the shared world core: host-owned state, ids,
  versions and generations, protocol 3.
- HM-30, HM-33 (2026-12-10): doors, buttons, triggers and the chapter's
  puzzles are shared.
- HM-31 (2026-12-10): physics props: whoever holds one moves it.
- HM-32, HM-52, HM-53, HM-55 (2026-12-10): enemies: the host's AI, puppets
  with its look, shots by body part, scripted animations.
- HM-35 (2026-12-10): a late joiner gets the world as it is.
- HM-40 (2026-12-10): the desync digest and repair.
- HM-41 (2026-12-10): only a player's own doings become requests; the host
  checks them.
- HM-43 (2026-12-11): every player gets all resin found.
- HM-44, HM-74, HM-79 (2026-12-11): tied props: boards stay nailed, a lid's
  swing is the host's, only the host's `LOOSE` unties a copy.
- HM-45 (2026-12-11): break pieces and ragdolls stay each game's own.
- HM-51 (2026-12-11): story cues play from the host's game.
- HM-98 (2026-12-11): the repo moved to the top level; the code moved with
  it.
- HM-92, HM-95, HM-96, HM-97 (2026-12-12): Combine fences, manhacks,
  Combine grunts and citizens are shared.
- HM-120 (2026-12-13): scripted props and stand-ins (`npc_furniture`,
  `generic_actor`) are shared: puppets play the host's sequences.
- HM-110 (2026-12-12): a client's player can't set off object-only triggers
  or hurt the host's player.
- HM-119 (2026-12-12): a difference the repair gives up on is named as
  stuck and fails the run.
- HM-147 (2026-12-13): this page was written as the Shared world page of
  the living docs.
- HM-136 (2026-12-13): `crates/net/tests/world.rs` checks that a level
  change read in the same pump as the new map still says which map it
  leaves.
- HM-114 (2026-12-13): clothing on a map corpse or an enemy is never
  listed as a shared entity, so each game's random jacket no longer
  leaves the host's without a partner.
- HM-182 (2026-12-13): the files table names the module that holds resin
  and found weapons (`hlamp_items.lua`) and the core modules.
- HM-223 (2026-12-14): the convergence tests' scripted rounds pump
  without a timed wait, since a 1 ms wait lasts a 15 ms timer tick on
  Windows: the bad-network test went from 19 s to 2 s, the good one from
  9 s to under 1 s. The bad-network test also checks that packets were
  lost and reordered.
- HM-355 (2026-12-16): background events play from the host's logic in
  every game: animated props, particles and sparks, wired lights,
  `func_brush`, `func_rotating` and `env_shake` are story cues, the 3D
  skyboxes' wiring is read too, and `npc_proxy` is never listed.
- HM-360 (2026-12-17): doors open the same way in every game: the way a
  door turned goes with its state and with a client's request.
- HM-361 (2026-12-17): the snark in its jar is one snark in every game
  (a client's own, driven by the host's cues: woken, tapped, fed), and
  turning the refuge's tripod camera turns it in every game (`point_grabbable`
  is a puzzle of kind `aim`).
- HM-375 (2026-12-17): a client that joins just after the host's map
  loaded gets every entity the host made since its listing: the host
  states written as its game becomes ready go out in chunks the game
  confirms, so none are dropped. `crates/app/tests/world.rs` checks it
  with a client game that runs 250 commands a frame.
- HM-376 (2026-12-17): logic our game lost by itself waits the repair
  grace for the host's removal before it is named stuck, and a prop no
  constraint holds is kept within 0.04 of its rest in every game (was 0.1,
  so two games could sit 0.2 apart).
