# Enemies on clients: can a client's game show the host's enemies?

history: see docs/systems/shared-world.md

Research for P-1 m3 (see `docs/projects/P-1-history.md`, "m3 plan" and the
Decisions entry "Enemies are kept in sync"), ticket HM-27. The design asks
for every player to see the same enemies: the host's AI decides, and every
other game shows the same enemies in the same places, moving the same way,
taking the same damage and dying the same way. The game runs its AI in every
copy, so the question is whether a client's copy can be stopped from
thinking and made to follow the host's.

**Short answer.** Yes for where an enemy is, which way it faces, its health
and its death; only partly for how it moves its body. A client can stop an
enemy's AI (one at a time at spawn, or all at once with `ai_disable 1`), but
a stopped enemy also stops animating: it slides along as a statue. What
does animate while its AI is stopped is a `prop_dynamic` with the same
model, playing named animations. So the recommendation (below) is a
**puppet**: on a client each enemy is drawn by a `prop_dynamic` that follows
the host's numbers and plays the animation that matches the host's state,
while the client's own copy of the enemy stays stopped, hidden, as the thing
the player's shots hit. Two things are left open for HM-32 and the gate:
getting the host's enemies to go after the other players (nothing tried
here made a zombie attack a stand-in target), and how the puppet looks in VR.

Every claim names the run that showed it (`s1` to `s43`). Each run is a
script of console steps in `docs/research/enemies-runs/`, run on 2026-12-10
by the `entdump` tool (`crates/README.md`) in a game started without VR the
quiet way (`hlamp_check::game`), with cheats on, using the research probe
`addon/hlamp/scripts/vscripts/hlamp_enemies.lua` (`addon/README.md`). The
console logs stay out of the repo; the numbers below are copied from them.
Most runs are in `a2_pistol`, the chapter 2 map with zombies at load
(`docs/research/chapter.md`); the Combine soldier is spawned there.

## How it was measured

- **One game stands in for two.** In each run a real enemy (the "host's")
  is copied onto other entities in the same game, the way a client would
  copy it: `hle_mirror` samples the source 30 times a second (as the host
  would send it), keeps the copy 0.1 seconds behind and moves it between
  samples (as a client would smooth it), and copies chosen animgraph
  parameters. Each second it prints how far the copy is from the source
  (`err`, minus the fixed side offset that keeps them apart), how far the
  copy moved on its own between frames (`drift`), and how much each one's
  eye point moved relative to its origin (`smov` for the source, `dmov` for
  the copy): a body that animates moves its eyes, a statue doesn't. That is
  how "does it animate" was judged without a picture.
- **No pictures.** The game's `screenshot` command reported a file in s3
  but none was written in a game with no window. So how a puppet looks is
  judged only by these numbers here, and by eye at the gate. (HM-65: a
  quiet game started with `HLAMP_QUIET_WINDOW=1` draws into a window on the
  hidden desktop, and its `jpeg_screenshot` pictures are real; with
  `-nowindow` they are blank. A probe run copies them out of the game's
  folder while the game still runs, found by name, as `pair --shots` does;
  after the run they were gone.)
- **Re-running.** `cargo run -p hlamp-check --example entdump -- --script
  docs/research/enemies-runs/s11.txt --out <a folder outside the repo>
  --tag s11`, then search the log for `HLEMIR`, `HLEW` and `HLEOUT`.

## What the host can read from VScript

The script API in this build (s1, the `hle_api` listing of every class
table, and `hle_methods` on a zombie and a bullseye in s3):

| Want | What exists | Result |
| --- | --- | --- |
| Position, angles | `GetAbsOrigin`, `GetAnglesAsVector` | Works (every run). |
| Health | `GetHealth`, `GetMaxHealth`, `IsAlive` | Works (s2, s7). |
| Animation: sequence | `GetSequence` | **Useless for these enemies.** It returns a name, and for a zombie it is always `zombie_classic_ragdoll`, standing or walking; a walking Combine soldier reports `idle_rifle_lowered` (s2). |
| Animation: cycle | `GetCycle` | Always 0 (s2, s3). |
| Pose parameters | `SetPoseParameter` only | No getter exists (s1). |
| AI state, activity | none | No `GetNPCState`, `GetActivity` or move type (s1, s2: `nil`). |
| Animgraph parameters | `GetGraphParameter(name)` | **Works.** Gives a value for names the enemy's animgraph has and `nil` otherwise (s3: `b_walking=true`, `b_melee=false`, `b_walk=nil`). |
| Where it is going | `NpcNavGoalActive`, `NpcNavGetGoalPosition` | Readable (s3, s9). |

Half-Life: Alyx's enemies are driven by **animgraphs**, not by sequences, so
their animation state is the animgraph parameters the AI sets. There is no
call that lists them, so the names were read out of the game's own
animgraph files (`animgraphs/zombie_classic.vanmgrph_c` and the others in
the game's VPK, decompressed offline). The ones that matter:

- **Zombie** (`npc_zombie`): `b_walking`, `b_sprinting`, `b_melee`,
  `b_swat`, `e_swat_direction`, `b_rage`, `b_can_see_enemy`,
  `b_aiinterrupt_flinch`, `e_aiinterrupt_flinch_location`,
  `b_aiinterrupt_shove`, `e_shove_direction`, `b_animate_death`,
  `e_animate_death_hit_location`, `b_on_fire`, `b_stunned`, `b_door_bash`,
  `b_ragdoll_recovery`, `e_ragdoll_recovery_direction`, `b_trip`,
  `b_act_busy`, `e_act_busy_type`, and the hit inputs `b_Hit_Trigger`,
  `f_Hit_Heading`, `f_Hit_Strength`, `i_Hit_Bone`, `v_Hit_Direction`,
  `v_Hit_Offset` (about 50 in all, many for the reviver variant).
- **Headcrab** (`npc_headcrab`, graph `headcrab_classic`): `b_walking`,
  `b_running`, `b_ranged_attack`, `b_crawl`, `e_crawl_direction`,
  `b_burrowed`, `b_burrow_in`, `b_burrow_out`, `b_ceiling_wait`,
  `b_ceiling_detach`, `b_ceiling_fall`, `b_ceiling_land`, `b_hug_player_face`,
  `b_threat_display`, `b_turn_90_left`, `b_turn_90_right`, `b_injured`,
  `b_animate_death`, flinch and hit inputs (about 35 in all).
- **Combine soldier** (`npc_combine_s`, model `combine_grunt`, graph
  `combine_soldier_new_content_procedural`): `b_walking`, `b_strafe`,
  `b_crouch`, `f_crouch`, `b_aim`, `b_firing`, `f_firing_speed`, `b_reload`,
  `b_throw_grenade`, `b_melee`, `b_combat`, `b_cower`, `b_signal`,
  `e_signal_options`, `b_stagger`, `e_stagger`, `b_injured`,
  `f_injured_severity`, `e_weapon`, `f_enemy_distance`, `f_enemy_heading`,
  `v_moving_look_target`, `b_animate_death`, `b_animate_explosive_death`,
  hit inputs and more (about 60 in all). Reading these on a live Combine soldier
  was not done (see "What wasn't tried").

`GetVelocity` read 0 on standing enemies (s2); on moving ones it wasn't
checked, and the host doesn't need it: two positions a known time apart give
the speed.

## Stopping a client's copy of an enemy

| Way | AI stops? | Animates? | Holds where it is put? | Takes hits? | Run |
| --- | --- | --- | --- | --- | --- |
| Spawn with `sleepstate 3` (asleep until woken) | Yes: never moved or turned in 12 s while an awake zombie next to it did | **No**: its eye point didn't move at all for 12 s | Yes, `drift` 0 | Yes: `OnDamaged` and `OnDamagedByPlayer` fired, health 45 to 35, still asleep afterwards | s4, s12, s13 |
| `ai_disable 1` (every NPC at once) | Yes: a zombie froze mid-turn and resumed on `ai_disable 0` | **No**: every NPC's eye point froze | (not measured) | (not measured) | s4, s23 |
| Its AI left on, enemies made neutral (`SetRelationship ... D_NU`), moved every frame | No | Yes, but it fights us | Yes, `drift` 0 | (yes, it is a normal NPC) | s5, s11, s12 |
| `Wake` input on a sleeping one | Wakes it (it then walked off with its own AI) | | | | s4 |
| `npc_freeze` | `Unknown command` in this build | | | | s4 |
| `AddOutput sleepstate 3`, `SetSleepState 3` on an awake one | No: `AddOutput` only takes outputs here ("fired with bad string"), and the zombie given `SetSleepState` kept animating | | | | s23 |

So an enemy can be put to sleep **only when it is spawned**; one already in
the map keeps thinking unless the whole game's AI is switched off with
`ai_disable 1` (a cheat command). Either way the stopped enemy is a statue.

Leaving the AI on doesn't work either. The copy's own AI keeps writing its
own animgraph parameters over ours: `b_can_see_enemy` read back `false`
right after we set it `true` (s5), and the copy's `b_walking` read `true`
for the last 12 seconds of s11 while the source's read `false`. Moved every
frame, the copy thrashes: its eye point moved 40 to 440 units a second
against the source's 11 to 57 (s12), that is, it twitches and turns on the
spot. Sending it after the host's position with its own pathfinding instead
(`hle_steer`, s13) couldn't be judged: the source zombie didn't move in that
run, and zombies were slow to start walking at all when told to (`s9`: 3
seconds before the first step, then stuck walking in place after 60 units).

## A puppet: `prop_dynamic` with the enemy's model

A `prop_dynamic` with `models/creatures/zombie_classic/zombie_classic.vmdl`:

- **Animates while every NPC is stopped.** Spawned with
  `DefaultAnim zombie_classic_run_n_alt_03`, its eye point kept moving in a
  loop for the whole run (s21), and kept moving after `ai_disable 1` froze
  both zombies next to it (s23).
- **The `SetAnimation` input plays a named animation once** and holds its
  last frame (`zombie_classic_attack_a_01`: the eye point moved for about 3
  seconds, then stayed put; s21). Lua `SetSequence` only sets the frame: the
  puppet reported the new sequence name but didn't move (s21 on a sleeping
  zombie; s22 on the puppet, `dmov` 0 in every second it wasn't being
  turned, with the run animation set). So a puppet is animated with the `SetAnimation` and
  `SetDefaultAnimation` inputs, not `SetSequence`.
- **Follows exactly.** Moved every frame from samples 0.1 seconds old, it
  never moved on its own (`drift` 0) and stayed 2.5 to 3.5 units behind a
  walking zombie on average, 6.3 at most (s22). A sleeping zombie moved the
  same way was just as close (s11, s12, s22): mean 1.8 to 3.7, at most 7.3
  units. The distance is the 0.1 seconds of lag at a zombie's walking pace
  (25 to 30 units a second), not jitter.
- **Knows it was hit, not how hard.** `TakeDamage` on it fires `OnTakeDamage`
  and `OnHealthChanged` with the player as activator, but its health stays
  where it was, even after `SetMaxHealth 100` and `SetHealth 100` (s22); the
  `health` keyvalue doesn't stick (s13: health 0). A drum thrown at it fired
  nothing (s13, s22). Bullets weren't tried (no gun without VR).
- **Animation names** are in the model. Some found in its file:
  `zombie_classic_stand_idle_aware_01` to `_06`,
  `zombie_classic_stand_idle_unaware_01` to `_06`,
  `zombie_classic_stand_idle_raging`, `zombie_classic_attack_a_01`, `_b_01`,
  `_c_01`, `zombie_classic_run_n_alt_03`, dozens of `zombie_flinch_*` and
  `zombie_death_*`. A plain walk was not found by name; HM-32 looks each one
  up in the game (`CBodyComponent:LookupSequence` exists).

What a puppet can't do by itself: it has no animgraph (every animgraph
parameter reads `nil` on it, s5), so the host's state is turned into a
named animation on the client, by a table per enemy kind (for a zombie:
`b_walking` to a walk, `b_sprinting` to a run, `b_melee` or `b_swat` to an
attack, `b_aiinterrupt_flinch` to a flinch picked by
`e_aiinterrupt_flinch_location`, otherwise an idle). It will look close,
not identical: attacks start when the host's parameter flips, up to one
sample late, and blends between animations are lost.

## Damage a client deals

- **On a real NPC** (awake or asleep), the outputs say who hit it and the
  health says how much: `TakeDamage` of 10 from the player fired
  `OnDamaged` and `OnDamagedByPlayer` (activator `player`), health 45 to 35
  (s7, s13). `RedirectOutput` hooks these from Lua.
- **A thrown object** counts too: a drum launched at a zombie fired
  `OnDamaged`, `OnHalfHealth` and `OnDeath` with the `prop_physics` as
  activator (s7). The thrower isn't named, but the client knows its own
  player was holding it.
- **The `entity_killed` game event** exists and carries `entindex_killed`,
  `entindex_attacker`, `entindex_inflictor` and `damagebits` (s7, s22).
  `ListenToGameEvent` accepts any name; it gave id 0 for `entity_hurt`,
  `npc_hurt`, `weapon_fire`, `bullet_impact`, `npc_death` and others, and
  none of those fired when damage was done (s2, s7), so they are taken as
  not existing in this build.
- **The host can apply it**: `TakeDamage(CreateDamageInfo(inflictor,
  attacker, force, position, amount, type))` lowered a zombie's health by
  the amount and fired the same outputs (s7, s13, s22). The attacker on the
  host is its own player or nothing, since the other players aren't players
  in the host's game.
- Grenades were not tried: without VR nobody can arm one.

So damage works as the design says. Each client keeps its own copy of the
enemy as the thing that is hit (stopped, so it never acts) and reports
`damage <id> <amount> <type>` from its `OnDamaged` output and health change;
the host applies it and reports the new health to everyone; each client sets
its copy's health back to the host's (`SetHealth`), so a copy never dies by
itself.

HM-53 changed the thing that is hit: the stopped copy doesn't move, so a
shot at where the player sees the enemy (the puppet) missed it. The puppet
is now solid and takes the shots; see "Shots (HM-53)".

## Death and ragdolls

- An awake NPC that dies becomes a `prop_ragdoll` **with the NPC's name**
  (s2: `z1`, s7: `zd`), so it can be found by the same name or id.
- A sleeping NPC killed by `TakeDamage` fired `OnDeath` and `entity_killed`
  but left **no** `prop_ragdoll` behind (s22). Whether the game drew one on
  its own side isn't known (no picture).
- A `prop_ragdoll` spawned with the zombie model falls and settles: spawned
  at height 400, it lay at 346, 50 units from where it started, 3 seconds
  later (s22).
- Ragdolls are physics in each game, so they won't land the same way in two
  games. The ragdoll itself doesn't need to be the same, only the death: on
  the host's death message a client removes the puppet and its stopped copy
  and spawns a ragdoll where the puppet stood.

## The host's enemies and the other players

The host's AI only knows its own player. For an enemy to go after another
player it needs something in the host's game to treat as that player.

- **NPCs fight NPCs.** A Combine soldier and a zombie spawned near each
  other fought at once: the zombie was dead within 5 seconds of being
  spawned and the soldier went from 70 to 30 health (s2). A zombie went for a soldier 1 second after
  the soldier appeared (s18).
- **The player without VR is ignored.** With `notarget` off, a zombie took
  no notice of the player standing 100 units from it for 12 seconds (s6).
  So without VR the host's own player can't be the test target either.
- **`npc_bullseye` (the usual stand-in) didn't work for zombies.** Told to
  hate a bullseye with `SetRelationship` or an `ai_relationship` entity, a
  zombie never attacked it in five runs: s3 and s4 (floating, 40 units up),
  s5 (it saw it after about 13 seconds, `b_can_see_enemy` and `b_rage`
  true, but never walked to it), s18 and s19 (on the floor). With
  `UpdateEnemyMemory` it became enraged and then walked away (s20). A
  Combine soldier didn't shoot one either (s19).
- **A Combine soldier told to hate a floating bullseye with
  `SetRelationship` closed the game** about 2 seconds later, in all four
  runs that did it (s14 to s17); with an `ai_relationship` entity instead it
  didn't (s19). The cause wasn't found; HM-32 should avoid that call.
- **A hidden sleeping Combine soldier** (`sleepstate 3`, `rendermode 10`)
  was ignored by a zombie 200 units away for 20 seconds (s20).

So **this is not solved yet.** What HM-32 should try, in order: an awake
stand-in of a kind the enemies already hate, kept on the avatar and made
non-solid and unseen; then the same with the tester's real VR player as the
reference (the AI may need a real player to notice anything, which the
no-VR games can't show). Damage the stand-in takes would go to that
player's game as a request, as the design says.

## Console cost

From the host, one line per enemy per update, such as
`HLAMP 3 NPC id=12 p=1234.5,-567.8,336.1 y=180.0 a=walk hp=45` (about 60
characters); to each client, one command per enemy per update, such as
`hlamp_npc 12 1234.5 -567.8 336.1 180.0 walk 45` (about 45 characters, 7
arguments), joined with `;` into one packet per update. Against HM-12's
measured limits (`docs/research/hla-modding.md`, "Console throughput"):

| 10 moving enemies | Per second | Measured limit |
| --- | --- | --- |
| Host lines at 30 updates a second | 300 lines, about 18 KB | 18,000 lines a second printed with none lost |
| Client commands at 30 updates a second | 300 commands in 30 packets of about 450 characters | 1,024 commands per frame; 5,000 a second steady; 10 commands joined per packet at 180 packets a second all arrived |
| Together with 10 players' poses at 30 | 600 commands a second | same |

That is about 10 commands per frame against a limit of 1,024, and each
command far under the 510-character and 62-argument limits. Updates only
need to be sent for enemies that moved or changed, and 20 a second is
likely enough for zombies, so the real cost is lower. Moving 30 props a
frame costs about 0.03 ms (HM-12). Console traffic is not a limit for
enemies.

## Recommendation

1. **Host:** enemies think only in the host's game. For every shared enemy
   the host sends, 20 to 30 times a second while it moves or changes:
   position, yaw, health and an animation state worked out from its
   animgraph parameters (per kind; for a zombie `b_walking`,
   `b_sprinting`, `b_melee`, `b_swat`, flinch and death parameters). It
   sends a death message once, and applies damage requests from clients
   with `TakeDamage`.
2. **Client, each enemy:** its own copy is stopped and hidden, and a
   `prop_dynamic` puppet with the same model draws it, moved every frame
   between the host's samples (about 0.1 seconds behind) and animated with
   `SetAnimation`/`SetDefaultAnimation` from a table mapping the host's
   state to the model's animation names.
   - Enemies the client spawns itself (templates, `npc_template_maker`,
     ids from the host) are spawned with `sleepstate 3`.
   - Enemies placed in the map are already awake when the addon starts. The
     tested way to stop them is `ai_disable 1` on the client, which stops
     every NPC at once (barnacles and `npc_furniture` included, to be
     checked against the chapter's scripted scenes in HM-32 and HM-36). The
     other way, not yet tried, is to remove each one at map load and spawn
     a sleeping copy with the same class, name, model and place (HM-26's
     id matching already lists them).
3. **Hits:** the stopped copy, standing where the puppet stands, is what the
   client's shots and thrown objects hit. Its `OnDamaged` output and health
   change become a damage request to the host; the host's new health comes
   back and is set on the copy, so it never dies on its own.
4. **Death:** on the host's death message, each client removes the puppet
   and the copy and spawns a `prop_ragdoll` with the model where the puppet
   stood. Ragdolls are not synced after that.
5. **Other players as targets:** open (see above); HM-32 starts there, and
   the gate checks it in VR.

If the puppet turns out not to look right in VR, the fallback is the
stopped copy alone (statue-like, but in the right place with the right
health and death), which every number here already supports, and the gate's
tester judges whether that is acceptable.

## What can be shared, for the tester at the gate

- **Shared exactly:** where each enemy is (within a few units, 0.1 seconds
  late), which way it faces, its health, and when it dies.
- **Shared approximately:** what it is doing (walking, running, attacking,
  flinching, idle), as a matching animation from the model on a puppet. Not
  shared: the exact blend of the host's animation, head and arm aiming, and
  where its ragdoll comes to rest.
- **Shared since HM-32:** enemies going after and hitting the other
  players' avatars (see "As built" below).

## What wasn't tried

- Grenades against enemies (no hands without VR). Bullets: no gun fires
  without VR either (s29, s31); HM-53's shots are a traced ray plus
  `TakeDamage` with the bullet's damage type, see "Shots (HM-53)".
- Reading animgraph parameters on a live Combine soldier, and a soldier
  that walks or shoots as a source for copying.
- Two separate games joined by the app: the copying here was inside one
  game, with the network's sampling and delay imitated in Lua. The bad
  network mode of HM-39 should be used when HM-32 builds it.
- How `ai_disable 1` affects the chapter's scripted scenes, barnacles and
  `npc_furniture`.

## As built (HM-32)

What HM-32 built from this research, and what its runs measured
(`hlamp-bot pair --map a2_pistol --enemies`, two quiet games on one PC,
plain and with `--net bad`).

**Which enemies.** Zombies (`npc_zombie*`) and headcrabs (`npc_headcrab*`),
the kinds chapter 2's first map has (`hlamp_net::enemies::ENEMIES`). Other
kinds come with the campaign in m4. Barnacles stay as they are: each game's
barnacle eats whatever is under it in that game, and its health is shared
like any other entity's (an `npc_barnacle` grabbed the check's first zombie
in `a2_pistol` at 711,665, which is why the check walks it elsewhere).

**The host.** Every 0.05 s the addon sends each living enemy's place and an
animation code (`WNPC`: idle, walk, run, attack, second attack, flinch,
threat), read from the animgraph's parameters and, while scripted, from its
speed (under a scripted schedule `b_walking` stays false). The app sends
them as MOTION, the same unreliable newest-wins messages as props, with the
code in every message (`anim`, 2 bytes, so a lost message never leaves a
client on a stale animation). Health and death are STATE, reliable and
versioned, so a late joiner gets a dead enemy as dead.

**The client.** Each map enemy is replaced by a sleeping copy
(`sleepstate 3`) with the same class, name and model, hidden
(`rendermode 10`; traces with `MASK_SHOT` still hit it), and its health is
the host's plus 100000, so it never dies by itself. A `prop_dynamic` puppet
with the model plays the named animation for the code the host sent, moved
through the host's samples 100 ms late, like props. A hit on the copy (its
damage output, with the player as cause) is one request carrying the damage
it saw; the copy's health goes back to its padded value. The host lowers
its enemy's health by exactly that amount (the game drops a second
`TakeDamage` on an enemy in the same moment, so only the killing blow is
real damage). The host's death reaches every game as STATE: each client
spawns a ragdoll where its puppet stands, and removes the puppet and copy.
Enemies a client's map would spawn stay unspawned (its makers are off); the
host's spawns arrive as spawn messages.

**Nothing in a client's world hurts a copy (HM-49).** The padding wasn't
enough: in the chapter run a client's copy of `a2_pistol`'s fence zombie
(`npc_zombie_spawning_a`) took 100 damage from something in the client's
own game and was gone for the rest of the map, with the energy gun clip it
carries. A blow bigger than the padding (`hlamp_wdamage <id> 1000000` in
the client's game) killed a copy there: the zombie let its headcrab go and
its look changed, while the host's zombie lived on. So a client's copy now
gets the same damage filter as HM-48's crates (`S.guard`: damage only from
our own player, whose hits are still sent to the host). Nothing else in the
client's game changes its health, so only the host's state kills it. That
fence zombie is the one the map feeds to `barnacle_with_resin` (its
`OnKilled` says "zombie_barnacle_killed"), and each game keeps its own
barnacles. So a client also tells every barnacle to ignore each enemy class
it has a copy of (`SetRelationship <class> D_NU 99`, sent again for
barnacles a template makes later). In the host's game a zombie made under
that barnacle was eaten, and one made there after the same input lived on.
A copy left still under the client's barnacle wasn't grabbed in the runs,
so what took the copy in the chapter run wasn't seen again. Checked with a
route (`hlamp-bot chapter --route`) that hurts the fence zombie's copy in
the client's game: with the filter, no hit, no headcrab and no difference;
the client's player's own hit still went to the host and was applied.

**Templates.** Clients take out the map's spawn templates (HM-29), and an
enemy needs none: a spawned enemy is drawn by a puppet, which needs only
the class and model the spawn message carries. Per kind: enemies need only
the model; props and breakables need the full entity the host sends
(HM-31); `point_template`s that spawn logic stay on the host.

**Enemies and other players.** The host's game knows only its own player,
so the addon chases for its AI: every 0.25 s each enemy within 768 units of
another player's avatar, and nearer to it than to the host's own player, is
sent after it with an `aiscripted_schedule` (schedule 2, run to the goal
entity; the enemy's name is made unique for a moment because the schedule
finds it by name) to an `info_target` kept at the avatar's feet. In reach
(72 units for a zombie, 96 for a headcrab) it faces the avatar and plays
its attack (`b_melee` or `b_ranged_attack`); 0.6 s later, if the avatar is
still within 1.5 times the reach, the hit counts (`WNPCHIT`): the host
sends that player `Hurt` and their game takes the damage on its own player
(`WHURT`, 10 for a zombie, 5 for a headcrab). The avatar itself is never
hurt or killed.
HM-66: from HM-63 until HM-66 a checks-only command was also registered as
`hlamp_whurt`. The game keeps the last command registered under a name, so
`Hurt` reached the client's game but was read as "hurt the shared entity
numbered like the damage", and the client's player never lost health. The checks-only command
is now `hlamp_wdamage`. No two console commands of the addon may share a
name.

**Measured** (both runs passed):

| | plain | `--net bad` |
|---|---|---|
| map enemies drawn by puppets, distance from the host's | 6, 0.01 units | 6, 0.01 units |
| zombie walking to the client's avatar | 93 units | 94 units |
| puppet's distance from the host's path, mean / worst | 0.1 / 2.3 units | 0.1 / 1.2 units |
| samples with the host's animation | 23 of 23 | 22 of 22 |
| client player's health after one hit | 100 -> 90 | 100 -> 90 |
| five hits of 10 on a 45-health zombie | 5 requests, one death | 5 requests, one death |
| ragdoll in both games | yes | yes |

The client's copy stayed alive through all five hits, and the host's zombie
died once, on the fifth.

## Looks and exact animation (HM-52)

The tester reported that enemies in a client's game look nothing like the
host's: first their **models**, then their animation. Runs `s24` to `s28`
(same tools as above; `hle_look`, `hle_lookall`, `hle_lookcopy`,
`hle_kidcopy`, `hle_parentof`, `hle_anim` and `hle_puppetanim` were added to
the probe for them).

### Why they looked different

Half-Life: Alyx picks each zombie's look when it spawns, separately in
every game, and HM-32's puppet copied none of it:

| What | Read from a script? | Set on another entity? | Run |
| --- | --- | --- | --- |
| Body parts (heads, clothes, damage) | Yes, as the **mesh group mask**: `GetMaterialGroupMask` (a 64-bit number; zombies read values such as `6478392321118212`, a different one per zombie). There is no `GetBodygroup` or `GetSkin` in this build (s24: `nil`; none in `server.dll`'s script names either). | Yes, but only from the game's own 64-bit value: the mask is a userdata (exact as text, with `SetBit`, `ClearBit`, `IsBitSet`, no arithmetic), and `SetMaterialGroupMask` refuses a number or a string ("Parameter type mismatch"). Taking the puppet's own mask and setting or clearing each of its 64 bits to the host's, written in decimal, read back exactly the zombie's mask (`6478392321118212`, `6478392321120256`) | s24, s28 |
| Material group (its "skin") | `GetMaterialGroupHash` (`1790905671` on every zombie in `a2_pistol`; a fresh `prop_dynamic` reads `0`) | `SetMaterialGroupHash`: read back equal | s24 |
| Scale, colour | `GetModelScale` (1 on all), `GetRenderColor` (white on all) | `SetModelScale`, `SetRenderColor` | s24 |
| Clothing the model attaches | `GetChildren`: a `prop_dynamic` with `zombie_jacket.vmdl` on some zombies and not others, parented to the zombie and following its bones. A `prop_dynamic` puppet gets its own random jacket the same way (s24, s25: 2 of 5 puppets had one) | A `prop_dynamic` with the same model attached with `FollowEntity(puppet, true)` (bone merge) sits exactly where the model's own jacket sits (offset -2.3,-2.4,-12.3 on both, s25); `SetParent` alone doesn't follow the bones | s24, s25 |
| Other children | `item_hlvr_clip_energygun` (an item it drops, HM-35), `xen_foliage_bloater` (a map entity of its own), and two invisible helpers (`TeleportBuffer`, `ai_foot_sweep`) | Not part of the look | s24 |

There was a second cause: the client's hidden copy is hidden, but clothing
attached to it is a separate entity and was still drawn, a jacket standing
in the copy's frozen pose next to the puppet.

### Exact animation: what was tried

**(A) The host's exact sequence and frame.** Not possible. On a live zombie
`GetSequence` still reads `zombie_classic_ragdoll` and `GetCycle` 0, walking
or attacking (s24: `seq=zombie_classic_ragdoll cycle=0` while `b_walking`
was true), and there is no getter for pose parameters. An animgraph enemy's
pose isn't readable as a sequence and a frame.

**(B) A copy that runs the enemy's own animgraph.** It exists: a
`prop_dynamic` spawned with `use_animgraph 1` (a keyvalue named in
`server.dll`) has the zombie's animgraph: its parameters read back
(`b_walking=false`, `e_swat_direction=0`) where a plain puppet reads `nil`,
and `SetGraphParameterBool` and the `SetAnimGraphParameter` input both set
them (s24). Without a `DefaultAnim` it never moves (its eye point stayed at
the same place for 12 s, s25); with one it animates. `generic_actor` and
`cycler_actor` also have the graph but fall through the floor (s25).

Fidelity was measured as HM-27 did: the host's zombie is copied onto both
kinds of copy in the same game, 20 samples a second, 0.1 s behind, and each
second gives the mean distance between the zombie's eye point and the copy's
(relative to their origins; 0 when posed alike), and how far each eye point
moved (a copy that moves as much as the zombie is as lively):

| Phase (seconds) | Graph copy: distance | HM-32 puppet: distance | Eye moved, zombie / graph copy / puppet | Run |
| --- | --- | --- | --- | --- |
| Standing (49) | 25.4 units | 19.6 units | 15 / 56 / 7.5 a second | s26, s27 |
| Walking (10) | 18.5 | 16.4 | 37 / 53 / 25 | s27 |
| Attacking (12) | 13.6 | 12.9 | 44 / 49 / 12 | s26 |

The graph copy is never closer, and standing it moves almost four times as
much as the zombie: the graph runs, but without the AI's own inputs
(its motor's speed, whether it is aware, which idle it chose) it doesn't
pick the same poses (11 parameters were copied: walking, sprinting, both
attacks, flinch, rage, seeing an enemy, stunned, on fire and the two
direction enums). Attacking is the
one phase where it is about as lively as the zombie, where the puppet plays
its attack once and then holds.

**(C)** So the puppets stay, now with the host's look. The exact pose of an
animgraph enemy can't be shared in this build; what a client sees is the
same zombie (body, clothing), in the same place, doing the same kind of
thing. Combine soldiers (m4) use the same mesh groups and material groups,
so the look carries over; their animation table needs the same per-kind
work as zombies.

### As built (HM-52)

- **Host.** From the first look after an enemy gets its id, and every 2 s
  after, the addon reads its look
  (`WLOOK id=<id> look=<hash>,<mask>,<scale>,<r>,<g>,<b>[,<model>...]`, the
  clothing models last, at most 255 characters) and sends it when it
  changed, and again every 10 s (the app takes world lines only once it is
  ready; an unchanged look changes nothing). The app keeps it in the enemy's state (STATE, versioned), so a
  client that joins late or is repaired gets it too
  (`hlamp_net::enemies::Look`; a look that doesn't read as one is dropped).
- **Client.** `hlamp_wlook <id> <look>` sets the mask, material group,
  scale and colour on the puppet, takes off the puppet's own random
  clothing and gives it the host's (bone merged); the hidden copy gets the
  same mask and material group and loses its clothing (it was drawn). The
  look is kept, so a puppet made later gets it, and the ragdoll a client
  drops at the host's death gets it too.
- **Checked** by `hlamp-bot pair --world --enemies` (steps 1b and 2b in
  `crates/README.md`): every living enemy's look is read back from the host's
  enemy and the client's puppet and must be equal (and the copy's mask and
  material group), as must the client's ragdoll's.

**Measured** (release build, `a2_pistol`, two games on one PC, 2026-12-10;
both runs passed):

| | plain | `--net bad --bots 2` |
|---|---|---|
| map enemies whose puppet looks exactly like the host's enemy | 6 of 6 | 6 of 6 |
| the zombie the host's game made: puppet looks alike | yes (no jacket that time) | yes, wearing a jacket |
| client's ragdoll looks like the host's zombie | yes | yes |
| enemies drawn, path, animation, hits (HM-32's checks) | passed | passed |

None of the six map zombies wore a jacket in these runs (the game picks
it at random, so whether one does changes from run to run); the spawned
zombie did in one of them. Before HM-52 the first run failed exactly here:
the puppet's material group was `0` and its mask its own random one.

**Pictures.** `--shots DIR` (watch mode) saved each game's view of three
map zombies from the same place: the same body parts and clothes in both
games, and, as expected, different poses. One showed what the numbers
can't: a zombie the map stands in a busy pose (facing a pillar) shows its
back in the host's game and its front in the client's, because the pose
turns the body away from the way the entity faces and the puppet's idle
doesn't.

### Headcrab zombies' heads (HM-65)

The tester saw, in testing before or around HM-52, headcrab zombies in a
client's game with a human head poking out through the headcrab.

**How the game hides the head.** Not with a mesh group, a bone or a child
entity: the zombie model (`zombie_classic.vmdl`) has a morph,
`headShrink_blend`, that shrinks the human head to fit under the headcrab,
and its model data drive it from the **material group**
(`materialgroup_driven_morph_list`: `classic_headcrab` and
`armoredHeadcrab` both turn on `headShrink_blend`). Material group hashes
are MurmurHash2 of the group's name: `classic_headcrab` is `1790905671`,
the value every zombie in chapter 2 reads (HM-52), and `armoredHeadcrab` is
`3843113671`, which `GetMaterialGroupHash` reads back as `-451853625` (the
host already sends it unsigned; `SetMaterialGroupHash` takes either and
reads back the same, s52). The `default` group (a fresh `prop_dynamic` or
`prop_ragdoll` reads `0`) draws a full human head and no headcrab.

What else was looked at: the zombie has a flex controller of the same name
(`FindFlexController` index 20), but its weight reads `0` on a live zombie,
so it isn't what shows the shrink, and a `prop_dynamic` has no flex
functions at all (s44, s45). The animgraph isn't needed either.

**Pictures** (quiet games with `HLAMP_QUIET_WINDOW=1`, kept out of the
repo; scripts `s47` to `s52` in `docs/research/enemies-runs/`): a
`prop_dynamic` puppet with the zombie's look set as HM-52 sets it
(material group and mask) shows the headcrab and no head, as the zombie
does; the same puppet without it (material group `default`) shows the whole
human head and no headcrab; a `prop_ragdoll` with the look shows the
headcrab, one without shows the head (s49 to s51). So a client's puppet
built before HM-52 (material group `0`) showed the wrong head, and HM-52's
look, which carries the material group, already fixes it. The armored
group on the classic zombie also shrinks the head (s52).

**As built.** One gap was left: a puppet is made when the client's game
lists the enemy, and the host's look can come a little later (on a bad
network, or a zombie the host's game makes). Until then the puppet now
wears the material group and body parts of the client's own hidden copy
(an `npc_zombie` in that game, which has the headcrab group), so it never
shows the human head while it waits. And `pair --late` now also compares
each living enemy's look in both games (material group, body parts,
clothing), as step 1b does.

**Checked** (release build, two quiet games, 2026-12-11):

| Run | Looks equal (host's enemy, client's puppet and copy) | Pictures |
| --- | --- | --- |
| `pair --world --enemies --map a2_pistol` | all map enemies and `check_zombie` (steps 1b, 2b) | six zombies, host and client side by side: headcrab, no head, in both |
| the same with `--net bad --bots 2` | the same | - |
| `pair --world --late --map a2_pistol` | 6 of 6 living enemies | - |
| `pair --world --enemies --map a2_hideout` | the zombie and the headcrab on the roof (steps 1b, 2b) | the glass-smasher zombie: headcrab, no head, in both |

The `--enemies` runs then stop at step 3 (the host's zombie never hurts
the client's player on `a2_pistol`, HM-66, which fails on the committed
code too; `a2_hideout` has no room for the `a2_pistol` positions of
steps 3 and 4), so the client's ragdoll's look (step 4) was checked only by
the pictures above.

Not checked: a classic zombie doesn't lose its headcrab in this game (no
way was found to make one); if a zombie's material group ever changes, the
host's look is read every 2 s and sent when it changes (HM-52), so the
puppet follows. For m4: the zombie model's own `armoredHeadcrab` group
is how an armoured headcrab zombie looks, so the look carries it; Jeff is
another model, still to be checked.

## Shots (HM-53)

HM-53 asked that a client's shot land where that player sees the enemy,
that head shots count as in single player, and that the shooter sees the
hit at once. Runs `s29` to `s40`, then the two-game check
(`hlamp-bot pair --world --map a2_pistol --enemies`).

### What the game allows

- **No gun fires without VR.** `give hlvr_weapon_energygun` with
  `+attack` did nothing (s29); a `func_tank`, a floor turret and a Combine
  soldier with an AR2 dealt no damage to a target (s30, s31). So the check
  stands in for a bullet: a ray traced as a bullet is (`MASK_SHOT`,
  1174421507) and `TakeDamage` with `DMG_BULLET` on what it meets.
- **The stopped copy can't be the target any more.** A sleeping copy given
  a sequence holds its first frame (s33), and its attachments are 3 to 31
  units from the puppet's, so rays at the puppet's head hit the copy up to
  20 units off or missed it (s33). Bone merging the copy onto the puppet
  (`FollowEntity(copy, puppet, true)`) poses it like the puppet (s29), but a
  merged copy takes no traces, whatever its solid settings (s31, s32).
- **A solid puppet is hit on its animated hitboxes.** A `prop_dynamic`
  with `solid 2` is met by `MASK_SHOT` rays within about 1 unit of its eyes
  attachment, and rays above its head miss (s32). It fires `OnTakeDamage`
  for every `TakeDamage`, even two in the same moment, after the command
  returns (s34). The outputs carry no amount (s35), and a zombie-model
  puppet's health never drops (s34, s36; changing a headcrab-model prop's
  model to the zombie made health work but stopped its animation, s37,
  s38), so the client finds the point and part itself (below).
- **Parts.** The zombie has `eyes` and `chest` attachments, only 8 to 10
  units apart (the chest sits at the neck, s40); the headcrab has neither
  (s34). The pistol model has a `muzzle` attachment (s34).
- **The game's numbers** (`Convars:GetFloat`, s29, s39): `skill` 2,
  `sk_zombie_health` 45, `sk_headcrab_health` 20, `sk_zombie_dmg_head` 1.75,
  `sk_npc_head` and `sk_npc_chest` 1, `sk_dmg_inflict_scale1/2/3`
  1.5/1/0.75, `vr_energygun_dmg` 8, `vr_rapidfire_dmg` 4,
  `sk_plr_dmg_buckshot` 8 (7 pellets). So in one game a zombie takes 14 a
  head shot (4 to kill) and 8 a body shot (6), a headcrab 8 (3).
- **Thrown objects.** A drum thrown at a solid zombie puppet fired no
  `OnTakeDamage`, and one thrown at a sleeping copy did no damage (s39):
  thrown objects didn't hurt enemies on clients before HM-53 either.

### As built

- The client's puppet is solid with its health padded; the copy is bone
  merged onto it. The puppet's `OnTakeDamage` places the hit: a check shot
  uses the point its ray met; in VR the shot is traced again from the held
  gun's `muzzle` (the nearest `hlvr_weapon_*` within 128 units of the eyes,
  damage from the weapon's convar). Within 12 units of the eyes attachment
  (and nearer it than the chest) it is the head, otherwise the body; a kind
  without attachments (headcrab) is generic.
- The puppet flinches at once in the shooter's game; health and death still
  come from the host.
- The request (`Action::Shot`, protocol 11) carries the damage, the part,
  the point relative to that part in the enemy's axes, and the direction.
  The host refuses it for a dead enemy, an unknown part, no damage, or a
  shooter farther than 64 units facing away, then scales the damage with its
  own skill values (head: `sk_zombie_dmg_head`, or `sk_npc_head`; body:
  `sk_npc_chest`; times `sk_dmg_inflict_scale<skill>`) and applies it with
  `DMG_BULLET` at the same point of its own enemy, pushed a little along the
  shot (a big push knocked a headcrab over, and it then dropped damage).
  When its game drops the damage it sets the health; a dropped killing blow
  is dealt again at its next looks (then from its player, then with the
  `SetHealth` input). It sends the new health at once.
- A client shows the death when the host's health reaches 0, without
  waiting for the host's game to remove its enemy: that takes about 0.75 s
  there (headcrab: 744 of 778 ms in one run).

### Results

Every run passed. Times are the client's game's own, from its last shot to
the ragdoll in its game.

| | plain | `--net bad --bots 2` |
|---|---|---|
| head shot at a walking zombie | head in both games, 14 taken (45 to 31) | same |
| puppet flinching after the shot | at the bot's next look, 15 ms | 15 ms |
| zombie killed by head shots | 4 (17, 3, 0), as in one game | 4 |
| second zombie killed by body shots | 6 (37 ... 5, 0), as in one game | 6 |
| headcrab | 3 (12, 4, 0), as in one game | 3 |
| shots and requests | 12 shots, 12 requests, each applied once | same |
| death shown after the killing shot | 44 to 56 ms | 200 to 267 ms |

Before the client showed death from the health, the death showed 0.8 to
1.2 s after the killing shot even on a perfect network. Under `--net bad`
(80 ms each way, give or take 30) the request and the answer alone take
about 160 ms, so the 150 ms aim can't be met for the death while the host
decides it; the flinch is what shows at once.

The check's own aim needed care: a body shot from eye height at a zombie
close by meets its head first (as a player's would), so the check shoots
the stomach level from at least 48 units out, waits out the last flinch and
any swing, and shoots a headcrab from the eyes (level shots at the player's
feet met the floor). Its shots hurt only the enemy aimed at.

### Not checked yet

- Real VR shots: the muzzle ray and each weapon's damage (pistol, shotgun
  pellets, rapid fire) can only be checked with a headset (the gate).
- Grenades against enemies on clients. Thrown objects: see "Thrown objects
  (HM-56)".


## Scripted animations (HM-55)

A map makes some enemies act out a scene: a zombie pounding its head on a
fence, one leaning on a pillar, one pushing through a door. In the host's
game these are `scripted_sequence`s; before HM-55 a client's puppet ignored
them and stood in its plain idle (or walked on the spot), facing wherever.

### What chapter 2 makes its enemies play

Read from the maps' entity lumps (`tools/entlump.py`, and in Rust
`hlamp_check::maps`, which reads a map's `.vpk` directly):

- **`a2_quarantine_entrance`:** no scripted sequence poses an enemy.
- **`a2_pistol`** (16 sequences aimed at zombies and headcrabs):
  - `zombie_spawn_sequence` (`npc_zombie_spawning_a`): idle
    `zombie_act_busy_pounding_head_01`, action `fence_exit`; starts when
    spawned (flag 16); a script event in the action fires the fence's relay.
  - `4517_ss_zombie_lean_on_pillar`: idle `wall_lean_facing_idle`, entry
    `wall_lean_facing`, action `train_window_wander_02`, looping. Begun by
    the zombie being hurt (`OnDamaged`, through a relay); runs until it is
    cancelled.
  - `ss_surprise_zombie`: idle `door_pushthrough_idle`, action
    `door_pushthrough`, which ends by itself after about 3.9 s; the relay
    that begins it also animates the door prop (a `prop_dynamic`, shared as
    a door already).
  - Bench zombies (`bench_getup_right`), chair zombies (`chair idle_01/02`,
    action `chair_getup_stumble`, made by templates), the subway sign zombie
    (`subway_sign` idle and exit, whose script events set an animgraph
    parameter), the machine slappers (`machine_slapping` idle and exit),
    `zombie_spawn_sequence_damaged` (not started on spawn), and two
    `headcrab_pipe_spawn` with the same name.
  - Made by templates later: `4539_zombie_spawn_sequence` (idle
    `train_window_wander_01`, action `reaching_over_obstacle`, looping) and
    `ss_vent_headcrab` (`headcrab_armored_leap_out_of_space`).
  - Not a scripted animation: `aiscripted_schedule ss_room_headcrab` only
    moves the headcrab (its walk is shared as motion already), and an
    `info_node_hint` with the act-busy activity `Zombie_Frustrated`.
- **`a2_hideout`:** `2663_ss_headcrab_on_roof` (idle
  `cable_roof_bundle_pre_idle`), `ss_zombie_smash_glass` (entry
  `glass_smasher` with its pre-idle), and act-busy zombies
  (`ai_goal_actbusy @actbusy_zombies`, hint `Zombie_Bang_Fence`). The
  vortigaunt and kitchen sequences aim at `generic_actor`s and the 29
  `logic_choreographed_scene`s at the vortigaunt and caged headcrabs: not
  enemies (HM-51).

At run time the game names the sequences without the map's `[PR#]` prefix,
and `a2_pistol` holds 15 of them once loaded (one more comes from a
template).

### What the game allows (probe s41, `docs/research/enemies-runs/s41.txt`)

- `OnBeginSequence`, `OnEndSequence` and `OnCancelSequence` can be caught
  with `RedirectOutput` on the sequence. On begin the activator is the
  sequence itself; on end and cancel it is the enemy.
- A sequence whose enemy isn't there yet (a template's) fires
  `OnCancelSequence` every second with no activator: ignored.
- An animgraph enemy's own sequence can't be read (`GetSequence` gives its
  ragdoll sequence), so the host reports what the map's sequence plays,
  not what it reads back.
- A `prop_dynamic` puppet told `SetAnimation` with the same named sequence
  takes the enemy's pose: the leaning idle put its eyes within 0.04 units
  of the zombie's (the plain idle was 13.7 units off), the entry within
  0.25 to 3 units. `GetSequence` on the puppet gives the name back.

### As built

- The app reads the map's sequences that aim at enemies from its `.vpk`
  (`hlamp_check::maps::script_seqs`) and sends each to its game
  (`hlamp_wss`) before the world starts.
- **Host:** its addon hooks each sequence's outputs, and notes the enemies
  a start-on-spawn sequence holds in its idle. An enemy in a scripted
  animation is reported (`WSCRIPT`): idle or action, the names (entry,
  action, idle after), whether the action loops, when it began, and the
  yaw and place it stood at. It ends on the sequence's end or cancel, the
  enemy's death, its first attack, or (in an idle) its walking off. The app keeps it in the enemy's
  state (`script`, protocol 12, versioned like the rest of the state), with
  the start on the host's clock, so a late joiner gets it in the snapshot.
- **Client:** its own copies of those sequences are removed (only the
  host's run). The puppet plays the host's named animations from the same
  point (`hlamp_wscript` carries how long ago it began; the puppet's cycle
  is set to match), at the host's yaw, and plays no animation codes until
  the script ends; then it goes back to them.
- Act-busy hints (`ai_goal_actbusy`, `info_node_hint` activities) don't
  use a scripted sequence: HM-60 below shares them.

### Results

`hlamp-bot pair --map a2_pistol --world --enemies` (quiet, two games):

| What | Plain network | `--net bad --bots 2` |
| --- | --- | --- |
| Enemies in a map pose, same idle on the client | 6 of 6 (5 poses) | 6 of 6 |
| Their eyes apart, still idles (average over 1 s) | 0.9 units at worst | 0.8 |
| Eyes apart, the zombie pounding its head (its own point of the loop in each game) | 10.8 | 7.0 |
| Facing | within 0.0 degrees | within 0.0 |
| `ss_surprise_zombie`: the puppet began the action after the host's | 21 ms | 85 ms |
| its eyes apart while it played (average, worst of 11 or 12 looks) | 3.9 (10.5) | 6.2 (21.6) |
| back on the animation codes after the host's ended it | 31 ms | 15 ms |
| `4517_ss_zombie_lean_on_pillar`: began after the host's | 33 ms | 53 ms |
| its eyes apart while it played | 1.7 (4.5) | 2.4 (8.2) |
| back on the codes after it was cancelled | 31 ms | 29 ms |

The worst single looks are a step of the animation apart (the two games
read their eyes at slightly different moments while the zombie lunges
through the door). In `pair --late` the leaning zombie was mid-way through
its looping action when the second game joined: the joiner's puppet played
the same action (the start came with the snapshot, 23 s into it), facing
within 0.0 degrees, eyes 21.9 units apart at one look (the action walks
the zombie about, and the joiner's loop was started from the host's time).

With `--shots`, all six posed zombies were pictured from the same place in
both games (kept out of the repo): the same pose, and eye points read at
the same moment 0.0 to 0.7 units apart for the still idles, 2.5 for the
zombie pounding its head.

The enemy-shot step of `pair --enemies` (HM-53) failed about half the
runs at the time (with or without HM-55); the runs above are those that
got past it. HM-58 found why, below.

### Why the check's shots kept missing (HM-58)

The failures said the client's shots at the second zombie's body (or the
headcrab) met the world, with the enemy idle a few units from the point
aimed at. That was the client's player gone: once the host's zombies hurt
it, they killed it, and it came back next to the host's player, far away.
The enemy, having no one near, stood idle, and every ray from the new place
met a wall. HM-66 turns on `god` in the client's game once the zombie's
hit is proven, so the player stays where it shoots from.

With HM-66 in, 12 runs in a row passed (7 plain, 5 with `--net bad --bots
2`). `WSHOT` now says where each ray started, where it stopped and where
the puppet was, and the client's console logs of those runs show the misses
the check still retries (it allows 30 in a row; the worst was 4):

| Miss | Shots (of 95) | What it most likely is |
| --- | --- | --- |
| Met the world 40 to 60 units in front of the player | 35 | a dead zombie's ragdoll at the player's feet, settling (always the first shot after a kill, sometimes the next ones) |
| Passed the walking zombie and met the world behind | 46 | the second zombie walking in: the body shot aims at the neck attachment's x and y (10 to 13 units ahead of its feet), at stomach height, and the ray passes beside the body; it hits once the zombie stops in front of the player |
| Met a ragdoll or a `prop_dynamic` | 14 | the dead zombies' ragdolls between the player and the headcrab |

None of these is a gun's fault in VR: they are where the check aims from
and at. Each was hit by a later shot in every run.


### The glass-smasher zombie (HM-69)

In `a2_hideout` a zombie waits behind an office window
(`ss_zombie_smash_glass`, held in its pre-idle by a `logic_auto`'s
`MoveToPosition`). A player looking at the window (a `trigger_look`) or
walking up to it fires `logic_relay_start_glass_smash`, which begins the
sequence; a script event in the action (`OnScriptEvent01`) sends the
window (`func_shatterglass zombie_shatterglass_target`) `Hit`. HM-65's
pictures showed the host's zombie through a broken window and the client's
behind whole glass.

- **The action did reach the client.** Read back every 200 ms
  (`hlamp-bot pair --world --glass --map a2_hideout`): the client's puppet
  played the pre-idle, then `zombie_act_busy_glass_smasher` from the same
  look the host's enemy began it, then `zombie_classic_stand_idle_aware_01`
  (about 5 s in), and went back to the codes when the host's ended (about
  14 s in). HM-65's two pictures were taken seconds apart: the host's
  early in the lunge, the client's after it.
- **The window was the gap.** A client removes its own copies of the
  sequences (HM-55), so its script event never hits its window, and no
  window break was shared: the host's game never reported a window's
  `OnBroken`, and `Break` (what a client fires for a broken entity) does
  nothing to `func_shatterglass`.
- **As built:** every game hooks each window's `OnBroken` and reports it
  as `OnBreak`, which sets the shared broken state; a client's game fires
  `Shatter` on its pane for it. A client's report is an echo of the host's
  state or, when its player broke the window first, a request the host's
  game answers with `Shatter`. This covers every window (85 in
  `a2_pistol`), and a late joiner gets the broken state in the snapshot.
- **Results** (two quiet runs): the host's window broke about 0.3 s into
  the action, and the client's at the same 200 ms look (0 ms later at that
  step), broken in the host's state there too. Pictures taken in both games
  at the same moment, 1.2 s into the action (kept out of the repo), show
  the zombie lunging through a broken window in both. The panes differ: the
  host's is holed where the zombie hit it, the client's is shattered whole,
  since `Shatter` breaks the whole pane (the shards are each game's own).
- **A window the client's player breaks (HM-70).** A one-game probe on
  `a2_pistol` (its 85 windows) hooked every window's `OnBroken`: the
  window's `Hit` input (what a bullet or the zombie's script event does)
  breaks it with no activator, even when the input is sent by the player;
  `Shatter` the same. The game's damage (bullet, club or blast, 20 to
  1,000) breaks no window, and with `-nowindow` and no headset no gun
  fires, so a real bullet can't be measured here: it is taken to name no
  cause either. A prop thrown into a window (a 38-unit container at
  1,500 units a second) breaks it with the prop as the activator. So a
  thrown prop was already the player's when it threw it (HM-41's cause
  list), but a shot window was `by=world` in the client's game and stayed
  broken only there. **As built:** a client's game listens for the game's
  `player_shoot_weapon` event; a window that breaks within 0.5 s of its
  player's shot, in plain sight of the player's eyes or a hand (nothing
  solid in the way to its middle; traces pass through panes) and within
  4,096 units, is the player's. The host's reach for an `OnBreak`
  request is now the shot's (4,096 units, was 256).
- **Results** (`hlamp-bot pair --world --panes --map a2_pistol`, quiet):
  the client's player shot a window from about 200 units (counted as its
  shot, then `Hit`): it broke in both games at the same 100 ms look, told
  as `player` by the client's game, broken in the host's state. A map prop
  thrown into another window broke it in both games at the same look,
  told as `player` with the prop as activator.

### Act-busy zombies (HM-60)

A map can also make a zombie "act busy" at a hint: an `ai_goal_actbusy`
sends its actor to an `info_hint` or `info_node_hint` whose `hintactivity`
names an entry in the game's `scripts/actbusy.txt` (in `pak01`). Before
HM-60 a client's puppet showed none of it: while busy the zombie's
`b_walking` stays true (s55), so the puppet walked on the spot.

**What chapter 2 has** (`tools/entlump.py`):
- `a2_hideout`: `ai_goal_actbusy @actbusy_zombies` (active from the
  start, search range 1024) whose only actor is the glass smasher
  (`npc_zombie_glass_smasher`, HM-69), and an `info_hint` at
  1031.8,1216.7,10 (yaw 0, for alert and combat only) with
  `Zombie_Bang_Fence`. The zombie's `OnFoundEnemy` outputs aim at
  `@actbusy_zombiesFIXME`, which doesn't exist.
- `a2_pistol`: `info_node_hint act_busy_traincar_doors` with
  `Zombie_Frustrated`, and no `ai_goal_actbusy`; a relay disables the hint.
  `Zombie_Frustrated` is neither an entry in `actbusy.txt` nor an activity
  of the zombie's model (its sequence block, `ASEQ`, names no such
  activity), so no zombie can play anything there: nothing to share.
- `a2_quarantine_entrance`: none.

**What the game plays.** `actbusy.txt` has four zombie entries, and each
only sets two animgraph parameters: `b_act_busy` true and
`e_act_busy_type` (`Zombie_Inspect_Ground` 0, `Zombie_Inspect_Above` 1,
`Zombie_Bang_Fence` 2, `Zombie_Lean_Fence` 3). Both parameters can be read
from a script on the zombie (`GetGraphParameter`; the type reads as a
number). What the graph plays for them was read from the graph file
itself (`animgraphs/zombie_classic.vanmgrph_c`: a KV3 file, binary
version 1 with LZ4, decoded offline): its `act_busy` state machine has

| Type | Entry | Loop while busy | Exit (once `b_act_busy` is off) |
| --- | --- | --- | --- |
| 0 ground_inspect | `zombie_act_busy_ground_inspect_enter` | `..._ground_inspect_idle` (with a head look-at) | `..._ground_inspect_exit` |
| 1 player_above | - | `..._player_above_idle` (with a head look-at) | - |
| 2 fence_banging | - | `..._pounding_head_02` or `..._pounding_hitting_01`, picked at random (equal weights) each time | `..._pounding_exit` |
| 3 fence_leaning | - | `..._pounding_shoulderlean_01` | `..._pounding_exit` |

Which fence-pounding loop the graph picked can't be read, but the eyes
tell (s56, two `prop_dynamic`s playing each loop, read every 0.25 s over a
whole 7.6 s loop): the head-pounding loop's eyes come within 9 units of
the origin (along its facing) about every second, the hitting loop's
never come nearer than 15.4.

**Probes** (`docs/research/enemies-runs/`): s53 and s54 waited for the
glass smasher to act busy after its window with `notarget` on, and it
never did (s53 also renamed it, so the goal lost its actor). s55, with the
player standing behind the window (where the map's look trigger is) and
`god` instead: after its action the zombie walked to the hint, turned to
yaw 0 and read `b_act_busy=true e_act_busy_type=2`; a `prop_dynamic`
playing `zombie_act_busy_pounding_head_02` had its eyes within 0.7 to 1.4
units of the zombie's, one playing the hitting loop 7 to 17 units. After
`Deactivate` on the goal, `b_act_busy` read false at once and the zombie
played its exit (moving back about 28 units, 1.6 s:
`SequenceDuration` works on the zombie itself), then walked.

**As built.**
- **Host:** every poll, a zombie that is in no scripted sequence has its
  `b_act_busy` read; when it is on, its `e_act_busy_type` picks the row
  above and the zombie is reported as a script (`WSCRIPT`, as HM-55's):
  an action with the entry, then the loop, looping, from when the host
  saw it begin, at the zombie's place and yaw. For the fence-pounding
  loop it reports the head-pounding one first and switches to the hitting
  one if the eyes never came within 9 units in its first 3 s. When
  `b_act_busy` goes off, it reports the exit (once, for its length), then
  nothing. An attack ends both at once.
- **Client:** nothing new: its puppet plays the host's script as it does
  HM-55's, then goes back to the codes.
- Act busy is not "scripted" for the enemies' chase of other players (an
  enemy busy because the host's player can't be reached may still go for
  a client's player who can).

**Results** (`hlamp-bot pair --map a2_hideout --world --busy`, 3 runs,
all passed; the third with `--net bad --bots 2`): the window action
ended about 14 s after the relay, then the zombie walked to the hint and
was busy 26 to 28 s after the relay, always with the head-pounding loop; the client's puppet played it
at the same 200 ms look, eyes 1.1 to 2.8 units apart on average (7.6 at
worst, on the bad network) over 15 looks. After the goal was turned off
the exit reached the puppet at the same look, and both games were back on
the animation codes 1.6 s later.

**Not checked yet:** a zombie that picked the hitting loop (none did in
four runs; the graph's choice node has a fixed seed, which may be why),
so the switch is checked only by s56's numbers; the ground-inspect and
player-above rows (not in chapter 2); act busy on other kinds of enemy.

## Thrown objects (HM-56)

In one game a drum or a crate thrown at a zombie hurts it and can kill it.
In a client's game a thrown object did nothing to the host's enemies, before
HM-53 and after (s39). Runs `s42` and `s43` (one game), then the two-game
check (`hlamp-bot pair --map a2_pistol --world --thrown`).

### What the game does (s42, s43)

- **A physics prop's `GetVelocity` reads 0**, so its speed is taken from
  its places frame to frame.
- **Damage by speed.** A drum (mass 25) or a plastic container (38) thrown
  at a standing zombie (45 health) with `ApplyAbsVelocityImpulse`, the
  speed being what it had in the frame before it met the zombie:

  | How it met the zombie | Speed | Damage |
  | --- | --- | --- |
  | Clean (it lost most of its speed) | 410, 547 | 0 |
  | | 639 | 5 |
  | | 685, 732, 778 (drum), 956 (container) | 100 |
  | | 1155, 1290 (drum), 1344 (container) | 500 |
  | Glancing (it kept most of its speed) | 535, 923 | 5 |
  | | 1016, 1059, 1110, 1206 | 10 |

  The amounts are steps of one table (Source's physics damage for NPCs has
  5, 10, 20, 50, 100 and 500), reached at higher speeds than Half-Life 2's.
  The two masses made no difference. The health dropped in the frame the
  prop first touched the zombie. A glancing hit does little at any speed.
- **A solid puppet stops a thrown prop:** a drum at 1110 slowed to 829
  then 352 in two frames. One that isn't solid lets it pass. Neither fires a
  damage output for it.
- **Traces:** a box of the prop's size swept ahead of it with `MASK_SHOT`
  meets the solid puppet two or three frames before it strikes (not the one
  that isn't solid). `TraceCollideable` against the puppet said "hit" at any
  distance, and the game closed in both runs that traced it against an
  entity that had just been removed: it isn't used.

### The puppet and other physics objects (the HM-53 review note)

HM-53 made the puppet solid and moves it by setting its place, so it could
shove props the host's enemy never touched.

- **It does shove them.** A solid puppet moved 280 units by `SetAbsOrigin`
  through a resting drum knocked the drum 30 to 120 units, and up to 80 up
  (s42, s43).
- **No setting tried keeps props out and lets shots in** (s43). Each of
  these still shoved the drum and still took a `MASK_SHOT` ray at its eyes:
  the keyvalues `CollisionGroupOverride 1`, `collisiongroup 1`,
  `CollisionGroup debris` and `collision_group_override
  COLLISION_GROUP_DEBRIS`, and `solid` 1, 3 or 6. The input
  `DisableCollision` kept the drum still, but rays then missed the puppet
  too, until `EnableCollision`. No method on an entity handle sets a
  collision group (`hle_methods`). So the puppet stays solid.
- **What happens in play.** A client's prop knocked by something other than
  its own player is frozen and put back at the host's rest (the props code,
  HM-31). Before HM-62 the exception was a prop next to the client's own
  player, which the client took as its own, so a puppet's shove there was
  shared. HM-62 closed that and measured it: see "Puppets and props
  (HM-62)".

### As built

- **Client:** a prop our player lets go of (`letGo`; in a check,
  `hlamp_wthrowat`) is followed each frame for 3 seconds. Its velocity
  comes from its places; the first one is the hand's. When the velocity
  changes by 150 units a second or more in a frame, the prop struck
  something. It struck an enemy if the way it was going that frame, swept
  as a quarter-size box of the prop and traced as a shot is, meets the
  enemy's puppet. It also counts if that way passes through the puppet's
  box before anything else. A pair run needed this: a throw at 1000 struck
  a puppet's box (physics) and the trace met nothing (its hitboxes are
  smaller).
- **The damage** is one game's for the speed it had just before (clean
  hits, above): 5 from 600, 100 from 680, 500 from 1100, none below 600.
  The client can't tell a glancing hit from a clean one, so a graze counts
  as clean. Props lighter than 5 hurt nobody (a guess, not measured).
- **Each throw hurts an enemy once.** Thrown again, the prop can hurt it
  again. The puppet flinches at once. The hit goes to the host as plain
  damage (`WHIT ... by=player how=thrown`, the existing `Action::Damage`,
  checked as before: reach 4096, refused for a dead enemy). The client
  skips the puppet's own damage output for a hit it has already sent (a
  model that keeps health, such as a headcrab's).
- **Host:** plain damage on an enemy is now dealt the way a shot is
  (`S.npcHurt`: the game's own damage, so the enemy reacts; the health put
  right when the game drops a hit; a dropped killing blow dealt again). The
  new health goes out at once. Before, a hit that didn't kill only set
  the health.
- The host's copy of the flying prop, played back from the client's
  samples, adds no damage of its own (each pair run: one request, exactly
  the client's amount). HM-342: not always. One HM-338 run's slow throw
  asked 5 and the host's zombie took 10; a played-back prop is a real
  physics prop in the host's game and can strike the host's enemy. Its
  blow is now undone on the host (an `OnDamaged` whose activator is a
  prop another player's game moves puts the health back).

### Results

`hlamp-bot pair --map a2_pistol --world --thrown`. Every run passed (the
prop is a 30-mass one by the zombie's place; the speed is what the client's
game saw just before the strike):

| | Plain (3 runs) | `--net bad --bots 2` (2 runs) |
| --- | --- | --- |
| Slow throw (650) struck at | 647 to 649: 5 damage | 649, 657: 5 |
| The host's zombie | 45 to 40, one request | same |
| Fast throw (1000) struck at | 993 to 1000: 100 damage | 996, 997: 100 |
| The host's zombie | 40 to 0, one request; the ragdoll in both games | same |
| Requests from the client | 4 (2 throws, 2 grabs) | 4 |

One game gives the same for those speeds: 5 at 639 and 100 from 685 to 956
(s43). The client's game saw the fast throw strike in the first frame after
the let-go: two games on one PC run at a low frame rate, so the hand's speed
is what counts there. In the same runs the client's game froze 1 to 4
props and put 29 to 125 back at their rest. Those are counts of the props
code's own corrections over about 35 seconds, not shoves by the puppet
(HM-62 measures that).

### Not checked yet

- Real VR throws (a hand throw, a glove pull let go at an enemy): the speed
  the hand gives, and how often a throw counts, can only be seen with a
  headset (the gate).
- Headcrabs, light objects and grenades.


## Puppets and props (HM-62)

Since HM-53 a client's puppet is solid (so shots meet its hitboxes) and is
moved by setting its place, so it can shove a prop the host's enemy never
touched. HM-62 measured how much that matters in a two-game run, and closed
one hole it found.

### The hole, and the fix

A client's prop that starts moving by itself is frozen and waits for the
host's samples (HM-31), but one within 72 units of the client's own player
was taken as that player's push (`WCLAIM`), and the client then drove it
for everyone. A puppet's shove next to the player (a zombie attacking it,
say) was therefore shared: the client's puppet, which stands a few units
off the host's zombie, moved a prop in every game.

Now a prop next to our player that one of the host's enemies' puppets
touches (the prop's box, grown by 12 units, meets the puppet's) is frozen
like any other shove; only a prop our player held, hit or threw lately, or
one near it with no puppet touching, is claimed. In the runs below this
rule froze up to 2 props a run that would before have been claimed and
shared; no run made a claim (`taken 0`, no requests from the client).

### How it was measured

`hlamp-bot pair --world --map a2_pistol --shove 1|0|auto` (see
`crates/README.md`). The host's game sets six props in the way of a zombie
that walks 150 units to the client's player and stays 5 seconds (it reached
the player in 3.3 to 6.3 s). Three settings of the client's puppets'
collision (`hlamp_wpupsolid`): `1` solid, as played; `0` off
(`DisableCollision`; shots then miss too, s43); `auto`, off and on only
while the client's player is within 150 units or points at the puppet (the
first of the HM-62 review note's ideas). Nine runs: two of each setting
plain, one of each with `--net bad --bots 2`.

| | Solid, plain | Off, plain | Auto, plain | Solid, `--net bad --bots 2` | Off, bad | Auto, bad |
| --- | --- | --- | --- | --- | --- | --- |
| Props the host's zombie moved | 2, 3 | 2, 2 | 3, 3 | 2 | 2 | 2 |
| Frozen in the client's game (its own shove) | 1, 3 | 0, 0 | 1, 1 | 1 | 1 | 0 |
| Of them next to its player with a puppet touching (claimed before HM-62) | 1, 2 | 0, 0 | 0, 1 | 0 | 0 | 0 |
| Taken as its player's push, requests | 0 | 0 | 0 | 0 | 0 | 0 |
| Desync repairs (HM-40) | 0 | 0 | 0 | 0 | 1 | 0 |
| Props still off the host's place 3 s later | 0 | 0 | 0 | 0 | 0 | 1 (161 units) |

(The "put back" counts, 0 to 37 a run, are every prop in the map settling and are left
out.) Every run also saw props more than 8 units from the host's place
while the zombie walked, 23 to 157 units, with the collision off as much as
on: those are the props the host's zombie really knocked, followed in the
client's game a little late (samples 10 a second, played back behind), not
the puppet's doing.

### What it shows

- **A solid puppet disturbs few props, and only for a moment.** It froze 1
  to 3 props a walk-through in the client's game; each went back to the
  host's place (samples, or its rest after 1 s). No prop stayed off with
  the puppet solid, and no claim went out with the HM-62 rule.
- **Collision off** removes those freezes but makes shots miss the puppet
  (s43), so it is not an option while shots are placed on the puppet.
- **Auto** did no better than solid here: the zombie spends its time next
  to the player, where auto turns the collision on, and the props it
  touched were there. Its one leftover (bad network, 161 units) was a prop
  the host's zombie moved, still on its way 3 s later; the desync repair
  puts such a prop right.
- **So the puppet stays solid**, with the HM-62 rule. The other ideas
  (tracing a shot ourselves against a puppet that isn't solid; moving it by
  velocity) aren't needed for props at these numbers; tracing would still
  matter if a solid puppet turns out to block players or doors in play.

### Not checked yet

- Many enemies at once, and a puppet walking through a pile of small
  props (these were six props of the map's own, mostly drums and crates).
- In VR: a hand right next to a puppet, where the 12-unit touch test
  decides between our push and the puppet's.

## Armored, poison and fast headcrabs (HM-94)

Chapter 3's first map, `a2_headcrabs_tunnel`, adds three headcrab kinds
beside the classic one: `npc_headcrab_armored` (5 in the map),
`npc_headcrab_black` (the poison headcrab, 6) and `npc_headcrab_fast` (2).
Until HM-94 the addon's `npc_headcrab` kind took them by prefix, so their
puppets were told to play the classic headcrab's animations.

### What each kind is

The models were read from the game's `pak01` VPK with `tools/modelseqs.py`
(sequences, attachments, animgraph), the animgraph parameters with its
`--graph`, and health, skill values and movement in one game (probes s57
to s63 in `docs/research/enemies-runs/`, run on 2026-12-12):

| Kind | Model | Graph | Animations the puppet plays | Health |
| --- | --- | --- | --- | --- |
| armored | `headcrab_armored` | `headcrab_classic` (the classic's parameters) | the classic's own names (`headcrab_classic_idle`, `_walk`, `_run`, `_jumpattack`, `_flinch_03`, `_threatdisplay`): the model has them all | 20 |
| poison | `headcrab_black` | `headcrab_black`: `b_ranged_attack`, `b_aiinterrupt_flinch`, `b_threat_display`, `b_panicking`, no walking or running parameters | `headcrabblack_idle`, `walk_n`, `headcrabblack_scurry`, `headcrabblack_jumpattack`, `headcrabblack_flinch_small`, `headcrabblack_threatdisplay` | 50 (`sk_headcrab_poison_health`) |
| fast | `headcrab` (an older headcrab model) | `headcrab` (the classic's parameters) | `headcrab_idle`, `_walk`, `_run`, `_jumpattack`, `_impact_onspot`, `_rearup` | 20 (not `sk_headcrab_fast_health`, 10) |

- **None has `eyes` or `chest` attachments** (the armored one has only
  `eye`), so like the classic headcrab each is hit anywhere and every shot
  counts the same.
- **The poison headcrab's `b_panicking` is set even while it stands still**
  (s58, s60), so the addon doesn't read it; its speed says walk (24 units a
  second in its model) or scurry (87).
- **Made in `a2_pistol` they don't work** (s57): the models load, but
  without their animgraphs every parameter reads `nil`, they have no
  attachments and they never move. In `a2_headcrabs_tunnel`, which holds
  them, they do. So the check runs there.
- **The fast headcrab doesn't walk** in this game (s63): given a goal by a
  scripted schedule (run, walk, or "set enemy and run" as the map's own
  rush uses) or by `NpcForceGoPosition`, it sets `b_walking` and stays where
  it is. It attacks what comes within reach.
- **Damage to the player**: the game's own headcrabs never attacked a
  player without a headset (s60), so a hit is the addon's (`WNPCHIT`, as for
  the other enemies): 5 for the armored and fast headcrabs (as the
  classic), and 25 for the poison one, what its poison adds up to in the
  game (`sk_headcrab_poison_accumulate_dmg_amt`). In the game the poison is
  given back slowly; here it isn't.
- **The battery.** `a2_headcrabs_tunnel`'s battery for the power unit is
  the map's own `item_hlvr_prop_battery`
  (`9658_armored_hc_battery_failsafe`), made at load by a template near the
  armored headcrabs and made again if it falls into the pit below. The map's
  entities tie it to no headcrab, so it is shared like any other item.

### As built

The addon's `KINDS` has an entry for each: the fast and poison headcrabs
with their own animation names and parameters, the armored one with the
classic's tables (each before `npc_headcrab`, which would take it by
prefix). So `tools/campaign.py` no longer lists them as `UNTRIED`.

### Results

`pair --world --crabs --map a2_headcrabs_tunnel` (`crates/README.md`), quiet,
release build, one run plain and one with `--net bad`; both passed. For
each kind the host's game made one and the client's player stood nearest
(plain, then `--net bad` where it differs):

| | armored | poison | fast |
| --- | --- | --- | --- |
| went after the client's avatar | 91 units | 93 (101) units | doesn't walk; the client stood within reach |
| client's puppet from the host's path | 0.3 on average, 3.3 at worst (0.5, 6.4) | 0.4, 2.5 (0.4, 4.2) | stood still, as the host's |
| the puppet played | `headcrab_classic_walk`, `_run`, `_idle`, `_jumpattack` | `walk_n`, `headcrabblack_scurry`, `headcrabblack_idle`, `headcrabblack_jumpattack` | `headcrab_walk` (walking on the spot, as the host's), `headcrab_jumpattack` |
| its hit on the client's player | 5 | 25 | 5 |
| client's shots to kill (8 each) | 3 (12, 4, 0), as in one game | 7 (42 ... 2, 0) | 3 (12, 4, 0) |
| death shown after the killing shot | 211 (500) ms | 56 (278) ms | 167 ms |

Each puppet looked like the host's headcrab, every shot was one request
(13), both games showed the ragdolls alike, and the battery was in both
games. The first `--net bad` run failed: the check stopped watching when
the hit landed, before the puppet's attack animation (sent with it) had
shown. It now watches up to 2 s more for the attack.

### Not checked yet

- **The armored headcrab's shell.** In the game a bullet on its shell does
  nothing; only its belly (the model's stomach hitbox, group 3, under a
  shell of group 10) can be hurt. The host applies a client's shot as
  `TakeDamage`, which skips that test (s57, s58: 5 taken at its middle), and a
  script can neither fire a real bullet nor learn which hitbox a trace met.
  So on a client's shots an armored headcrab dies like a classic one. Left
  open for the gate (HM-89) to judge in VR.
- The poison's slow giving back, the fast headcrab's leap, and how the three
  look in VR.

## Manhacks (HM-95)

Chapter 3's `a2_drainage` makes 7 manhacks (`npc_manhack`), each from a
template when the player gets near; they come back in chapters 4, 5, 6
and 10. Until HM-95 they had no puppet kind, so a client's own manhacks
kept thinking and each game flew and fought its own.

### What a manhack is

Probes s64 to s68 in `docs/research/enemies-runs/` (run on 2026-12-12 in
`a2_drainage`; s67 and s68 took pictures in a quiet game with
`HLAMP_QUIET_WINDOW=1`, kept out of the repo), the model with
`tools/modelseqs.py`:

- **Model** `models/creatures/manhack/manhack.vmdl`, graph `manhack`
  (`b_fly`, `b_idle`, `b_packup`, `b_unpack`, `b_unpack_instant`,
  `b_unpack_rapid`, `b_die_simple`, `b_die_ragdoll`, `f_velocity`,
  `f_Panel1`). **Every one of its parameters reads `false`** whatever it
  does, flying or still (s64, s65), and `GetSequence` always says
  `manhack_packup_idle`, so only its speed says what it does.
- **It flies.** Made in the air it hovers, bobbing some 50 units up and
  down every few seconds (s65); a scripted schedule (run to a goal entity)
  sends it there in about a second. Made where there is nothing under it
  for a long way it sank (s64).
- **15 health** (`sk_manhack_health`): an 8 damage shot leaves 7, a second
  kills it (s64).
- **Its hit on a player without a headset** took 3, 3 and 4 health, about 5
  s apart: it darts in and out (s66; `sk_manhack_melee_dmg` is 15).
- **Its death** breaks it into eight gibs (`prop_physics`:
  `manhack_body_gib_1`, `manhack_blades_gib`, `manhack_wings_gib_0`, `_1`,
  `_2` twice, `_4`, `_5`) and a camera ragdoll (`prop_ragdoll`,
  `manhack_camera_ragdol`), thrown about (s66). Break pieces and ragdolls
  are each game's own (HM-45), so the host's aren't shared.
- **As a puppet** (`prop_dynamic` with its model): only `manhack_blade_spin`
  spins the blades (the `Spinners` attachment turns; under
  `flight_idle_deployed`, `flight_moving_deployed` and `flight_animations`
  it stands still, s66). In the pictures (s68) the puppet playing it looks
  like the flying manhack, blades a blurred disc; `flight_idle_deployed`
  shows it folded. The flying manhack's eye glows red; the puppet's is
  cyan.
- A `prop_ragdoll` of the manhack's own model works (s66); a `prop_physics`
  of it doesn't spawn.

### As built

The addon's `KINDS` has a manhack kind (`npc_manhack`, and in
`hlamp_net::enemies` it is an enemy class):

- **No parameters**: its animation code comes from its speed, and while
  the addon has it attack another player's avatar it sends the attack
  code (a kind with no attack parameter). Its puppet plays
  `manhack_blade_spin` for every code, and no flinch.
- **Flying chase.** When another player's avatar is the nearest player,
  the host's addon sends it at the avatar's chest (48 units above its
  feet: `flyAt`), with a target of its own, so a zombie chasing the same
  avatar still goes to its feet. Within 48 units (flat) it attacks; the
  hit (3) lands if the avatar is still within reach, then it rests 5 s
  (`rest`), as the game's own darts in and out.
- **Height.** A puppet is placed at the host's sampled position, height
  included (as for every enemy), so nothing more was needed for flight.
- **Its death on a client**: no ragdoll of its model; the client's game
  breaks its puppet into the same pieces where it was (`hlamp_gib_<id>`
  props pushed outwards, and the camera ragdoll as `hlamp_rag_<id>`), as the
  host's game breaks its own. `hlamp_wnpcinfo` reports `pieces`, the
  props and ragdolls of a breaking kind's models in that game.

### Results

`pair --world --manhacks --map a2_drainage` (`crates/README.md`), quiet,
release build, plain and with `--net bad`; both passed (the last runs; the
`--net bad` numbers in brackets):

| | |
| --- | --- |
| flew after the client's avatar | 218 (280) units from where it was made, at heights 142 to 204 (150 to 191) |
| client's puppet from the host's path, height included | 0.5 on average, 8.5 at worst, 46 samples (0.1, 1.6, 44) |
| the puppet played | `manhack_blade_spin` only |
| its hits on the client's player | 100 to 94 (100 to 97) |
| client's shots to kill (8 each) | 2 (7, 0), as in one game, each one request |
| puppet gone after the killing shot | 122 (211) ms |
| pieces | 9 in each game |

Earlier runs failed on the check itself, each fixed there: the manhack had
reached the avatar before the first sample (the distance flown is now
from where it was made); it swoops low, so flying is judged on its average
height; and once it saw the host's player its own AI flew at it, however
far, so the step hides the host's player from enemies (`notarget`).

### Not checked yet

- The red eye glow and the blades' buzz: the puppet is a model, so its eye
  shows cyan and it makes no sound. For the gate (HM-89) to judge in VR.
- Manhacks the map makes (its templates, and `ai_ss_*` schedules setting
  the player as enemy) in a chapter run: the chapter 3 route (HM-88).
- A manhack caught by the gravity gloves or grabbed in the air (a player
  can grab one in VR).

## Combine grunts (HM-96)

Chapter 3's `a2_train_yard` has 8 Combine soldiers (`npc_combine_s`, model
`combine_grunt`), a squad that fights zombies, all from templates; soldiers
fill chapters 4 to 11. Until HM-96 they had no puppet kind, so a client's
own soldiers kept thinking and each game fought its own.

### What a grunt is

Probes s69 to s74 in `docs/research/enemies-runs/` (run on 2026-12-12; s73
and s74 took pictures in a quiet game with `HLAMP_QUIET_WINDOW=1`, kept out
of the repo), the model with `tools/modelseqs.py`:

- **Only where its model is loaded.** Spawning one in `a2_pistol` (no
  soldiers there) logged "SetModel to nonresident asset" and closed the game
  about 3 s later, with or without any reads (s69 to s71). The closures put
  down to attachment reads in s14 and s15 were probably this. In
  `a2_train_yard` reads of its graph parameters and attachments are fine
  (s72, s73). The probe's `Precache` only asks for the model: it was
  "still pending" when s69 spawned it. HM-268 (2026-12-14): made with
  `SpawnEntityFromTableAsynchronous`, which loads it first, the soldier
  came 0.6 s later in `a2_pistol` with no "nonresident asset" and the game
  stayed up (s86, and s69 again, whose `hle_spawnabs` now waits for what
  the map hasn't loaded); so did an armored headcrab and, on a
  `prop_dynamic` or `prop_dynamic_override`, the soldier's, the armored
  headcrab's and the shotgun's models (s86, s87; a `prop_dynamic` of the
  shotgun's physics model removes itself, as HM-121 found). s88 did the
  same through the addon in `a1_intro_world`: a client's copy of a
  soldier with its puppet, a host's zombie and a test armored headcrab
  (`addon/README.md`, "Models load first").
- **Model** `models/characters/combine_grunt/combine_grunt.vmdl`, graph
  `combine_soldier_new_content_procedural`; **70 health** (not
  `sk_combine_s_health`, 50). It carries a gun (`weapon_smg1`, model
  `ipistol_wm`), a frag grenade (`item_hlvr_grenade_frag`
  `<name>_attacheditem_0`, with a `prop_physics` `grenade_handle`) and
  sometimes an energy gun clip (`_attacheditem_1`), all its children.
- **Its graph while it fights a zombie** (s72): `b_firing` while it fires,
  `b_aim` while it aims standing, `b_combat` throughout; `b_walking` reads
  true even standing still, so its speed says walk or run. Its shots took a
  zombie's health in steps of 7 (`sk_npc_dmg_smg1`), 6 hits in a second.
  It turns its body only now and then: it aims with its spine, so its yaw
  doesn't follow its target.
- **It doesn't see far.** A grunt made far from the host's player (out of
  its sight) never noticed a zombie in 45 s, and one made at 2200,131
  wasn't noticed in 6 s by a grunt 300 units away (s72); one at 2250,200
  was, at once. It also ignored the player without VR with `notarget` off.
- **As a puppet** (`prop_dynamic` with its model, s73, s74): it has no gun
  (the gun is a separate entity). `idle_rifle_lowered`, `combatidle`,
  `sprint_alt_tight_n`, `motion_match_walk_01`, `stumble_n` and
  `com_grunt_grenade_throw_all` play; `shoot_SMG_gest` and
  `tightpose_walking_combat` hold one frame, and `shoot_01` puts its eyes at
  its feet. A sleeping copy bone merged onto a puppet carries its gun and
  grenade on the puppet's hand and belt (s73). Its walking names are motion
  matching clips: none loops by itself, but as the default animation
  `motion_match_walk_01` walks in place (s74's pictures).
- **Its gun's sound** is `CombineSMG.Fire` (from the game's sound events).

### As built

The addon's `KINDS` has a grunt kind (`npc_combine_s`; in
`hlamp_net::enemies` every `npc_combine_s` is an enemy class):

- **Codes**: `b_throw_grenade` the second attack, `b_firing` the attack,
  `b_stagger` a flinch, `b_aim` the threat code but only standing (a
  parameter marked `still`); otherwise its speed. The puppet plays the names
  above; for the grunt the attack (`combatidle`) loops (a kind's own
  `loops`).
- **Heard firing**: while a client's puppet plays the attack code, the
  client's addon plays `CombineSMG.Fire` from it every 0.12 s (`S.gunTick`;
  `hlamp_wnpcinfo` counts them as `fired`). Its gun is the copy's, bone
  merged onto the puppet, so it is drawn in its hands.
- **Ranged chase** (`ranged`): when another player's avatar is the nearest
  player, the host sends it after the avatar until the avatar is within 400
  units and nothing in the world is between the grunt's eyes and the
  avatar's chest (`S.clearShot`); there it stops (its schedule removed),
  faces the avatar and fires a burst: `b_firing` set for 1.2 s, two shots
  0.35 s apart, each a hit of 7 on that player if the avatar is still within
  600 units and in sight, then 2 s of rest.
- **Shots at it**: its `eyes` and `chest` attachments place a client's hit
  (head or body), the host scaling by `sk_npc_head` and `sk_npc_chest` (1
  each), so 8 a shot, nine to kill.
- **Death**: a ragdoll of its model where the puppet stood, as for zombies.

### Results

`pair --world --grunts --map a2_train_yard` (`crates/README.md`), quiet,
release build, plain and with `--net bad`; both passed (the last runs; the
`--net bad` numbers in brackets):

| | |
| --- | --- |
| a zombie killed by the host's grunt | in 9 s (11 s), the zombie dead in both games |
| codes the client's puppet played in the fight | idle, walk, run, attack, grenade throw, aim (also with `--net bad`) |
| its gun heard in the client's game in the fight | 23 times (17) |
| went after the client's avatar | 251 (283) units |
| client's puppet from the host's path | 0.2 on average, 3.1 at worst, 45 samples (0.1, 2.5, 44) |
| its shots at the client's avatar | 6 shots, 6 hits: 100 to 65 (4, 4: 100 to 72) |
| its gun heard at the avatar | 20 times (14) |
| client's shots to kill (8 each) | 9, as in one game, each one request |
| puppet gone after the killing shot | 44 (178) ms, a ragdoll there |
| drops | none in either game (since HM-113 its carried grenade is shared once dropped: "Grenades (HM-113)") |

Earlier runs failed on the check itself, each fixed there: a grunt and a
zombie made far from the host's player never fought (the host's player now
stands near the fight); a zombie made at 2200,131 was never seen; the
client's player at 1650,131 stood where the grunt's schedule couldn't take
it (it was sent 12 times and stood still), so it now stands on the tracks
where s72's grunt ran.

`crates/bot/routes/grunts.route` runs the map's own fight (its relay, then
the train's leaving): plain and with `--net bad` the two grunts and the
zombie were alike in both games after every step and the zombie died in
both. Both runs still failed on differences from before this ticket: the
map's track switch levers on arrival (HM-112) and, with `--net bad`, an
unnamed `prop_dynamic` gone in the client's game on arrival (HM-114).

### Not checked yet

- **Grenades**: shared since HM-113, see "Grenades (HM-113)" below.
- The muzzle flash: the puppet fires no effect, only the sound. For the
  gate (HM-89) to judge in VR, with how the puppet looks firing
  (`combatidle` is its aim, without recoil) and whether its gun points at
  what it shoots (the host sends the body's yaw, not its spine's aim).
- Whether the host's own grunt is heard firing at an avatar: the addon sets
  `b_firing` on it; whether its game then plays the gun's sound wasn't
  measurable without sound.
- The damage of its shots on a player in VR: 7 a hit, two hits a burst, is
  the SMG's damage on NPCs; the game's own damage to a VR player wasn't
  measurable (it ignores the player without VR).
- Captains, chargers and suppressors (chapters 4 on) are `npc_combine_s`
  too, so they are shared as this kind, but their models lack most of the
  grunt's animation names (the charger's has 2 of the 6, the suppressor's 4;
  the captain's model wasn't found under `models/characters/combine_captain/`):
  each needs its own names before its chapter's runs. HM-288 read them:
  the captain's model is under `combine_soldier_captain/` and has every
  grunt name; the charger's and suppressor's own names are in
  [combine-sequences.txt](combine-sequences.txt), and what each kind does
  is in [coop-requirements.md](coop-requirements.md), chapters 4 to 6.
- Grunts the map makes in a chapter run with players fighting them: the
  chapter 3 route (HM-88).

## Grenades (HM-113)

A grunt carries a frag grenade and throws one at what it fights. Until
HM-113 the host's grenades were half shared: the host's world sent the
grunt's carried items out as spawns (the grenade, its handle, the clip), so
each client made loose duplicates beside its own copy, which carried its
own (reported as made by itself, the handles then removed as desync). A
thrown grenade flew and exploded in the host's game only.

### What a throw makes

Probes s77 to s80 in `docs/research/enemies-runs/` (`a2_train_yard`, run on
2026-12-12, with the probe's `hle_nades` watch):

- **Carried:** `item_hlvr_grenade_frag` `<name>_attacheditem_0` (sequence
  `vr_grenade_unarmed_idle`), the grunt its parent, with a `prop_physics`
  `grenade_handle` as its child; sometimes an energy gun clip
  (`_attacheditem_1`).
- **A throw** makes a new `item_hlvr_grenade_frag` in the grunt's hand
  (parent the grunt, sequence `vr_grenade_arm_idle`), and a new handle that
  falls free at once (a pin pulled). About 1 s later the grenade is let go
  (its parent cleared), flies 300 to 400 units, rests, and explodes 5 to 8 s
  after it was made (s79 about 6 s, s80 8.1 s): it is simply gone, with
  nothing made in its place and no game event (`entity_hurt`,
  `hegrenade_detonate` and the probe's other events stayed quiet).
- **Throwing on demand:** the graph parameter `b_throw_grenade` set to true
  by a script makes the grunt throw even with no enemy (s80). In a natural
  throw it stayed true about 1.5 s (s79).
- **A dead grunt** drops its carried grenade unarmed; one that dies in the
  middle of a throw drops it armed, and it explodes (s77). A reload drops a
  `prop_physics_override` `combine_smg_clip` (not handled yet).
- **Values:** `sk_npc_dmg_fraggrenade` 75, `sk_plr_dmg_fraggrenade` 125,
  `sk_fraggrenade_radius` 175.
- **`env_explosion`** with spawnflags 1 (no damage) shows the explosion and
  plays its sound; the probe's zombie and player were not hurt by it (s80).

### How it is shared

- **Carried items are part of their carrier.** An item whose parents lead to
  an enemy (or a client's puppet), and anything an item carries (the
  handle), is not listed and not sent as a spawn; each game's enemy, or
  copy, makes its own. The host watches them (`held`); the moment one is let
  go (thrown, or dropped by a dying grunt) it goes out as a shared spawn
  where it is, and from then on it is a shared prop like any other: the
  host's motion and rests. On a client a copy's own carried items are never
  reported as made by itself, and when a copy is removed the items it
  carries that have no id are removed with it (the host's own go out as
  spawns when its grunt drops them).
- **The client's copy of a thrown grenade** is held still on an anchor of
  ours where it was let go and placed at the host's samples: a grenade has
  no `DisableMotion`, and its body kept falling under the samples (a run saw
  two of 57 samples on the floor 500 units off the path before it was held).
  It never goes back to a rest of its own.
- **The explosion.** When the host's grenade is gone while armed and no
  player caused it, the host sends where it was as its last rest and then
  `OnBreak` (BROKEN in its state). A client's copy of a grenade that breaks
  explodes there: an `env_explosion` with spawnflags 1 (sight and sound, no
  damage of its own), then the copy is removed.
- **Blast damage** is the host's: each avatar within the radius (175) that
  the explosion can see (knees, chest or eyes, from a little above where it
  lay) is hit for 75 less by distance, sent as `WNPCHIT` with the grenade's
  id; the client's player takes it as blast damage (`hlamp_whurt`, damage
  type 64). The amounts are the game's NPC grenade values; what a VR
  player takes from a real grenade is not measured.
- **Throws at a player.** The addon's grunt chase throws one at the avatar it
  chases (4 s into a chase, then at most every 12 s, from 120 units or more):
  `b_throw_grenade` for 1.5 s. The grunt's own aim is for its own enemies;
  once let go, the host gives the grenade the speed for a lob that lands
  just short of the avatar's feet (flight 0.7 to 1.6 s by distance). At
  zombies its own AI throws as before.

### Results

`hlamp-bot pair --world --grunts --map a2_train_yard`
([Bots and chapter runs](../systems/bots.md), "`--grunts`"), plain:

> made to throw one at the client's avatar, grenade 1355 flew 145 units and
> rested 80 from the avatar's feet, the client's copy within 0.2 units of
> the host's path on average (8.5 at worst, 57 samples, up to 188 ms
> behind) and last seen 1.4 from it; it exploded 8.6 s after the throw
> began, shown in the client's game 0.0 units from where the host's did,
> and its blast hurt the client's player once: 37 (72 -> 35); fighting a
> second zombie it threw a grenade (made to, `hlamp_wnpcthrow`): grenade
> 1358 shared 1.5 s after, it flew 304 units, the client's copy within 0.6
> units of the host's path on average (26.6 at worst, 55 samples, up to
> 196 ms behind) ... it exploded 8.6 s after the throw began and the
> client's game showed it 0.0 units from where the host's did; ... drops in
> both games: item_hlvr_grenade_frag 1361 (0.0 apart)

With `--net bad`:

> made to throw one at the client's avatar, grenade 1357 flew 146 units and
> rested 82 from the avatar's feet, the client's copy within 0.8 units of
> the host's path on average (22.4 at worst, 55 samples, up to 284 ms
> behind) and last seen 1.3 from it; it exploded 8.5 s after the throw
> began, shown in the client's game 0.0 units from where the host's did,
> and its blast hurt the client's player once: 36 (58 -> 22); ... grenade
> 1360 shared 1.4 s after, it flew 347 units, the client's copy within 0.3
> units of the host's path on average (5.3 at worst, 52 samples, up to
> 1470 ms behind) ... the client's game showed it 0.0 units from where the
> host's did; ... drops in both games: item_hlvr_grenade_frag 1361 (0.0
> apart)

Before the copy was held on an anchor the worst was 76 to 185 units (its
body showing through between samples). Of the other failed runs, most
were the world step's stuck `prop_dynamic` (HM-114); twice (once plain,
once with `--net bad`) the grunt was still at the first zombie's spot 10 s
after that fight, so the client's player wasn't the nearest for step 3.

### Not checked yet

- How the explosion looks and sounds in VR, and the damage a VR player takes
  (the runs have no headset).
- The client's copy of a thrown grenade keeps the copy's own look (unarmed,
  with its own handle), not the host's armed one.
- A reload's dropped clip (`combine_smg_clip`) is not shared.
- Grenades of the other soldier kinds (chapters 4 to 11), and grenades in a
  chapter run (the chapter 3 route).

## Citizens (HM-97)

Chapter 1 has 34 citizens (`npc_vr_citizen_male` and `_female`: 26 in
`a1_intro_world`, 8 in `a1_intro_world_2`), most made by templates as the
players walk in, posed by 26 and 4 scripted sequences and talking in the
maps' scenes. Until HM-97 they weren't shared: each game's citizens thought
and ran their own sequences.

### What was measured

Probes s75 and s76 in `docs/research/enemies-runs/` (2026-12-12, one quiet
game, `a1_intro_world`'s courtyard and alley; new probe command `hle_cits`),
the models with `tools/modelseqs.py`:

- **What a script reads.** `GetSequence` gives `idle_subtle` and `GetCycle`
  0 for every citizen, standing, in a scripted idle or in a scene (16 s of
  samples, 10 citizens), as for zombies: their graph (`citizens`, with a
  choreo node) plays what they show. So the host can share where a citizen
  is, how fast it moves and which of the map's scripted sequences it is in,
  not the frames of a choreographed scene.
- **Health** 8 of 8 (s76); they never fight.
- **Models** `models/characters/citizens/citizens_male.vmdl` and
  `citizens_female.vmdl`, both with `idle_subtle`, `walk_n` and `run_n`
  (and the scene sequences, `choreo_intro_world_fridge_window_idle` and
  the rest). Each wears four clothing models from the same folder (upper,
  lower, shoes, hair or hat), its `prop_dynamic` children; some are tinted
  (a jacket at 97,126,145). Written in full the four don't fit a look's 255
  characters.
- **The chapter run before the change** (`crates/bot/routes/citizens.route`,
  plain, quiet, real time): where both games had a citizen it stood 0.0 to
  0.4 units from the host's (yaw the same), 3 to 10 citizens compared at
  each of the 11 steps; the comparison then looked only at whether each was
  there, and flagged nothing about where. But at "the citizens sitting" the
  client's own `citizen_cautious` was gone: its own `ss_citizen_cautious`
  ended there (`OnEndSequence` -> `Kill`) while the host's citizen still
  stood waiting, and the desync repair can't make a citizen again, so the
  run failed on it. A client's game also made each template citizen's
  clothing itself, and the host's clothing came to it as shared spawns.

### As built

- **An enemy class, a passive kind.** `npc_vr_citizen` is in
  `hlamp_net::enemies`, so citizens are shared as enemies are (HM-32): the
  host's AI only; a client's copy sleeps, hidden, under a `prop_dynamic`
  puppet that follows the host's place and plays `idle_subtle`, `walk_n` or
  `run_n` by the host's speed; the run compares it where the host's stands.
  The kind is `passive`: the host never sends one after another player, and
  a puppet whose citizen the map removes while it is alive (a `Kill`) goes
  without a ragdoll.
- **Their scripted sequences are the host's** (HM-55): the app reads the 26
  that pose citizens from the map and a client's game removes its own
  copies, so only the host's run (and end, and remove), and the puppet
  plays the host's named idles and actions.
- **Clothing is part of the look.** A child counts as clothing when it is a
  `prop_dynamic` whose model is in the entity's own model's folder (a
  zombie's jacket, a citizen's four), so a prop of the map parented to a
  citizen (`choreo_bread`) is not. In a look each is written by its name
  alone, without the folder and `.vmdl`, with `.rrggbb` after a tinted one,
  so a citizen's four fit; the host no longer shares clothing that a
  template's citizen or enemy wears as spawns.

### Results

`hlamp-bot runs --route crates/bot/routes/citizens.route --real-time
--quiet` (release build, 2026-12-12): plain and with `--net bad` at seeds 971
and 972, each 11 steps in 4.4 to 4.6 minutes.

| | before | plain | seed 971 | seed 972 |
| --- | --- | --- | --- | --- |
| citizens compared at a step | 3 to 10 (by place, as above) | up to 10, as puppets | up to 10 | up to 10 |
| citizens that differ | `citizen_cautious` gone in the client's game | none | none | none |
| client's puppets from the host's citizens | - | within 0.02 units | 0.02 | 0.02 |
| puppets that look like the host's citizen, with its clothing | - | all, up to 9 at once | all | all |
| client's own scripted sequences on citizens | ran | removed (26 known) | removed | removed |

Every run still failed, on things that aren't citizens, each a ticket:
`npc_furniture` (scanners, the Combine transport, the strider, the
bikers' bikes) and `generic_actor` run their own scripted sequences in a
client's game and some were removed there by their sequence's end (HM-120);
Lamar's and Linda's `choreo_bread` and `choreo_bottle` go in a client's
game at "the citizens sitting" and come back only to go again (HM-121, as
before the change); and the intro train (`movelinear_intro_train`) at the
opening stood 1.7 to 20 units behind in the client's game, as
`docs/research/campaign.md` already notes for chapter 1.

### Not checked yet

- **Scenes on a puppet.** A choreographed scene's gestures, face and
  lip sync aren't shared: the host's citizen plays them through its graph,
  which a script can't read, so a client's puppet stands (or walks where the
  host's walks) through them. The client's game still starts the host's
  scene cues on its sleeping copies (the runs count them); whether their
  lines are heard from the puppet needs sound, so a headset (P-2's table).
- How the puppets look in VR, close up (pictures weren't taken here; the
  look is compared as text, exactly).
- `a1_intro_world_2`'s 8 citizens and the train yard's one: the chapter 1
  and 3 routes (HM-86, HM-88).

## Scripted props and stand-ins (HM-120)

Chapter 1 is full of `npc_furniture` (79 in `a1_intro_world`, its
templates' included: scanners, scene cops, the strider and its cable,
dropships and the helicopter, pigeons, bikes, the fridge, the slat blinds,
a choreo door) and `generic_actor` (10: Olga, a snark; 17 in
`a1_intro_world_2`, among them the van's grenade scanner). They have no AI:
they play the map's scripted sequences. Before this, a client's game ran
its own copies of those sequences, started by its own scenes and relays:
in `crates/bot/routes/citizens.route` (plain, before the change) both of
the client's `alley_scanner_03` were removed by their sequence's end
(`OnEndSequence -> Kill`) while the host's still flew, and the desync
repair could not make an `npc_furniture` again; three more (`scanner_01`,
a biker's bike, a walker) were gone in the client's game for a few seconds
before the host's.

### What a script can do with one (probes s81, s82)

- **Reading it.** Origin and angles stay where the sequence put it, while
  the animation moves the bones: a vista scanner's eyes were 2,000 units
  from its origin in mid-flight (s81). Health reads 1000. `GetSequence`
  and `GetCycle` read what plays only on models without an animgraph (the
  strider's cable: `strider_choreo_vista_wirework_cable`, cycle 0.17; a
  bike); a scanner reads `russellscanner_idle` and a citizen-model
  furniture `idle_subtle`, cycle 0, whatever plays, as HM-97 found for
  citizens.
- **Playing a sequence on the entity itself: no.** The `SetAnimation`
  input changed nothing; Lua `ResetSequence` and `SetSequence` change the
  name `GetSequence` reads but the eyes never move and the cycle stays 0
  (s82, the courtyard's background scanner and the pigeons).

So a client draws each one with a puppet, as for citizens.

### As built

- `npc_furniture` and `generic_actor` are enemy classes
  (`hlamp_net::enemies::is_enemy`), so the app sends their scripted
  sequences to the addon with the enemies' (`a1_intro_world`: 127, of
  which 26 pose citizens), a client's addon removes its own copies, and the
  host's sequences go out as each one's script (HM-55). `generic_actor`
  is now a shared class.
- In the addon they are a **scene kind** (`KINDS`, `scene = true`):
  passive (never sent after anyone; a removal by the map leaves no ragdoll),
  with no animation codes; its idle is what its own entity plays when its
  puppet is made, read with `GetSequence`.
- **Never a carrier.** What rides one (the van's grenade and handle on
  `scanner_grenade`) stays HM-108's riding prop: it is not handed to the
  puppet, and an item on one is still a shared spawn.
- **Not bone merged.** A client's copy is hidden and moved with its puppet
  instead: bone merging `a1_intro_world`'s slat blinds
  (`curtains_choreo_rigged_slats`) onto its puppet closed the game within
  5 s (s83: every other `npc_furniture` and the snark merged fine).
- **The puppet is a `prop_dynamic_override`.** A `prop_dynamic` of the
  slat blinds removed itself within 0.2 s, whatever its key values (s84,
  s85); a `prop_dynamic_override` stays and plays the blinds' sequence by
  `SetAnimation`, as it does the scanner's. Enemies' puppets are still
  `prop_dynamic`.

### Results

`hlamp-bot chapter --route crates/bot/routes/citizens.route --real-time
--quiet` (release build, 2026-12-13): 11 steps in 5.2 minutes (3.8
before: every living enemy, now up to 57, is asked about at each step).
No `npc_furniture` or `generic_actor` differs at any step: up to 57
living enemies compared as puppets (scanners, cops, pigeons, bikes,
citizens), 109 scripted actions and 41 scripted poses sent by the host,
56 puppets looking like the host's. The run still fails, on Lamar's and
Linda's bread and bottle only (HM-121).

`hlamp-bot runs --route crates/bot/routes/citizens.route --real-time
--quiet`: plain and with `--net bad` at seeds 971 and 972, 11 steps each in
6.1 to 6.5 minutes. In all three, no `npc_furniture` or `generic_actor`
differs at any step; each fails on one step, the bread and bottle stuck in
the client's game (HM-121).

`hlamp-bot chapter --route crates/bot/routes/chapter1.route --real-time
--quiet` (plain), for what sharing `generic_actor` could change in
`a1_intro_world_2` (the van's scanner and its grenades, HM-108): 42 steps
in 17.6 minutes (12.9 in HM-86's run, for the same reason), the same 8
steps differing on the same three things as HM-86's plain run (the TV
apartment's door, HM-122; the cola can, HM-123; the bread and bottle,
HM-121), and nothing in `a1_intro_world_2`.

### Not checked yet

- A scene's gestures and a sequence's own effects in a client's game (its
  particles, such as Olga's bakery scan, fired by the sequence's script
  events in the host's game; whether a story cue carries them to the
  client's was not looked at), and the choreo door's and
  fridge's collision while they move (the client's hidden copy stays in
  its pose at load): by eye, with a headset.

## The props a scene's citizens hold (HM-121)

At "the citizens sitting" a client's game lost Lamar's `choreo_bread` and
`choreo_bottle` as soon as it made them, and each copy the desync repair
made went again within 0.2 s, so `citizens.route` failed there in every run.

### What was found

- The map makes both with Lamar's template as `prop_dynamic_override`
  (`tools/entlump.py`: `models/props/food/bread01a.vmdl` and
  `models/props/plastic_bottle_4.vmdl`, parented to `lamar`), and an
  override reads back as `prop_dynamic`. A client's templates are removed,
  so the host's spawn (`hlamp_wspawn`) and the repair (`hlamp_wrevive`)
  made each as a `prop_dynamic`, which removes itself when its model is a
  physics model: the same as HM-120's slat blinds (s84, s85). Nothing in
  the scene, the citizens or their puppets removed them.
- The bench guy's cola can (`prop_colaCan`, HM-123) is a template's
  `prop_dynamic_override` of a physics model too.

### As built

A client makes a `prop_dynamic` the host's game made (or one the desync
repair makes again) as a `prop_dynamic_override`, which stays and still
reads back as `prop_dynamic`. Its copy stands alone where the host's was
made, as before.

### Results

`hlamp-bot chapter --route crates/bot/routes/citizens.route --real-time
--quiet` (release build, 2026-12-13), plain and with `--net bad` at seeds
971 and 972: each PASS, 11 steps in 5.2 to 5.3 minutes, no step differing,
nothing stuck in the client's game. In the plain run's client console the
bread and bottle are there (`WOBS ... ok=1`) at every look from their spawn
to the end.

## Stand-ins for other players (P-8)

HM-297, the first ticket of P-8 m1 (`docs/projects/P-8.md`): can the
host's enemies treat an awake NPC kept on a client's avatar as that
player? This part is the zombie; the other kinds follow in their own
tickets. Probes s97 to s110 in `docs/research/enemies-runs/`, run on
2026-12-14 by `entdump --script` in quiet no-VR games, with the stand-in
commands of the research probe (`hle_standin`, `hle_sinneutral`,
`hle_sinrel`, `hle_sinpath`, `hle_sinwatch`, `hle_sinsum`;
`addon/README.md`). Every run finished and nothing closed the game.

**Short answer.** Yes, for the zombie. A citizen (`npc_vr_citizen_male`)
works once the zombies are told to hate it by an `ai_relationship` entity
(subject `npc_zombie`, the class, target the stand-in's name, disposition
1, rank 99). The zombie then sees it, walks to it, follows it while it
moves and lands its normal swipes on it, unseen and not solid; the
citizen, made neutral to everything, never moves, fights or flees.

### How it was measured

- **The stand-in** (`hle_standin`): health padded to 100,000 and put back
  after every hit, so each hit is read as a drop in health (`HLESINHIT`,
  with the attacker the stand-in's `OnDamaged` output names). Made neutral
  to zombies, headcrabs, soldiers and the player by one `ai_relationship`
  each (`hle_sinneutral`; never `SetRelationship`, which closed the game
  in s14 to s17). Kept at its place every tick by `SetAbsOrigin`
  (`hle_sinpath`), held or walked along a path; before each move the probe
  reads how far it moved on its own (`drift`).
- **The enemy**, four times a second (`hle_sinwatch`): its distance to the
  stand-in, a line of sight traced from its middle to the stand-in's
  (`los`), `b_can_see_enemy`, `b_melee`, `b_rage`, `b_walking`,
  `b_sprinting`, its nav goal and how far that goal is from the stand-in.
  "Noticed" below is the first `b_can_see_enemy=true` with its goal on the
  stand-in.
- **Places.** `a2_pistol` around 450,450 (the zombie runs' usual spot; a
  door and a wall stand between there and 650,450, found by s100 and the
  `los` traces of s101 and s107), and `a2_train_yard`'s yard strip, mapped
  in s105 (`hle_scan`: open floor at height 0 from x 1000 to 3000, y 250 to
  350). s104 was placed before that map and put a wall or a drop between
  the stand-in and every zombie, so it shows nothing.

### Which class

| Run | Stand-in | Zombie told to hate it | Result |
| --- | --- | --- | --- |
| s97 | citizen, behind the door | no | Ignored for 40 s, held and walked. |
| s102 | citizen, in clear sight 200 away | no | Ignored for 45 s: a zombie doesn't hate `npc_vr_citizen_male` on its own. |
| s98 | citizen, behind the door | yes, by name | `OnFoundEnemy` and `b_rage` came and went, `b_can_see_enemy` stayed false, it never got there. |
| s103 | citizen, in clear sight | yes, by name | Noticed at once, walked to 62 units, 7 swipes in 14 s. |
| s104 | citizen, five zombies | yes, by class | Placed badly (above). |
| s106, s110 | citizen, in the yard | yes, by class | Noticed and swiped (below). |
| s99 | soldier, behind the door | no (zombies hate soldiers) | Ignored while hidden. |
| s100 | soldier, behind the door | no | Ignored for 45 s held or not, neutral or not; found (`OnFoundEnemy`) once walked into the open. |
| s101 | soldier, in clear sight | no | Noticed in under 2.3 s, 8 swipes in 16 s; followed it walking. |

So both classes work for a zombie. **The citizen is the one to build on:**
it needs the `ai_relationship` (one entity by class covered all five
zombies of s106, spawned before it was applied), but it never acted on its
own, while the soldier stand-in, neutral to everything, still went into
combat (`b_combat=true`), set nav goals of its own (10 readings in s101)
and moved up to 8 units between ticks while walked, though it never fired.
A soldier would also be hated by zombies but liked by the Combine soldiers
m1 tests next, and a citizen is the class the other kinds are likeliest to
hate already; HM-298 to HM-300 check that per kind.

### Sight (s106)

Five zombies spawned at once around a citizen stand-in held in the yard,
the class relationship applied at t 15.3:

| Zombie | Where | Noticed | Reached (under 80 units) |
| --- | --- | --- | --- |
| z1 | 300 in front, facing it | 0.3 s | 8.4 s |
| z2 | 600 in front | 0.3 s | 15.1 s |
| z3 | about 850 in front (z1 in the line at first) | 0.3 s | 24.3 s |
| z4 | 300 away, facing away | 10.7 s | 17.6 s |
| z5 | 250 away side-on, a see-through barrier between (traced as solid) | 12.3 s | never: no path, no goal |

A zombie facing the stand-in sees it at once out to at least 850 units; one
facing away notices it only after about 11 s (when it turned while idle).
s109 put a zombie at z5's place: it too saw the stand-in only after a sound
turned it, raged, and never moved (no way round).

### Sound (s107 to s109)

`ai_sound` entities fired at the stand-in's place (`EmitAISound`):

- **Behind the door** (`a2_pistol`, s107, s108): combat (1), player (4),
  bullet impact (16), world (2) and danger (8) sounds, volume 1500 to
  2000, moved nothing: the zombie never set a goal towards them and never
  found the stand-in. A combat sound 120 units from it turned it to face
  the sound (yaw 0 to 90) and no more.
- **Behind the barrier** (`a2_train_yard`, s109): a combat sound 250 units
  away turned the zombie to the stand-in within 2.4 s; it raged and saw it
  (`b_can_see_enemy`) 2 s later, but had no way round and stayed. A bullet
  impact sound 20 s later did nothing.

So a sound turns a zombie towards it but did not send one walking to
investigate in any of these runs; what then finds the stand-in is sight.
Whether a zombie goes to investigate a sound when it has a way there is
not settled.

### Chase and attack

- **Chase** (s101, s106, s110): while the stand-in walked at 100 or 150
  units a second, the zombie's nav goal was mostly within 6 to 75 units of it
  (`goal2sin`), re-aimed as it moved; the zombie walks slower than 150, so
  it caught up when the stand-in turned back, swiped, and followed again;
  late in s106 it sprinted (`b_sprinting`). A zombie that lost sight
  behind a wall (s101, s103) stopped, then found it again when it came
  back into view (`OnFoundEnemy` again).
- **Attack.** It stops about 60 units away (s101 61, s103 62) and swipes
  with `b_melee`. Every hit on a stand-in took **20** health (60 hits over
  s101, s103, s106, s110, held or walked, citizen or soldier, solid or
  not): the one-armed swipe's NPC damage. `skill_hlvr.cfg` gives the
  player 20 and 30 (coop-requirements.md, `npc_zombie`); no 30 was seen
  against an NPC, so m2 can't tell the two swipes apart by amount. One
  zombie swiped every 1.4 to 3.3 s held (8 in 16 s, s101); four on one
  stand-in landed 25 hits in 21 s (s106).
- **Hits read back**: each drop in health came with the zombie as the
  `OnDamaged` activator (`npc_zombie:z1`), the same tick. No
  `entity_hurt` or `npc_hurt` event named the stand-in, so the damage type
  isn't known from these runs.

### The stand-in kept as m2 would keep it (s110)

With `rendermode 10` at spawn and `DisableCollision` fired at it, the
zombie still saw it at once, reached it and landed 11 swipes of 20. Held
by `SetAbsOrigin` every tick, a citizen never drifted (0 units in every run
held on the floor; s104's, walked 30 units above the floor, fell up to
30 units between ticks). Its padded health never ran out and it never died.

What s110 left open: the citizen's clothes are separate `prop_dynamic`
children (`hle_look`: jacket, trousers, shoes, cap), which `rendermode 10`
on the body doesn't reach, so hiding them is m2's; whether it is seen was
not looked at by eye. The player, set on the stand-in's path, ended 110
units to the side, so something there (the stand-in or the zombie at it)
pushed it; not settled.

### What broke, and what is left

- **No crash** in fourteen runs, with `ai_relationship` on zombies and on
  citizens and soldiers.
- **Not measured:** whether the citizen speaks (quiet games have no
  sound); map logic that counts NPCs; the compare (no client); how a
  zombie chooses between a stand-in and another target (HM-301).
- **For m2 (the zombie):** a citizen stand-in per client, neutral to
  everything by `ai_relationship`, hated by zombies through one
  `ai_relationship` by class that must be applied again for zombies made
  later, held on the avatar every tick, padded health read for hits of 20
  with the zombie as attacker. The recipe for all kinds is HM-301's.

### The four headcrabs (HM-298)

Probes s111 to s119 in `docs/research/enemies-runs/`, run on 2026-12-14 in
quiet no-VR games with HM-297's stand-in (a citizen, `npc_vr_citizen_male`,
padded to 100,000 health, neutral to every headcrab kind and the player by
`ai_relationship`, held by `SetAbsOrigin`; from s113 on also unseen,
`rendermode 10`, and not solid). The classic headcrab in `a2_pistol` (s111
to s113, at HM-297's spot, 450,650); all four kinds in
`a2_headcrabs_tunnel` (s114 to s119), the only map of the three where the
armored, poison and fast ones have their animgraphs (HM-94's s57). Its
hallway (floor -127 along y 1700, x 1200 to 2100) was mapped by s114.
`a2_drainage` wasn't used: its one classic headcrab is the same class s111
to s113 measured. Every run finished; nothing closed the game.

New in the probe: `hle_sinrenudge` (addon/README.md), which, each time an
enemy fires `OnLostEnemy`, fires an `aiscripted_schedule` with schedule 3
(set the goal entity as enemy; no move and no attack of ours) at it 1 s
later.

**Short answer.** Every kind takes the citizen stand-in once its class is
told to hate it (`ai_relationship`, subject the class, target the stand-in's
name, rank 99): it notices it by sight, shows its threat display and leaps
at it with its own attack, and a leap that lands takes **10**. None of them
chases a moving stand-in on foot, and after a leap a headcrab often loses
or keeps its enemy without leaping again, so the stand-in alone gives a
headcrab one or a few leaps, not a fight. That holds for all four; the
fast headcrab, which doesn't walk in this game (HM-94), gets only its first
leap.

| Kind | Notices (sight) | Leaps | Hits, damage | Chases a moving stand-in | Runs |
| --- | --- | --- | --- | --- | --- |
| classic (`npc_headcrab`) | yes, within 0.3 to 3 s of the relationship, out to 250 units; not on its own (s111's first 15 s: a headcrab doesn't hate a citizen unless told) | yes: 1 to 5 each per run; in `a2_pistol` it backed away and leapt again (s112, s113); in the hallway one leap, then it sat (s115, s118) | 10 hits in s112 and s113, **10** each (`sk_headcrab_melee_dmg` is 10 for the player too); many leaps missed (the deliberate miss, below) | no: never set a goal towards it while it walked (s111, s113, s115, s118) | s111, s112, s113, s115, s117, s118, s119 |
| armored (`npc_headcrab_armored`) | yes (s115, s118) | 1 or 2 per run, the second after a nudge (s115) | 1 hit of **10** (s115), its second leap | no | s115, s116, s117, s118 |
| poison (`npc_headcrab_black`) | yes (s115, s118) | 2 in s115 (one after a nudge), 1 in s118 | **none landed** in 4 leaps, so its bite on the stand-in wasn't measured (the requirements give 20 against an NPC, `sk_headcrab_poison_npc_damage`, and 25 that comes back slowly against the player) | no (it has no walk parameters; s115, s118) | s115, s117, s118, s119 |
| fast (`npc_headcrab_fast`) | yes, at once (s115, s118) | its first leap, at once from 250 and 150 units | 1 hit of **10** in each of s115 and s118 | no: it walks on the spot (`b_walking`, a goal, no movement, as HM-94), then never leapt again, though 27 units away (s115) | s115, s117, s118 |

**What each leap does.** `b_threat_display`, then `b_ranged_attack` for
about 1.5 s, then the headcrab flies: for 1 to 5 s while airborne and
landing its health reads 0 and its animgraph parameters `nil`, and then it
is itself again where it landed. The hit is read in the same tick as the
stand-in's `OnDamaged`, with the headcrab as activator
(`npc_headcrab:hc1`); no `entity_hurt` or `npc_hurt` event named it.

- **The deliberate miss** (`hl_headcrab_deliberate_miss_chance` 0.6): most
  leaps flew past or over the stand-in, even held still (s111: 35 units off
  at head height, landed 100 beyond). Setting it to 0 in s112 came after the
  headcrabs had stopped leaping, so it showed nothing;
  `hl_headcrab_deliberate_miss_chance_decrement` isn't a command in this
  build. Whether the misses count down as the requirements say is open.
- **Losing the enemy.** In s111 to s113 every leap fired `OnLostEnemy` as
  it began; in s115 only the armored one's second leap did, in s118 only
  the fast one's. In `a2_pistol` a headcrab often found it again
  by itself within 4 to 6 s (`OnFoundEnemy`, s112, s113) and leapt again; in
  the hallway none did. In s118 the leaps didn't fire `OnLostEnemy` at all,
  and still no headcrab leapt a second time. So the second leap depends on
  something these runs didn't isolate (the place's nav mesh is the likeliest:
  in `a2_pistol` it walked back before leaping again, in the hallway it
  never set a goal).
- **The nudge.** One schedule 3 brought a second leap from the armored and
  poison headcrabs (s115) and from all three classic ones (s113: 4 more hits
  in 20 s). Fired every 3 s (s117) it stopped every leap: each
  `StartSchedule` restarts the headcrab's schedule. Fired only after
  `OnLostEnemy` (s118, s119) it rarely had anything to answer.
- **The face hug.** `b_hug_player_face` never went true in any run, and no
  headcrab stuck to the stand-in: the face hug is the player's alone
  (`ACT_HEADCRAB_FACE_HUG_PLAYER`), so a hug on a client's player is m4's
  and can't come from the stand-in.
- **Sound.** One combat sound at the stand-in (s112, `ai_sound` type 1, 2000
  units) after the headcrabs had stopped did nothing.
- **s119, behind the fence** (where the map's own armored headcrabs walk):
  a classic and a poison headcrab 150 units from the stand-in, both told to
  hate it, never noticed it in 80 s (no `OnFoundEnemy`, no threat display).
  One of the map's two fence `npc_bullseye`s (1116,1819) stands on the line
  between them; why they didn't notice wasn't settled.

### The armored headcrabs' fence intro (s116)

The no-VR player set into the map's two triggers (1660 1696, 1363 1712)
made the intro's four armored headcrabs and started its sequences, with a
stand-in held in the hallway in front of the fence (1450,1720). As the map
plays it, `9658_headcrab_fence_leaper` ends on the fence (1120,1728, 50
units up, `headcrab_classic_idle_b`), `9658_headcrab_fence_lock` on the lock
(`headcrab_classic_jumpattack_facesucker_02`), and the two
`9658_misc_armor_hc_1` walk to the bullseyes (1104,1828 and 1104,1841).
Told then to hate the stand-in at rank 99, below the bullseyes' 10000, none
of the four moved in 30 s and the stand-in took nothing. So a stand-in
doesn't take the intro's leaps away from the bullseyes; the intro plays as
in single player.

### What broke, and what is left (headcrabs)

- **No crash** in nine runs, with `ai_relationship`s on all four classes and
  schedule 3 fired up to 76 times in one run (s117).
- **One headcrab stuck**: s115's classic headcrab, after its one leap
  missed and it landed against the hallway's wall, read health 0 and no animgraph for the 45 s left of the run, at
  1726,1772; it never came back to itself.
- **For HM-301 and m2:** the stand-in gives a headcrab its own notice,
  threat display and leap, and its leap's hit (10, the player's value too),
  for all four kinds. What the stand-in doesn't give: a chase on foot, a
  second leap where the headcrab can't walk back, and the face hug. A
  schedule 3 after `OnLostEnemy` gets some second leaps but not reliably,
  and never on a timer. Headcrabs likely need the existing scripted chase
  kept to bring them to a client (HM-301 to decide), with the leap and its
  hit left to the AI once in range.
- **Not measured:** the poison bite on a stand-in (no leap landed); whether
  the deliberate miss counts down; which of two stand-ins a headcrab picks
  (HM-301).

### Combine soldiers and their grenades (HM-299)

Probes s120 to s123 in `docs/research/enemies-runs/`, run on 2026-12-14 in
quiet no-VR games in `a2_train_yard`'s yard strip (s105's map: floor 0, x
1000 to 3000, y 250 to 350), where the soldier's model is loaded, with
HM-297's stand-in kept as m2 would keep it: a citizen
(`npc_vr_citizen_male`), `rendermode 10`, not solid, padded to 100,000
health, neutral to soldiers, zombies, headcrabs and the player by
`ai_relationship`, held by `SetAbsOrigin`. Soldiers (`npc_combine_s`, the
grunt) made with `hle_spawnasync`; every grenade watched (`hle_nades`).
Every run finished; nothing closed the game.

**Short answer.** Yes, for the soldier, with the same citizen and the same
kind of relationship as the zombie: an `ai_relationship` with subject
`npc_combine_s` (the class), target the stand-in's name, disposition 1,
rank 99. Then a soldier finds it at once when facing it, aims and fires its
own bursts at it (every bullet **7**, the player's value too), throws its
own grenades at it (one squad member at a time), runs to cover when hurt
and comes back out, and follows it as it walks. No stand-in command beyond
HM-297's was needed.

| | What the soldier did | Runs |
| --- | --- | --- |
| Without the relationship | Nothing for 15 s, in clear sight 400 units away: a soldier doesn't hate a citizen on its own. | s120 |
| Sight | Facing it: `OnFoundEnemy` 0.7 s after the relationship, first hit 2.2 s after (s120); a squad of three all within 0.1 s (s122). Facing away 400 units off: not found in 20 s. | s120, s121, s122 |
| Sound | The soldier facing away: a combat `ai_sound` (type 1, 2000 units) at the stand-in turned it in 0.5 s, `OnFoundEnemy` 1 s after, first hit 2.2 s after. Behind s106's see-through barrier (1500,50, no way round): the same sound turned it to face the stand-in, but it never aimed, fired or moved in 45 s (the zombie there, s109, raged and stayed). | s121 |
| Aim and fire | `b_aim` most of the time it has it as enemy, `b_firing` in bursts, `b_reload` now and then. One soldier held: 50 hits in 30 s; three: 83 hits in 20 s; walked at 100 units a second: 111 hits in 30 s (s120), 147 in 35 s from three (s122). | s120 to s123 |
| Bullet damage | Every bullet **7** (585 hits over four runs, `sk_npc_dmg_smg1` 7, `skill` 2), the attacker the soldier (`npc_combine_s:cs`). The player's value is the same 7 (coop-requirements.md, `npc_combine_s`). | s120 to s123 |
| Kick | Never: walked through the soldiers (down to 8 units) no hit of 10 (`sk_combine_s_kick`) came. | s120, s122, s123 |
| Cover | The first soldier, hurt three times by 10 with the stand-in as attacker (`hle_damage`, as a client's shot might be sent, m3), ran 900 units to the map's cover markup (`ai_markup_hlvr` at 1196,456; it stopped at 1176,476), stayed 5 s, then came back towards the stand-in (`b_crouch` often, `OnFoundEnemy` eight times as it found it again). Unhurt soldiers held their ground or stepped a little. | s122 |
| Squad | Three in one squad (`squadname`): all took the enemy together; one at a time threw (s3 three times, then s2, s1, s3); they spread as the stand-in walked (moved 216 to 1055 units), with `b_signal` seen. | s122 |
| Chase | While it walked they mostly fired from where they stood, setting a nav goal only now and then: one soldier moved 107 units in 30 s (s120); in the squad the unhurt two moved 216 and 314 units in 35 s (s122). | s120, s122, s123 |
| Grenades | Thrown on their own at a held stand-in every 11 to 16 s, below. | s120 to s123 |

**Grenades.** What a throw makes is as HM-113 found: a new
`item_hlvr_grenade_frag` in the hand, let go about 1 s later, gone 8 s after
it was made.

| Grenade | Stand-in | Came to rest from the stand-in | Hit |
| --- | --- | --- | --- |
| s120 1189, 1201; s123 1194, 1209 | held | 15, 15, 15, 16 units | **68, 69, 68, 69** |
| s122 1194, 1204, 1227 | held | 20, 41, 43 units | **65, 55, 54** |
| s120 1228; s122 1244, 1289; s123 1219 | walking away at 100 | rested 231 to 253 units behind where it was at the let-go; 192 to 459 from it when it went off | none |
| s122 1266 | walking towards the thrower | 193 to the side (thrown from cover at 1996,112) | none |

So a held stand-in takes the blast as the game gives it: 75
(`sk_npc_dmg_fraggrenade`) less by distance, about 75 times (1 - distance /
175), within the radius of 175. A grenade thrown at a walking stand-in lands
behind it, with no lead: 130 to 160 units behind where it was when the throw
began, 230 to 250 behind where it was at the let-go, and in these runs it
had always walked out of the radius before the blast: none of the five hurt
it. The hit is read with the soldier as the attacker, not the grenade, so
m2 tells a blast from a bullet by its amount (not 7) or by the damage type:
the blast that killed s123's zombie was type 64 (blast) in `entity_killed`,
with the grenade as inflictor. The requirements give a player the same 75
from an NPC's grenade (coop-requirements.md, "A grunt's grenade").

**The stand-in never acted.** In all four runs (1,134 readings) it never
moved on its own (`drift` 0), never set a nav goal and never died; a citizen
carries no gun, so it can't shoot back.

**With zombies (s123).** One citizen stand-in, hated by soldiers and by
zombies at once through the two class relationships, was attacked by both:
the zombie swiped it 6 times (20 each), the soldier shot and threw at it. So
the citizen soldiers are told to hate is the one HM-297 chose for zombies;
nothing has to be chosen between them. The soldier kept the stand-in as its
enemy (rank 99) rather than the zombie, but its fire still hurt the zombie
beside the stand-in (two hits of 7), and its second grenade at the stand-in
killed the zombie (attacker the soldier, inflictor the grenade). Shots and
grenades at a client will hit whatever stands near that player, as they do
near the host's player.

### What broke, and what is left (soldiers)

- **No crash** in four runs, with `ai_relationship`s on soldiers, zombies
  and the citizen, three soldiers in a squad, and 13 grenades.
- **For HM-301 and m2:** soldiers take the citizen stand-in with one class
  `ai_relationship` (applied again for soldiers made later: the map makes
  all 8 of its own from templates). Their aim, fire, reloads, cover, squad
  and grenades are their own. A bullet's hit is 7 and needs no
  conversion; a grenade's is 75 less by distance; both name the soldier as
  attacker.
- **Map logic (not measured, for HM-301):** `a2_train_yard` makes its
  soldiers like `!player` while a zombie fight lasts (coop-requirements.md,
  "How the maps script it"); a class relationship at rank 99 would still
  make them shoot a client's stand-in then. Their `OnFoundPlayer` (music,
  speech) isn't fired by finding a stand-in.
- **Not measured:** sight range and field of view beyond 450 units; whether
  a soldier investigates a sound where it has a way there (in s121 it had a
  line of sight once turned); which of two stand-ins a squad picks
  (HM-301); a soldier's grenade picked up and thrown back (m4).

### Manhacks and barnacles (HM-300)

Probes s124 to s132 in `docs/research/enemies-runs/`, run on 2026-12-14 in
quiet no-VR games with HM-297's stand-in (a citizen, `npc_vr_citizen_male`,
padded to 100,000 health, neutral to the player and the other kinds by
`ai_relationship`, held by `SetAbsOrigin`, `rendermode 10`; not solid
where the table says so). New in the probe: `hle_hook` (any named outputs,
here the barnacle's `OnGrab` and `OnRelease`) and `hle_listen` (any named
game events) (addon/README.md). Every run finished; nothing closed the
game.

**Short answer.** The manhack takes the stand-in, but only once it has
been brought to it: it never noticed one by sight or sound, and after a
touch or one scripted flight to it, it fights it on its own for good,
cutting about once a second at chest height, **1** a cut. The barnacle
must **never** be given the stand-in: it ignores a citizen it isn't told
to hate (30 s held under its tongue), and one it is told to hate it grabs
at once, lifts a ragdoll copy of it to its mouth and kills the stand-in
outright 3.5 to 5 s later, whatever its health. So a barnacle on a client
stays each game's own (as today), and m4's lift can't come from the
stand-in.

#### The manhack (`npc_manhack`, `a2_drainage`)

In `a2_drainage`, where the manhack's model is loaded (HM-95), in the
corridor by HM-95's spot, mapped by s127 (floor 115 from 3875,-3450 to
3600,-3750). `sk_manhack_melee_dmg` 15, `sk_manhack_health` 15, `skill` 2.

| | What the manhack did | Runs |
| --- | --- | --- |
| Without the relationship | Nothing, 15 s held 320 away (a prop between) and 20 s walked past it, within 63 units. Whether it would hate a citizen on its own isn't shown: told to, it didn't notice either. | s128, s130 |
| Sight | Never, told to hate it by class (rank 99): 25 s held 260 units in front of it with a clear line (s131), 25 s walked past and under it (s130), 30 s held behind a wall (s128, s129). It hovers bobbing 45 to 90 units without turning: its yaw stays 0 whatever it is spawned with or set to (`SetAngles` lasted under 5 s, s131). | s128 to s131 |
| Sound | A combat `ai_sound` (type 1, 2000) at the stand-in: nothing. | s132 |
| Touch | Walked into it (solid in s129, not solid in s131): cut as it passed (1 each), the manhack pushed off, and within 1.5 s `OnFoundEnemy` and it went for it. In s130 the stand-in passed 65 units under it, told to hate it, with no cut and nothing after. | s129, s130, s131 |
| A scripted flight | One `aiscripted_schedule` (schedule 2, run to the stand-in, as the map's intro manhack is sent at `!player`): there in 2.2 s, then it cut the held stand-in 30 times in 33 s on its own, with no `OnFoundEnemy`. | s132 |
| Schedule 3 (set as enemy, HM-298's nudge) | Fired `OnLostEnemy` and nothing more; it took the stand-in only when it was walked into it 20 s later. | s129 |
| Chase | Once it has it, it follows a stand-in walking at 100 units a second, with its nav goal on it (54 units above its feet). | s129, s131 |
| Not solid | Cuts land the same on a stand-in after `DisableCollision` (8 in 20 s, s129) and on one not solid from the start (s131, s132). | s129, s131, s132 |

**Its cuts.** Every cut but one took **1** (52 of 53 over s129, s131 and
s132, the manhack named as attacker); one in s131, as it charged at about 230
units a second, took **101**, not explained. It cuts at 52 to 86 units
above the floor (the citizen's chest), 50 to 80 units from the stand-in's
feet, then backs off and comes again:

| Run | Stand-in | Cuts | Every | Backs off to |
| --- | --- | --- | --- | --- |
| s129 | walked, then held and not solid | 13 in 37 s | 0.7 to 6 s | 85 to 270 units |
| s131 | walked | 10 in 22 s | 0.6 to 5 s | 75 to 197 (half past 164) |
| s132 | held | 30 in 33 s | 0.8 to 1.3 s | 71 to 90 |

So the amount says nothing of the player's value: `skill_hlvr.cfg` gives
15 a hit, and a no-VR player took 3, 3 and 4 (HM-95, s66). m2 counts each
cut from the stand-in (amount 1, attacker a manhack) and gives the client
the player's value; what a VR player takes per cut is a person-only
check (coop-requirements.md, `npc_manhack`).

#### The barnacle (`npc_barnacle`, `a2_pistol`)

`a2_pistol`'s nine barnacles listed by s124 (mouths at 511 to 699, tongue
tips 16 units above the floor, `barnacle_grab_trigger` at each tip); the
runs used the lone one at 711,665 (`barnacle_with_resin`, mouth 511, tip
352, floor 336), renamed `bar`. Its cvars as the requirements give them
(pull 28 units over 4 s, 5 a pull, 9 or 17 once lifted, bite 50; health
24). `a2_drainage` wasn't used: its barnacles are the same class.

| | What the barnacle did | Runs |
| --- | --- | --- |
| Not told to hate it | Nothing: walked under the tongue and held there 30 s, solid, no grab, no damage. | s125 |
| Told to hate it (class, rank 99) | `OnGrab` at once: 0.5 s after the relationship as it was walked out from under (s125, solid), or as it arrived under the tongue (s126, not solid). Not solid doesn't stop the tongue. | s125, s126 |
| What it lifts | Not the stand-in: the game makes a `prop_ragdoll_attached` of the citizen, with its own copies of the clothes, at the tongue (417 one second after the grab, 470 after four, 478 at the end), while the stand-in itself stays where it is held. The ragdoll is visible: the stand-in's `rendermode 10` isn't on it. | s126 |
| Kept on the avatar | Holding the stand-in by `SetAbsOrigin` every tick didn't stop it: while held or walked after the grab, something moved it up to 215 units between ticks (`drift`). | s125, s126 |
| Its death | The stand-in's `OnDeath` fires at the grab; it is killed 5.2 s (s125) and 3.5 s (s126) after it: `entity_killed` with the barnacle as attacker and inflictor, damage bits 4202501 (crush, slash, always gib, remove no ragdoll), its whole 100,000 health in one hit. s126 also had a hit of 100 from the world 1.7 s after the grab. No pull hit of 5 came. | s125, s126 |
| After | The dead citizen stays where it was held (`IsAlive` false), the ragdoll stays at the mouth, the barnacle lives (24). | s126 |

So a barnacle treats a hated NPC as HL2's barnacle does any NPC: it turns
it into a ragdoll and eats it. The stand-in can't take that and stay
alive, and another class wouldn't help (it is what the barnacle does to
every NPC). What remains for barnacles: they must never be told to hate a
stand-in (they don't by default), and each game keeps its own barnacles
grabbing its own player (as built, coop-requirements.md, `npc_barnacle`),
which m4 starts from.

#### What broke, and what is left (manhacks and barnacles)

- **No crash** in nine runs.
- **For HM-301 and m2:** the manhack needs bringing to a client, as the
  scripted flying chase does today (HM-95's `flyAt`), or the map's own
  scripted schedules at `!player`; once there, a touch or one schedule 2 at
  the stand-in hands it over to its own AI, which keeps cutting and
  following. Its cut reads 1 (once 101), so m2 gives the client the
  player's value per cut. The barnacle gets no relationship to stand-ins
  and stays per game.
- **Not measured:** why the manhack doesn't see the stand-in (it saw the
  host's player from far off in HM-95's pair runs); whether a manhack
  goes for a citizen it isn't told to hate once it touches one; the 101
  cut and the barnacle's 100 from the world; the map's own manhacks sent at
  `!player` with a stand-in near; which of two stand-ins a manhack picks
  (HM-301); a manhack held by a client (m4).

### Target choice and side effects (HM-301)

Probes s133 to s143 in `docs/research/enemies-runs/` (s142 is a pair-run
route), run on 2026-12-14 in quiet no-VR games with HM-297's stand-in (a
citizen, `npc_vr_citizen_male`, padded to 100,000 health, neutral to the
enemies and the player by `ai_relationship`, held by `SetAbsOrigin`,
`rendermode 10`, not solid unless a table says so). New in the probe:
`hle_sinpick` (each enemy's distance and line of sight to several stand-ins,
and which one its nav goal is on; the host's player's place) and
`hle_sintrace` (what a trace with the shot, sight and player-solid masks
hits) (addon/README.md). Every run finished; nothing closed the game. The
recipe these lead to is in `docs/projects/P-8.md`, "The stand-in recipe".

**Short answer.** With two stand-ins hated at the same rank, a zombie goes
for the nearer one it sees and switches as they move; a soldier keeps the
one it has until that one is well away; a headcrab leaps at the one it
sees. But the rank beats distance: a zombie passed a stand-in hated at rank
0 for one hated at rank 99 more than twice as far (s143), so stand-ins must
carry the rank the host's player has, not HM-297's 99. Side effects: a
stand-in named like any NPC is shared and drawn, visibly, in the client's
game; one named `hlamp_*` is not shared, but P-7's whole-world compare
reports it and its clothes as present only in the host's game. Not solid
(`DisableCollision`) doesn't take it out of traces: it stops a soldier's
bullets meant for an enemy behind it. A map trigger that kills NPCs removed
a stand-in at once (solid or not).

#### Which of two stand-ins (s133 to s136, s143)

| Kind | Layout | What it did | Runs |
| --- | --- | --- | --- |
| Zombie | cA 250 in front, cB 600; same rank (99) | Went for cA (goal on it within 0.3 s of the relationship), 3 swipes. When they swapped places (cA 800 behind it, cB 140 in front) it had its goal on cB within 2.2 s and swiped it 7 times. While both walked across each other at 100 units a second its goal moved to whichever was nearer, four times in 23 s (`OnFoundEnemy` each time), and it swiped both (cA 2, cB 1). | s133 |
| Soldier | cA 300 in front, cB 700; same rank | Shot cA (30 hits in 20 s) and threw at it. After the swap cA was still the nearer (327 against 378 once the soldier had stepped back) and it kept shooting it (44 against 1). While they walked it kept cA even when cB passed 43 units from it and cA was 432 away; it changed to cB (`OnFoundEnemy`) only when cA was 737 away and cB 284, and then kept cB. | s134 |
| Classic headcrab | three headcrabs, cA (150 and 104 away, in sight) and cB (in sight of one only) | The two that saw only cA leapt at it once each (missed, as HM-298's deliberate miss) and then sat. The third, facing cB 120 units off, never noticed either in 50 s, nor did two made later with both in sight (s136). So a headcrab's choice is the stand-in it sees; with two in sight none chose in these runs. | s135, s136 |
| Zombie, ranks | cA 250 at rank 0, cB 600 at rank 99 | Went straight past cA to cB (goal on cB from the first tick, sprinting) and swiped cB 4 times. With cB made neutral, it turned to cA at once (rank 0) and swiped it 3 times. | s143 |

So the AI's own choice works between stand-ins: nearest for a zombie,
sticky for a soldier (it keeps its enemy, as HL2's soldiers do), the one in
sight for a headcrab; nothing of ours is needed (P-8's design question 1).
A hate at rank 0 is enough for a zombie to find and attack a stand-in.

#### The host's game and the client's (s142)

A quiet pair run (`hlamp-bot chapter --route
docs/research/enemies-runs/s142.route --quiet`; `a2_train_yard`, host's
player at 2400,300, client's at 1600,300): the host's game made two stand-ins
with the probe at the client's player, `hlamp_sin_c1` and then `sin_plain`.

- **`hlamp_sin_c1`** (named as the addon names its own entities, which
  `hlamp_world.lua` never shares): no copy or puppet in the client's game.
  The whole-world compare reported, in each step after it was made:
  `exists: npc_vr_citizen_male hlamp_sin_c1: host present, client absent`,
  the same for its four clothes (`baseballcap_curls`, `shoes_leather` and
  two unnamed `prop_dynamic`s, parented to it) and a `TeleportBuffer`
  (`basemodelentity`) parented to it. The recorder read alpha 255 for the
  stand-in and its clothes: `rendermode 10` isn't alpha, so the compare
  can't tell it is unseen.
- **`sin_plain`** was shared as any NPC: the client's game made a copy and a
  puppet (`hlamp_pup_1349`) with clothes, drawn at alpha 255 at the client's
  own feet ("1 living enemies' puppets look like the host's (1 with
  clothing)"); the compare matched the stand-in to its puppet and reported
  its children.

Every other difference in the run was there before the stand-ins (the two
players standing apart, the floating Xen flora, alpha on four props).

#### What else a stand-in touches (s137 to s141)

| What | Result | Runs |
| --- | --- | --- |
| Traces | A trace through a stand-in at chest height, with the shot, sight or player-solid mask, stops on it, solid or not solid alike; through empty floor nothing. | s137 |
| Real bullets | A soldier fighting a zombie with a not-solid stand-in (neutral to both, hated by neither) between them: 2 of the soldier's 7-damage bullets meant for the zombie hit the stand-in (the zombie took the other 6 and died). Once after the zombie died the stand-in took one hit of 28 from the soldier, not explained. | s138 |
| Props | A traffic drum dropped from 150 units onto a solid and a not-solid stand-in both ended upright on the floor 28 units to the side; one dropped on empty floor landed on its side. Whether either held the drum up for a moment wasn't watched. | s137 |
| The host's player | A stand-in moved through the player by `SetAbsOrigin` every tick, solid (s137) or not (s138), didn't move it (0 units in both). | s137, s138 |
| `npc_enemyfinder` | One made as the maps make theirs (spawn flags 66052, all round, 2048 units) found the no-VR player (`OnFoundPlayer` several times a second) but not a stand-in 300 units off in clear sight: not in 10 s unhated, and, hated (rank 99), only when it started to move 30 s later (`OnFoundEnemy`, then `OnLostEnemy` naming it). | s137 |
| Map triggers that act on NPCs | `a1_intro_world`'s unnamed `trigger_multiple` at -970,2790 (NPCs, no filter, `OnTrigger` kills `!activator`) removed a solid stand-in and a not-solid one in the tick each was moved into it. | s139 |
| `a2_pistol`'s boards | Every zombie there hates `bullseye_boards` at rank 4. A zombie made next to the boards (two places), and the map's own two near them, never moved or found anything in 65 s in either run, stand-in or not, so the boards question isn't answered. In s141 one board broke in the tick the stand-in was moved across the boards' line (`break_prop`; no zombie near it), and the bullseye was gone 25 s later; in s140 the same move broke nothing. | s140, s141 |

**From the map data** (`tools/entlump.py`, chapters 1 to 3; subjects,
dispositions and ranks are among the keys it can't name):

- **Relationships:** 18 `ai_relationship`s; their targets are `!player` (8:
  pigeons, and `a2_train_yard`'s zombies and soldiers liking the player
  during their fights), named bullseyes (`bullseye_boards`,
  `9658_fake_player`, `bullseye_second_combine`), named zombies and
  soldiers, and the class `npc_combine_s`. None names a citizen class or a
  name a stand-in would carry, so none reaches a stand-in; but the ones at
  `!player` make enemies spare the host's player and not a client's
  stand-in.
- **Triggers that NPCs set off** (spawn flags with NPCs or everything):
  despawn triggers that kill `!activator` (the one above; `a1_intro_world`'s
  `metrocop_trigger` and `citizen_trigger` and `a1_intro_world_2`'s
  `van_street_trigger`, each filtered to one named entity or model);
  13 of `a2_train_yard`'s 16 `trigger_hurt`s (clients and NPCs: the trains);
  stair triggers that set an animgraph parameter on `!activator`
  (`a2_pistol`, `a2_headcrabs_tunnel`); the zombie brick-wall triggers and
  `filter_headcrab_fall` (filtered to their own NPCs); two teleports behind
  `filter_multi`s.
- **`logic_npc_counter_aabb`** (`a2_pistol` 3, `a2_headcrabs_tunnel` 1, all
  `zombie_counter*`, off until enabled): the only output is
  `OnMinPlayerDist1` to the music's drums. Not probed; at worst a stand-in
  counted would move the drums.
- **`npc_enemyfinder`s:** 9 (`a2_pistol` 1, `a2_headcrabs_tunnel` 3,
  `a2_drainage` 3, `a2_train_yard` 2); s137's says they find a
  stand-in only when told to hate it, and late.

#### What broke, and what is left (HM-301)

- **No crash** in eleven runs and one pair run.
- **For m2:** the recipe in `docs/projects/P-8.md`. Above all: the rank
  (s143), the name (s142), the clothes and children (s142), bullets the
  stand-in catches (s138), and kill triggers (s139).
- **Not measured:** the rank the game gives the host's player (the recipe
  starts from 0); a headcrab choosing between two stand-ins both in sight
  (none noticed a second one); `a2_pistol`'s boards with a working zombie,
  and why no zombie moved there; `logic_npc_counter_aabb` with a stand-in in
  its box; whether a dropped prop rests on a stand-in for a moment; the
  hit of 28; a manhack's choice (it notices none by sight, HM-300).

### The enemies' hate, built (HM-320, P-8 m2)

HM-320 built the "Hated" and "!player" lines of the recipe in
`hlamp_standins.lua` (`docs/projects/P-8.md`). Probes s154 to s156 (one
quiet game, `entdump --script`) and two quiet pair runs, s157 and s158
(`hlamp-bot chapter --route docs/research/enemies-runs/s157.route --bots 0
--quiet`, with `HLAMP_PAIR_CONSOLE` set to a folder outside the repo for the
two games' consoles), all in `a2_train_yard`'s yard strip, on 2026-12-14.
In the pair runs the host's player stood 1,200 units away with `notarget`
and the scripted chase was off (`hlamp_sinchase 0`), so only the enemies'
own AI went for the client's stand-in (`hlamp_sin_1`); the research probe,
loaded in the host's game, read each hit with its attacker (`HLESINHIT`).

**What was built.** Once per map, while the game hosts: one
`ai_relationship` per kind (`npc_zombie`, the four headcrabs,
`npc_combine_s`, `npc_manhack`; never `npc_barnacle`), target the pattern
`hlamp_sin_*`, disposition 1, rank 0, applied once; then a copy of each of
the map's relationships at `!player` (the table `SIN.MIRROR`, taken from
the map data with `tools/entlump.py`, which now names `subject`,
`disposition`, `rank` and `reciprocal`: 39 in the campaign, 8 in chapters 1
to 3, 4 of them `a2_train_yard`'s fights and 4 pigeons) aimed at
`hlamp_sin_*` under the map's own name.

| What | Result | Run |
| --- | --- | --- |
| A pattern target (`hlamp_sin_*`) | Works: the zombie took the stand-in named `hlamp_sin_7` by the pattern. | s154 |
| An enemy made after the hate | Attacked without the hate applied again: z1, made 2 s after it, swiped the stand-in 8 times (20 each). The research note that the hate "must be applied again for enemies made later" (HM-297, HM-299) isn't so: the game applies an active relationship to new subjects. | s154, s155 |
| A stand-in made after the hate | Attacked at once: the zombie killed a new `hlamp_sin_7` 2 s after it was made, before the probe padded its health (a zombie doesn't hate a citizen by itself, s102). So nothing applies the hate again when the host makes a stand-in again, and a hate applied again would undo a map's relationship applied since. | s155 |
| Can the addon see an input? | No: script hooks `InputApplyRelationship` and `InputRevertRelationship` (`hle_relhook`) were never called. Hence copies under the map's names, which the map's inputs reach by name. | s156 |
| A zombie made near the client | 10 swipes of 20, attacker `npc_zombie:z1` (s157, final code; 8 in the first run). | s157 |
| A soldier made 500 units away | 33 bullets of 7 and one hit of 65 (its grenade), attacker `npc_combine_s:s1`, then a grenade's 66 (`item_hlvr_grenade_frag`) in the next step. | s157 |
| A headcrab made 80 units away | One leap, 10, attacker `npc_headcrab:h1` (two in the first run). | s157 |
| Two stand-ins at rank 0 | z2, the client's stand-in 200 away and a probe stand-in (`hlamp_sin_9`) 500: 9 swipes on the client's, none on the other. z3 from the other side (`hlamp_sin_9` 200, the client's 500): 8 swipes on `hlamp_sin_9`, none on the client's. The nearer one, either way. | s157 |
| The map's own template | `tunnel_interior_template` ForceSpawn: both its zombies went for the client's stand-in, 28 and 27 swipes of 20 between them in the two runs. | s157 |
| The map's like, then its revert | `relay_soldier_vs_zombies`: the two soldiers like `!player` while their raging zombie lives. With the client's player between them, 150 units off, in the open: no hit in 20 s, nor while the train left. When the zombie died, the copy reverted, but to what it held before the map applied it, not the hate: the soldiers stood with rifles lowered for 40 s. Applying the hate again by hand made them fire at once (s158, third run). Now the host hears the zombie's death (`entity_killed`; an `OnDeath` redirected to a script never ran here) and applies the hate again to those soldiers alone: 310 hits of 7 in the 40 s after (s158), 15 in s157. | s157, s158 |
| Crashes, the compare | None in any run (three probes, s157 twice, s158 four times). The compare's differences named no `hlamp_sin_*` entity and no relationship, and the client's game had none. | s154 to s158 |

**What reverts a map's relationship at `!player`** (map data): 5
connections in the whole campaign, 4 in `a2_train_yard` (the zombie's
`OnDeath`, the two zombies' `OnDamagedByPlayer`, a relay's `OnTrigger`),
which the host watches (`SIN.REVERT`), and one in
`a3_c17_processing_plant` fired by an unnamed `trigger_once`, which it
can't find: a client's stand-in stays neutral to those zombies after the
host's player is no longer.

**Not measured:** the rank the game gives the host's player (a player
without VR is ignored by enemies, so the two can't be compared in a quiet
run; 0 is the maps' own rank for `!player` and the game's default);
`a2_train_yard`'s other three relationships at `!player` (the bridges and
the second battle) one by one; whether the hate and a copy reach a new
enemy in a fixed order where both apply by themselves (a relationship that
starts active with no input to apply it: `relationship_bridge_lower_left_zombie_like_player`);
manhacks and the other headcrabs with the built code (m1 measured them with
the same relationship by hand).

### The stand-in's hits as the client's damage (HM-321, P-8 m2)

HM-321 built the "Its hits" line of the recipe in `hlamp_standins.lua`
(`docs/projects/P-8.md`): each tick the host puts back what the stand-in
lost and pairs it with the attackers its `OnDamaged` output named; each hit
by an enemy that counts goes to that player's game as `WNPCHIT` at the
player's value, and the host prints `STANDHIT` (what was read, what was
sent). Three quiet pair runs on 2026-12-14 in `a2_train_yard`'s yard strip
(`hlamp-bot chapter --route docs/research/enemies-runs/s159.route` and
`s160`, `s161`, `--bots 0 --quiet`): the host's player 1,200 units away with
`notarget`, the client's player at 2200,260 with its health set to 1000 so
no step killed it, enemies made by the research probe (`hle_spawnasync`).
The scripted chase was off (`hlamp_sinchase 0`) except for s159's
headcrabs and manhack; s160 and s161 set `hl_headcrab_deliberate_miss_chance
0`.

| Attack | The stand-in read | The client's player took (`WHURT`) | Run |
| --- | --- | --- | --- |
| Zombie's swipe | 20, attacker `npc_zombie` | 20 each, 4 and 5 swipes in 15 s | s159 (twice) |
| Soldier's bullet | 7, attacker `npc_combine_s` | 7 each: 48 and 50 in 35 s | s159 (twice) |
| Soldier's grenade | 65 and 66 (two throws), attacker the soldier | 65 and 66, sent with the grenade's id and taken as blasts (the client's blast count rose by them) | s159 |
| Classic, fast, armored headcrab's leap | 10, attacker the headcrab | 10 each: classic 1 and 2, fast 1 and 1, armored 3 and 3 in 20 s | s161 (each twice) |
| Poison headcrab's bite | 5, attacker `npc_headcrab_black` | 25 each, 8 bites from two of three | s160 |
| Manhack's cut | 1 | 15 each, 5 cuts in 20 s (its scripted flight on) | s159 (twice) |
| The host's shot (`hle_damage`, attacker the player) | 10 | nothing | s159 |
| A `trigger_hurt`'s hit (`hle_damage`, attacker a `trigger_hurt`) | 30 | nothing | s159 |

- **Headcrabs leap rarely.** Three of each kind made 120 to 150 units
  from the stand-in at once (s160) landed nothing in 20 to 25 s but the
  poison ones' bites; one at a time 80 units off (s161, where s157's leapt)
  every one landed 1 to 3. With the scripted chase on (s159), no headcrab's
  own leap landed in 25 s; only the scripted hits came (5 and 25).
- **The poison doesn't come back.** After 8 bites the client's player stood
  at 800 and was still 800 20 s later; single player brings it back slowly.
  The client's `hlamp_whurt` applies a hit as a slash or a blast, never as
  poison. Found work: HM-326, built below ("Poison on a client").
- **Hits twice for now.** The scripted hits still came alongside: a
  headcrab's 5, a poison headcrab's 25, a manhack's 3, and the addon's own
  blast for a grenade near an avatar (30 and 31 after the stand-in's 65 and
  66). HM-322 and HM-323 remove them kind by kind.
- **The stand-in** kept 100,000 health after every tick it was hit and was
  made once in each run; nothing crashed; the compare named no `hlamp_sin_*`.

### Zombies and soldiers on their own AI (HM-322, P-8 m2)

HM-322 took the scripted chase off zombies and soldiers (`S.OWN_AI` in
`hlamp_npcs.lua`), so a client's player is fought through its stand-in.
Checked in quiet pair runs on 2026-12-14 and 15: `hlamp-bot pair --world
--enemies --map a2_pistol` and `--grunts --map a2_train_yard`, and probe
routes s162 to s167 in `a2_pistol` (`hlamp-bot chapter --route ... --bots 0
--quiet`, the consoles kept outside the repo with `HLAMP_PAIR_CONSOLE`).
The routes are in `enemies-runs/` (s162 to s167).

**Zombies in `a2_pistol` don't find a silent stand-in.** Every zombie there
hates `bullseye_boards` at rank 4 (`relationship_zombies_hate_boards`, until
the boards break), above the stand-in's rank 0, so `--enemies` step 3's
zombie stood facing the boards. With the bullseye removed it still stood:

| Where the client's player stood (zombie at 450,650,336) | What the zombie did in 15 to 20 s | Run |
| --- | --- | --- |
| 150 units east, the host's player 530 off (and 100 off, `notarget`) | nothing | s162 |
| 48 units east | swiped the stand-in 10 times, 20 each; the client's player took 20 each | s163 |
| a real `npc_vr_citizen_male` (8 health) 150 units east | nothing: the citizen lived | s163 |
| 150 units south; and at the map's own zombie spot (747,719) with the client 150 off | nothing | s164 |
| told to walk there (`NpcForceGoPosition`) | walked 160 units: its path is fine | s165 |
| 90, 120, 200, 300 units east | nothing | s166 |
| an `ai_sound` (player, radius 600) at the stand-in, 200 off | nothing (whether the sound was made wasn't confirmed) | s167 |

Within touch range a zombie's own AI takes the stand-in and swipes at 20;
farther off, in this dark map, it notices neither a stand-in nor a citizen.
`a2_train_yard`'s zombies (an open yard) went for a stand-in 200 units off by
themselves (s157). So a zombie keeps the scripted walk, stopped 40 units
from the avatar (`near`; it counts as close until beyond its reach of 72,
so a new walk doesn't cut its swipes), and loses the scripted attack and
hit. `--enemies` step 3 (pair run, after the bullseye's removal): the zombie
went 129 units after the client's avatar, the client's puppet within 0.1
units of its path on average, and its own AI swiped the stand-in, 20 a
swipe (9 `STANDHIT`s of 20, no scripted attack).

**Soldiers.** No scripted chase at all. In `--grunts` step 3 a soldier
facing away after its fight once didn't see the stand-in in 40 s. Told
where it is (`UpdateEnemyMemory hlamp_sin_<slot>`, the input the maps'
enemy finders send for the player), it fired from where it stood: 23 hits,
7 each. Other runs: 389 and 358 units on foot first, 7 a bullet. Its own
grenades:

- One rested 75 units from the avatar's feet and its blast, caught by the
  stand-in, took 44 from the client's player.
- Two rolled into the rail's gutter 90 units off and hurt nobody (the
  addon's old blast reached over the gutter's lip; the game's doesn't
  reach the stand-in there).
- Once none came in 25 s and one made to (`hlamp_wnpcthrow` with no slot)
  landed 293 units off. Its next own grenade landed 52 off and hurt the
  client 52.
- In another run it threw none of its own in three waits of 25 s, and
  each one made to with no target dropped at its own feet, 488 units off.

So `hlamp_wnpcthrow` is still needed in the check when a soldier throws
nothing in 25 s. A soldier throws when its AI chooses, often not within
the check's time. The fallback throws at the client's avatar
(`hlamp_wnpcthrow <id> <slot>`, HM-113's aim), and its blast is still the
game's, caught by the stand-in. Step 3b takes up to three grenades.
- **Cover.** On its own AI a soldier once stood behind cover from the
  client's spot (1998,-35,-16), and step 4's shots met the world 30 times.
  The client's player now steps out to 120 units from it when shots keep
  missing.

- **A grenade bouncing off the stand-in** read 1 twice in 0.1 s, with the
  soldier as attacker, seconds before the blast. Sent as blasts, the client
  counted three. A soldier's hit of 2 or less that isn't its gun's is no
  longer counted (`SIN.BUMP`).
- **No scripted grenade blast.** The addon's own blast on an avatar
  (HM-113) is skipped for a player with a stand-in, so a blast counts once.
- **Nothing crashed.** The stand-in kept 100,000 health. The pair runs'
  world compare matched every listed entity, and no `hlamp_sin_*` was in
  it.

Found: a zombie in a dark map hears nothing from a client's player, so
without the scripted walk it would never come for a client farther than
touch range. Making a client's player heard (their footsteps and shots as
the game's own sounds at the stand-in) is found work for P-8. (HM-327,
below: that zombie wasn't deaf but asleep, out of the host's player's
view, and those stand-ins were also hidden from it.)

### Headcrabs and manhacks keep only the scripted approach (HM-323, P-8 m2)

HM-323 took the scripted attack and hit off headcrabs and manhacks
(`S.OWN_AI` in `hlamp_npcs.lua`), so only their own AI's attacks on the
stand-in reach a client's player, at the player's values (HM-321's table).
Barnacles are unchanged (no stand-in).

**Headcrabs** (all four kinds, "near"): the scripted walk brings one to 80
units from the client's avatar, then its AI has the stand-in until the
headcrab is beyond 160, when it is walked again. Probe s168
(`enemies-runs/s168.route`, a quiet chapter run on `a2_headcrabs_tunnel`,
`--no-tracks`): each kind made where `pair --crabs` makes it, 175 units
from the client's stand-in (the fast headcrab 70, as it doesn't walk
here), watched 25 s, first walked near and then left alone
(`hlamp_sinchase 0`). Leaps are the attack codes begun in the host's WNPC
lines; hits the host's `STANDHIT` lines.

| Kind | Walked near: leaps, hits | Left alone: leaps, hits | What the client's player took |
| --- | --- | --- | --- |
| classic | 2, 1 | 2, 2 | 10 a leap |
| armored | 1, 1 | 4, 2 | 10 a leap |
| poison | 2, 1 | 2, 0 | 25 a bite (read 5) |
| fast | 1, 1 | 1, 1 | 10 a leap |

So at this distance the walk neither adds nor costs leaps: with HM-320's
hate every kind noticed the stand-in 175 units off and came by itself,
unlike m1's probes (s111 to s119, before the hate by name), where most
leapt once and sat. Every one of the 9 hits sent the player's value, and
no scripted hit (`WNPCHIT` of 5 or 25 with no `STANDHIT`) came. The walk
stays for a headcrab farther off than it notices.

**Manhacks** ("once"): one scripted flight to the avatar's chest, then its
own AI for good, from the first look it is in reach or the first of its
own cuts on the stand-in (`hlamp_wnpcinfo`'s `own=<flights>,<handed>`).
In `pair --world --manhacks --map a2_drainage` (quiet, passed) the
manhack's first cut came 1.1 s after it was made; one flight was sent,
then its own AI cut the stand-in four times in about 8 s, 1 each read
and 15 each to the client's player, with no scripted attack. Its puppet
shows the attack code for a second after each of its own cuts.

Found: `pair --world --map a2_headcrabs_tunnel`, and so `--crabs`, fails
most runs at its world step on a template's prop (HM-328), also with the
addon from before m2.

### Poison on a client (HM-326, P-8 m2)

A poison headcrab's bite on a client's stand-in reached the client's game as
25 (`sk_headcrab_poison_accumulate_dmg_amt`), but as a slash, so it never
came back (s160). HM-326 measured whether the game itself gives poison back.

- **The game does it (s169, one quiet game in `a2_pistol`, real time):** the
  player at 100 took 25 by `TakeDamage`. As a slash (4) it stayed at 75 for
  20 s. As poison (`DMG_POISON`, 131072) it read 75, then 85, 95 and 100
  two, four and six seconds later; the same with a poison headcrab as the
  attacker, and with poison and paralyze together (163840). Skill 2 read
  `sk_headcrab_poison_do_poison` 2 and `sk_headcrab_poison_npc_damage` 20.
- **Built:** the client's `hlamp_whurt` applies the hit as `DMG_POISON` when
  the enemy id's class is a poisoner (`S.POISONERS`: `npc_headcrab_black`;
  our copy's class, else the world's class for the id). `hlamp_whealth`
  counts them (`poison=`). Nothing new crosses the network: the hit's id
  already names the headcrab.
- **On a client (s170, quiet pair run in `a2_train_yard` at real time,
  `hlamp-bot chapter --route docs/research/enemies-runs/s170.route --bots 0
  --quiet --no-tracks`):** the client's player at 100, one poison headcrab
  at a time 80 units from the stand-in. Seven bites (three and four), each
  read 5 on the stand-in and sent as 25: the client's player went 100 to 75
  and was back at 100 in 5 to 7 s each time, 10 about every 1.5 to 2 s, the
  rate of the single game. A classic headcrab landed no leap in its 25 s
  (they leap rarely, above); its slash path is unchanged. The stand-in kept
  100,000 health, no script error, the compare clean.

### Why a2_pistol's zombie never came: asleep, not deaf (HM-327, P-8 m2)

HM-322 kept a scripted walk for zombies because `a2_pistol`'s zombie never
came for a stand-in 90 units off or more ("a dark map", s162 to s167), and
thought a client's player needed to be heard. HM-327 looked for what single
player's zombie uses to notice the player. Quiet pair runs on 2026-12-15,
`hlamp-bot chapter --route docs/research/enemies-runs/s17N.route --bots 0
--quiet` (s171 to s180), the scripted chase off on the host
(`hlamp_sinchase 0`), the research probe watching the zombie
(`hle_sinwatch`, with a line of sight traced from its middle to the
stand-in's). The host's player stood at its usual 934,435 unless said.

**Short answer.** A zombie the host's player can't see doesn't think at
all: it never turns, walks, senses or even settles onto the floor. Every
zombie of s162 to s167 was made at 450,650, which is such a place; the
stand-ins east of it were also behind something at eye height. Sound had
nothing to do with it. With the host's player's view on it, a zombie finds
a stand-in by sight, walks to it and swipes it with its own AI. So the
scripted walk stays for zombies (it is what moves a sleeping one), and
keeping the enemies near a client awake is found work.

| Run | Zombie, client's stand-in | What the zombie did |
| --- | --- | --- |
| s171 | 450,650 facing east; 650,650 (s166's 200) | Nothing in 15 s. The trace met the world at 537,650,381, 45 units above the floor. `b_can_see_enemy` false. Its speed read 0,0,-19.3 throughout: made 1 unit into the floor (there at 337.2), it never settled. |
| s171 | the same, with a combat `ai_sound` (volume 2000) at the stand-in three times; then `UpdateEnemyMemory hlamp_sin_1` | Nothing. |
| s171, s172 | 450,450 facing north; 450,650 (200, a clear line) | Saw it at once, there in 4 to 5 s. It stood 24 units off playing its swipe (`b_melee`) and no hit landed (not settled: too close, or a pistol clip that falls there). |
| s172 | 450,450 facing north; 450,600 (150) | Saw it at once, there in 5 s, 8 swipes of 20, each sent to the client as 20. |
| s172 | 450,450 facing south, away; 450,700 (250) | Turned and saw it within 1.5 s, stopped 62 off, 11 swipes of 20. |
| s173 | `a2_train_yard` 1950,300 facing it; 2200,260 (250) | Saw it at once, stopped 63 off, 10 swipes of 20. |
| s173 | 2350,300 facing away; 2200,260 (155) | Turned within 3 s, stopped 70 off, 12 swipes of 20. |
| s174 | 450,650 facing east, the boards' bullseye standing, then removed; then a new one | 150 south, a clear line: nothing in 40 s, nor the new one in 20 s. |
| s175 | 450,650; player sounds (`ai_sound` type 4) at the stand-in five times, then a combat sound on a new one | Nothing: never turned. |
| s176 | made at 450,650 8 units above the floor | Hung there, 8 units up, for 20 s: nothing moved it, not even falling. |
| s177 | 450,650, 150 south; after 10 s the host's player (`notarget`) moved to 450,400, in view of it | Nothing for 10 s; 3 s after the host's player came, it dropped, turned, saw the stand-in and walked to it. Back at 934,435, `ai_efficiency_override 1` and a new zombie: nothing. |
| s178 | 450,650, 150 south: `ai_use_efficiency 0` with `ai_use_think_optimizations 0`; `UpdateEnemyMemory` with a clear line; the `Wake` input | Nothing, each 15 s. |
| s180 | 450,650, 150 south: `pvs_flowtype 1` ("flow through spawn groups for vis: always visible") | Woke at once and walked, but to 369,526, 87 units from the stand-in, never seeing it (`b_can_see_enemy` false) and no swipe in 15 s. |
| s180 | `npc_thinknow` on a new one three times | Nothing. |

What this means:

- **The cause is the host's player's view** (its PVS), not light or
  sound. The game runs no thinking for an NPC outside every player's view;
  the host's game has one player. In single player the zombie that hunts the
  player is in view by then, so it never comes up. For a client far from the
  host's player it is the rule, for every kind (the soldier that "didn't
  see" the stand-in in HM-322's `--grunts` may be the same).
- **What the scripted walk does** is wake it: an `aiscripted_schedule`
  runs a sleeping NPC (HM-322's step 3 zombie walked 129 units and its own
  AI then swiped). That is why the walk works and has to stay for now.
- **Sound** turns a zombie that is awake (s109) but doesn't send it walking
  (s107, s171), and a sleeping one hears nothing (s175). A client's
  footsteps as AI sounds wouldn't bring a sleeping zombie, so none were
  built.
- **What woke one from a script:** only `pvs_flowtype 1`, a whole-game
  setting that makes the game treat every place as in view. Its cost
  (every NPC of the map thinking, what the host's own client is sent) and
  whether the woken zombie then goes for the stand-in (s180's didn't in
  15 s) aren't measured.

Not built (then): `S.OWN_AI`'s `npc_zombie` stays "near". Found work for P-8 m2:
keep the host's enemies near a client's player awake (measure
`pvs_flowtype 1` and anything narrower, such as an entity that counts as a
viewer at the stand-in), then let zombies, and whatever else sleeps out of
the host's view, lose the walk.
(HM-329, below: built as a wake, and the walk is gone.)

### Keeping the host's enemies near a client awake (HM-329, P-8 m2)

HM-329 looked for a way to keep an enemy near a client's player thinking
as it would near the host's. Quiet pair runs on 2026-12-15 in `a2_pistol`,
`hlamp-bot chapter --route docs/research/enemies-runs/s18N.route --bots 0
--quiet` (s181 to s187, s186 also with `--fast 16`), the consoles kept
outside the repo. As in HM-327: the host's player at 934,435 (`notarget`),
a zombie made at 450,650 out of its view, the client's stand-in 150 units
south at 450,500, the scripted chase off (`hlamp_sinchase 0`), watched with
`hle_sinwatch`.

**Short answer.** No setting or entity keeps the host's enemies awake for
a client. What works is waking one: an enemy once woken keeps thinking out
of the host's view while it has an enemy, and an idle one there sleeps
again. Built: zombies and soldiers are woken for the client's stand-in by
one short scripted schedule, and the scripted walk is gone.

| Run | What was tried on a zombie at 450,650 | What it did |
| --- | --- | --- |
| s181 | made with `spawnflags 1024` (Source 1's "think outside PVS") | Woke in about 4 s, saw the stand-in, walked to it (22 units off). |
| s181 | a `point_camera` at the stand-in, turned on | Nothing in 20 s. |
| s181 | `pvs_flowtype 1`, a new zombie | Nothing in 30 s. (s180's zombie that "woke" with it walked to 369,526 and never saw the stand-in: s182 shows a zombie made there sometimes wakes by itself and walks there.) |
| s182 | `spawnflags 1024` again; a soldier with and without it | The zombie woke in 6 s and walked to the stand-in. The soldier without it did nothing in 20 s; with it, it turned and shot the stand-in (7 a bullet). |
| s183 | `ent_keyvalue`, `ent_setkeyvalue` (no such commands), inputs `AddSpawnFlags`, `SetSpawnFlags`, `AddOutput "spawnflags 1024"` (refused: outputs only) | Nothing: the flag can be given only when an NPC is made. VScript has no setter either (`hle_methods`). The map's enemies are made without it. |
| s184 | one `aiscripted_schedule` "set the goal entity as enemy" (3, combat), the stand-in the goal, removed after 1 s (`hle_sched`) | Woke at once, walked to the stand-in and kept at it for 25 s out of view. |
| s184 | one "walk to the stand-in" (1) that anything interrupts, removed after 1 s | The same; 7 swipes of 20. |
| s184 | the host's player in view of it for 4 s, then back out of view | Woke, walked to the stand-in, 11 swipes of 20 after the host's player had left. |
| s185 | one "walk to" an `info_target` at its own feet (woken, told nothing) | Turned towards the stand-in, then stood (twice): idle, it sleeps again. |

What this means:

- **The sleep is per enemy and comes back.** An enemy out of every
  player's view doesn't think until woken, and thinks again only while it
  has something to do (an enemy, a schedule). So a wake must give it the
  enemy, and has to be repeated when it goes idle (the client's player out
  of sight, then back).
- **`pvs_flowtype 1`** didn't wake one reliably (none in s181's 30 s) and
  would make every place count as seen for the whole game, so it isn't
  used. Its frame cost wasn't worth measuring further.
- **Spawnflag 1024** works but only on an NPC made with it; giving the map's
  enemies a copy made with it would lose their map outputs.
- **Soldiers sleep the same way** (s182; HM-322's `--grunts` soldier that
  "didn't see" the stand-in was likely one), though one made at the same
  place in s185 woke by itself.

**Built (`hlamp_npcs.lua`).** `S.OWN_AI`'s `npc_zombie` and `npc_combine_s`
are "wake": never sent by the scripted chase. While another player's
avatar is such an enemy's nearest player (within 768 units, nearer than
the host's player), in a clear line from its eyes to the avatar's chest
(`S.clearShot`, what it would see awake), and it stands still with no hit
of its own in the last 5 s, `S.wakeAt` gives it one `aiscripted_schedule`
(schedule 3, the stand-in as its enemy, combat, interruptible by anything),
removed after 1 s, at most every 5 s. Everything after is its own AI:
`hlamp_wnpcinfo` counts the wakes (`wakes=`). `hlamp_sinchase 0` keeps the
wakes (a wake isn't a chase). The pair check's step 3 client now waits at
450,500 (`CLIENT_SEEN`), in a clear line from the zombie.

**Results.**

- **s186, s187 (scripted chase off):** a zombie at 450,650 was woken at
  once and came 130 units by itself to 22 units from the stand-in at
  450,500, twice. At that spot it then stepped about without swiping in
  20 to 30 s, as zombies given the stand-in by spawnflag 1024 or a schedule
  did in s181, s182 and s184 (and as s171's did): the place, not the wake
  (the pair check's zombie at the same place swiped). With the stand-in at
  450,600 a zombie from 450,750 came and swiped 4 times, 20 each. Five
  zombies made out of view slept while the client's player was far; once it
  came among them all five turned to it, four walked, two swiped (15 hits
  of 20); one stood with a prop in its line.
- **`pair --world --enemies --map a2_pistol` (quiet):** step 3 passed: the
  zombie, woken (2 wakes) and never sent (`own=0,0`), went 88 units after
  the client's avatar and swiped the stand-in, the client's player losing
  20 a swipe (9 zombie `STANDHIT`s in the run), no scripted attack. This run needed a
  local, uncommitted skip of step 1's bone-merge test for a pipe headcrab:
  that step fails on this map also without HM-329's changes (found work,
  HM-330).
- **`pair --world --grunts --map a2_train_yard` (quiet):** passed: the
  soldier went 145 units and shot the stand-in on its own AI (7 a bullet),
  and its own grenade's blast took 42.
- **The host's frames** (s186, `hle_rate` against the console log's clock):
  five zombies asleep against the same five woken and fighting. At the
  default 4 times speed the game kept up in both (356 and 357 frames a real
  second at 90 a game second). With `--fast 16`, where the game can't keep
  up, about 400 frames a real second asleep and 475 woken: no cost shows
  above the noise of so short a window. A woken enemy costs what it costs
  near the host's player, and only enemies near a client are woken.
- Nothing crashed; no script error.

### A fast headcrab that missed stands where it landed (HM-331, P-8 m2)

The m2 gate (HM-324) saw `pair --world --crabs --map a2_headcrabs_tunnel`
(quiet) fail 2 of 3 runs on the fast headcrab: it leapt once at the
client's stand-in (the client's player at 2320,1752, within its reach, as
it doesn't walk here), missed, landed about 100 units past it near
2403,1693 and stood idle for the rest of the 40 s, inside the scripted
approach's 80 to 160 units, so nothing walked it back.

**Woken there: no.** Giving the "near" kinds `S.wakeAt` (HM-329's wake)
while in reach was tried first, in 4 quiet pair runs: the missed fast
headcrab was woken every 5 s (8 wakes) and still stood idle. Taken out
again. (In one of those runs an armored headcrab, walked to 24 units from
the stand-in, backed off to about 150 units and came again three times
without a leap; a classic headcrab did the same later with no wake at all,
so that's its own: HM-332.)

**The host's own player gets the same** (probe s188,
`enemies-runs/s188.route`, a quiet chapter run, 2026-12-15): the host's
player at 2320,1752 (`god`, in view), the client far.

| Step | What | What the fast headcrab did |
| --- | --- | --- |
| A | made at 2405,1693 facing away (yaw 30), the host's player 104 units off | Stood there 20 s. |
| B | the same with the client's stand-in there instead (host far, `notarget`) | Stood there 20 s. |
| C | made at 2250,1752 three times, the host's player 70 units off | Each leapt once over the player (about 70 units up at its top), landed at about 2391,1695 and stood there for the rest of 15 s. |

So after a missed leap this kind stands at that spot against any player:
it's the game's own fast headcrab in this corridor (it doesn't walk here,
probe s63), and the addon is unchanged. Only the check changed: in
`pair --crabs` a fast headcrab that stood 8 s idle with no hit since its
last leap is removed and made again, up to 5 times (`CRAB_IDLE`,
`CRAB_TRIES`), and only its own leaps count.

**Results** (quiet `pair --world --crabs --map a2_headcrabs_tunnel`,
2026-12-15, the addon as at HM-330): with up to 3 tries, runs 1 to 3
passed (the fast headcrab hit on its first leap twice, on the second once)
and run 4 failed with three misses in a row, so the tries went to 5. With
5: one run passed on the first leap, one on the third, and one failed on
the classic headcrab backing off (HM-332, above). Every fast headcrab hit
sent 10 to the client's player and no scripted attack was played.

### A walking headcrab walked onto the stand-in, and the ledge beside it (HM-332, P-8 m2)

`pair --world --crabs --map a2_headcrabs_tunnel` (quiet) sometimes failed
on a walking headcrab (classic or armored): walked to 30 to 55 units from
the client's stand-in at 2425,1735,-139, it turned round, went back to
about 160 units, was walked in again, and so on for 40 s with no leap.

**Its own AI backs off when too near to leap** (probes s189, s190, quiet
chapter runs, 2026-12-15; the host's player at the client's spot, `god`,
in view, or the client's stand-in there with the host far and
`notarget`):

| Probe | Made | What it did |
| --- | --- | --- |
| s189 | classic x3, armored x2, 45 units from the host's player | Leapt from 37 to 52 units at once; after a leap that landed close, one classic backed off to 235 units and leapt again from 210, one armored to 138. |
| s190 | classic, 25 units off, x2 by the host's player, x2 by the stand-in | All four first backed off, to 160 to 170 units (one to 268), turned and leapt from there; the same against either. |
| s191 | classic x4 where `pair --crabs` makes it (175 units), by the host's player | Leapt by itself from 175, then went on leaping and backing off; none stood still for good. |

So backing off to leap is the game's own. Two things in the addon cut it:
- **The walk didn't end in reach.** The scripted walk (an
  `aiscripted_schedule`, run to a goal entity at the avatar's feet) is
  removed once the headcrab is within `near`, but the headcrab walks on to
  the goal: with `near` 160 it still arrived at about 25 units (pair runs'
  `hlamp_wnpcinfo` tracks). It then had to back off, and once it was
  beyond `far` (160), it was walked in again, before it could leap.
- So the goal of a "near" kind's walk is now a point `STANDOFF` (0.75) of
  its `near` short of the avatar, on the line from the headcrab: the walk
  itself ends there. The walking headcrabs' `near`/`far` went from 80/160
  to 160/320, so it is walked to 120 units and left to its AI until beyond
  320 (its back-off reached 310 once). The fast headcrab keeps 80/160.

**The ledge.** A headcrab whose leap misses can land on a ledge beside
the client's spot, at about 2425,1774,-112 (39 units from it, 25 up), and
stand there turning for good (pair runs, 3 times). s192 made one there
(classic and armored, 20 s each): it stood there with the host's own
player below just the same as with the stand-in, never leaping. It's the
map's, so the addon is unchanged for it; `pair --crabs` now makes a walking
headcrab again too when its leap missed and it stood 8 s with no hit
(HM-331's rule, which was only the fast one's). Waking it there
(`S.wakeAt` every 5 s, 8 wakes) was tried first and did nothing.

**The check.** A walking headcrab must have got 64 units from where it
was made at its farthest (it may back off to near its start by the end),
and the host's player is `notarget` for the step: in one run a headcrab
that backed off past the middle went for the host's player instead.

**Results** (quiet `pair --world --crabs`, 2026-12-15): the tries before
the walk's new end (`far` 280, then `near` 160, then the wake) passed 3 of
13 runs: the headcrab still walked onto the stand-in, then backed off past
`far` (towards the host's player, before `notarget`) or stood by it. With
the walk's new end but before the check made a walking headcrab again, 3
of 6 (the ledge). With the final change, 6 of 8 passed, the last 4 in a
row. Of the other two,
one failed before the crabs (the host didn't draw the client yet, "see
each other") and one at step 4: an armored headcrab that hit and then
leapt onto the ledge, where the client's shots met the ledge's edge
(HM-333). A walking headcrab was made again in 5 of the 8 runs (an armored
one up to 5 times), so the ledge is common.
Every hit sent 10 (25 for the poison headcrab) and no scripted attack was
played; the walking headcrabs hit within 15 to 25 s of being made, not 21
to 40.

**What the ledge is (HM-333, probe s193).** Traces across the corridor
(`hle_profile`, `hle_scan`, `hle_los`, added to the probe script) show a
pipe along the wall, not a ledge: its crown at about y 1768, z -101 (the
floor is -139), from x about 2372 to 2452, with a gap of about 14 units
behind it to the wall (y 1782). A headcrab that lands there sits in that
gap, its origin about 2425,1774,-112, below the crown. The floor ends at
about x 2450 (past it a drop). A ray from a player's eyes (64 up) to the
headcrab's middle clears the crown from y 1735 to 1750 only just, and
meets it from y 1720 or farther (at 2425,1768,-101, the miss HM-332's
failed run named); from along the pipe at y 1735 to 1750 (x 2345 or 2505)
it clears. So `pair --crabs` step 4 now steps the client's player to y 1746
beside the pipe (x clamped to 2380 to 2440) when the headcrab is behind
it, and shoots from there, as a player would step up to see it. Nothing in
the addon changes: the headcrab's place is the map's and its AI's.

## A client's attacks against the host's (P-8 m3)

HM-335 asked, for each enemy kind of chapters 1 to 3, what the host's own
pistol shot (head and body), thrown object and frag grenade take from it in
the host's game, how a script can make each one in a quiet no-VR game, and
what a client's request takes today, so that m3's side-by-side check
measures against the game and not against our own formula (RQ-33).

Runs `s194` to `s202` in `docs/research/enemies-runs/`, on 2026-12-15, in
`a2_train_yard`'s yard strip (floor about -14 at y 300, rails along it) at
difficulty 2 (Normal), with the probe's new `hle_hit`, `hle_globals` and
`hle_dimethods`. Most targets are padded stand-ins (`hle_standin`: the
health put back after each hit, every hit's amount logged) held in place
(`hle_sinpath`), so one target shows many hits.

### What a script can make

- **A script's damage is never scaled by where it lands.** `TakeDamage`
  of 8, `DMG_BULLET`, from the host's player, at a zombie's `eyes` or 12
  below its `chest`, from the front, the back or with a push, took 8 every
  time; the same at a soldier's head and body, at every headcrab from the
  front, the back and above, and at a manhack (s194). The damage info has
  no hit group to set (`hle_dimethods`: 38 functions, none for a hit group
  or a bone), and no global function fires a bullet (`hle_globals`: 232
  functions; `TraceLine`, `TraceHull` and `CreateDamageInfo`, nothing like
  `FireBullets`). The world as the attacker took the same as the player.
- **The game doesn't apply `sk_dmg_inflict_scale<skill>` to it** either: 8
  from the player took 8 at skill 1 (scale 1.5), 2 and 3 (0.75) (s202).
- **The game's own bullets do scale.** No gun fires without VR (s29 to s31),
  but a Combine soldier's bullets go through the game's shot (7 each,
  `sk_npc_dmg_smg1`). On padded targets (s197, s199): a zombie took 7 (26
  hits) and 12 or 13 (5 hits: 7 times `sk_zombie_dmg_head` 1.75 is 12.25);
  another soldier, made hated by name, took 7 (21) and 10 or 11 (2: 7 times
  `sk_combine_dmg_head` 1.5); headcrab, poison and fast headcrabs and a
  manhack took only 7 (5, 20, 22 and 3 hits). So the game scales a bullet
  by its part, and the fraction is kept between hits (12.25 shows as 12 or
  13), as Source keeps it.
- **The armored headcrab's shell stops the game's bullets.** Padded and
  held 400 in front of a firing soldier, four armored headcrabs took no
  bullet damage in 20 s each (s199, s200), while every other headcrab took
  20 or more. Each turned to face the soldier on its own, even one made
  facing away, so a shot from behind was never seen. Whether the soldier
  fired at them at all wasn't logged. The soldier's grenades did hurt them
  (64 to 68). A script's damage goes through the shell from any side (s194),
  so the shell can only be modelled by the addon.
- **A thrown object** is the game's own when the host's game throws it
  (`ApplyAbsVelocityImpulse`, s42, s43): what a prop takes from a kind is
  the game's physics damage, read below.
- **A frag grenade can be armed by a script.** An `item_hlvr_grenade_frag`
  spawned by a script lies unarmed; the input `ArmGrenade` pulls its pin
  (its handle flies off) and it goes off 6.9 s later (s194, s195, s196).
  `Arm`, `ExplodeNow`, `Detonate` and `Explode` did nothing (s194).
- **Its blast is the NPC grenade's, whoever armed it:** 75
  (`sk_npc_dmg_fraggrenade`) less by distance, about 75 times (1 - d / 175),
  not `sk_plr_dmg_fraggrenade` 125. Armed by the probe (the host's player as
  the input's activator) or from the console, a zombie about 46 away took
  55 and 56 (s195). What a grenade thrown by a VR player takes can't be
  seen without a headset. The world in the way stops it: a target lying
  past a rail from the grenade took nothing (s196: a zombie 145 away, a
  soldier 103 away; s195: a fast headcrab 41 away), as the addon's own
  blast code already says ("a grenade in a rail's gutter").
- **A barnacle** took 8 from 8 (24 to 16 to 8 to 0, s202). Barnacles stay
  each game's own until m4.

### The table

The pistol fires 8 (`vr_energygun_dmg`). "Host" is what the host's game
takes for that attack; "Client today" is what the host applies for a
client's same attack now (`S.npcShot`, the thrown path's speed table, and
for a grenade nothing). d is the distance from where the grenade lay to the
target's origin.

| Kind | Attack | Host | How it was made | Client today | Gap |
| --- | --- | --- | --- | --- | --- |
| Zombie | Pistol, head | 14 (8 x 1.75) | Soldier bullets: 7 body, 12 or 13 head (s197) | 14 (`sk_zombie_dmg_head`) | none |
| Zombie | Pistol, body | 8 | s197 | 8 | none |
| Combine soldier | Pistol, head | 12 (8 x 1.5) | Soldier bullets on a soldier: 7, 10 or 11 (s199) | 8 (`sk_npc_head` 1) | **4 short** (RQ-33) |
| Combine soldier | Pistol, body | 8 | s199 (`sk_combine_dmg_chest`, `_stomach`, `_arm`, `_leg` all 1) | 8 | none |
| Headcrab | Pistol | 8, no head scale | 7 for every bullet (s197) | 8 | none |
| Armored headcrab | Pistol, from the front | 0 | No bullet took health in 4 x 20 s (s199, s200) | 8 | **8 too many**: the shell isn't modelled |
| Armored headcrab | Pistol, from behind | not seen | It always turned to face the shooter (s199, s200) | 8 | unknown |
| Poison headcrab | Pistol | 8 | 7 each (s199) | 8 | none |
| Fast headcrab | Pistol | 8 | 7 each (s199) | 8 | none |
| Manhack | Pistol | 8 | 7 each (s199) | 8 | none |
| Barnacle | Pistol | 8 (script, s202) | each game's own (m4) | its own game's | none in m3 |
| Zombie | Drum (25) | 0 under about 600; 5 at 639; 100 from 671 to 1043; 500 from 1155 (glancing: 5 or 10) | s42, s43, s198 | 5 from 600, 100 from 680, 500 from 1100 | 1100 to 1155: 500, not 100 (s198 1006 took 100) |
| Combine soldier | Drum | 100 at 670 and 1005 | s198 | as the zombie | none seen |
| Headcrab | Drum | not struck in 5 throws (the drum passed it) | s198, s201 | as the zombie | not measured |
| Armored headcrab | Drum | 10 at 554 and 629; 100 at 907 and 1138; glancing (kept its speed) 10 at 858 | s198, s201 | 0 under 600, 5 at 600 to 680, 500 from 1100 | **10 not 0 or 5** at 550 to 680; **100 not 500** at 1138 |
| Poison headcrab | Drum | 100 at 804 | s198 (struck once in 5) | 100 | none seen |
| Fast headcrab | Drum | 10 at 628; 100 at 896 and 1124; glancing 10 at 856 | s198, s201 | as the armored one | **10 not 5** at 628; **100 not 500** at 1124 |
| Manhack | Drum | not struck in 5 throws (it moves) | s198, s201 | as the zombie | not measured |
| Zombie | Light object | cardboard box (4.1): 5 at 906 and 1139; paint can (1.4) broke on it at 993 and 1289 and took nothing; bucket (6.4) not struck | s198, s201 | 0 for anything under 5 | **5 not 0** for a light box |
| Zombie | Frag grenade | 68 at d 20, 55 at 46, 50 at 62, 37 at 93, 34 at 100; 0 at 174 | s195, s196 (script-armed) | **nothing**: a client's grenade goes off only in its own game | **all of it** |
| Combine soldier | Frag grenade | 59 at d 37 | s195 | nothing | all |
| Headcrab | Frag grenade | 58 and 59 at d 43 | s195, s196 | nothing | all |
| Armored headcrab | Frag grenade | 60 at d 41 (the shell doesn't stop a blast) | s195 | nothing | all |
| Poison headcrab | Frag grenade | 59 at d 44 | s195 | nothing | all |
| Fast headcrab | Frag grenade | 64 at d 32, 65 at d 30 | s196 | nothing | all |
| Manhack | Frag grenade | 43 at d 78 (hovering, not held) | s197 | nothing | all |

The numbers fit 75 (1 - d / 175) within 3, d a little shorter than the
distance to the origin (to the target's box, as Source measures it). One
blast didn't fit: in s195 a zombie 80 from the grenade took 44 and another
150 away, standing behind it, took 45; it is left out.

### Gaps, and what m3's later tickets need

- **The side-by-side check (HM-336) can't give the host's player a gun.** A
  script's damage is never scaled by part (s194), so dealing the client's
  shot with `TakeDamage` on the host's twin is our formula again. The
  game's own reference for a shot is a soldier's bullet: on a padded twin,
  each hit's amount over 7 is the game's scale for that part. The check can
  compare a client's 8 with 8 times that scale (or use this table's
  numbers, each from a named run). Thrown objects and grenades can be the
  host's game's own: a drum given the same speed at the twin
  (`ApplyAbsVelocityImpulse`), a grenade armed by `ArmGrenade` the same
  distance from it.
- **Shots (HM-337):** the soldier's head is scaled by `sk_combine_dmg_head`
  (1.5), its other parts by `sk_combine_dmg_*` (all 1). The armored
  headcrab's shell has to be modelled: a client's shot from the front took
  8 where the game's took nothing. Which side the shell covers (behind,
  below, during a leap) wasn't seen and needs a probe that holds its facing.
  `S.npcShot` also multiplies by `sk_dmg_inflict_scale<skill>`, which the
  game doesn't apply to a script's damage (s202); whether a real VR bullet
  gets it is unknown (at Normal it is 1).
- **Thrown objects (HM-338):** the speed table is the zombie's. The small
  kinds differ (10 from about 550, not 0 or 5; no 500 at 1124 to 1138), a
  drum at 1006 to 1043 took 100 from a zombie and a soldier (the table's 500
  starts at 1100), and a light box under 5 does 5. The plain headcrab and
  the manhack were never struck, so their values are still open.
- **A client's grenade (HM-339):** nothing reaches the host's enemies now.
  The host's game can make the same blast itself (its own grenade, armed
  where the client's lies, though its fuse is the game's 6.9 s), or the
  addon can deal 75 (1 - d / 175) where nothing in the world is in the way
  (as it does for the host's grenades on other players). Whether a VR
  player's grenade does 125 (`sk_plr_dmg_fraggrenade`) is only for a
  headset.
- **Not measured here:** a hand throw's speed, and any real VR shot or
  grenade (the gate, with a headset).

### The side-by-side check (HM-336)

`hlamp-bot pair --world --hits --map a2_train_yard` (docs/systems/bots.md,
"`--hits`") builds HM-335's measure into a check: two of each kind held in
the yard strip, one taking the client's shot, drum and grenade through the
real request path, the other the host's own (a soldier's bullet for a
shot, the host's game's drum and armed grenade). Six quiet runs on
2026-12-15 while it was built; the last, on the final code:

| Kind | Pistol, head | Pistol, body | Drum at 620 | Drum at 1250 | Frag grenade |
| --- | --- | --- | --- | --- | --- |
| Zombie | 14.3 / 14 equal | 8 / 8 equal | 5 / 0 | 100 / 500 | 60 / 0 |
| Combine soldier | 12.2 / 8 | 8 / 8 equal | 100 / 0 | 100 / 500 | 62 / 0 |
| Headcrab | | 8 / 8 equal | 10 / 0 | 100 / 100 equal | 64 / 0 |
| Armored headcrab | | 0 / 8 | 5 / 0 | 100 / 100 equal | 65 / 0 |
| Poison headcrab | | 8 / 8 equal | 10 / 0 | 100 / 100 equal | 63 / 0 |
| Fast headcrab | | 8 / 8 equal | 10 / 0 | 500 / 100 | 65 / 0 |
| Manhack | | not measured / 8 | not measured / 0 | not measured / 500 | not measured |

Host / client, what each took in the host's game; "equal" where they are
the same (a shot within one bullet's rounding).

- **Shots match HM-335's table.** The zombie's head (the soldier's bullets
  read 12 and 13, 14.3 for the pistol) and every body shot are equal; the
  soldier's head is 4 short (10 and 11, 12.2 for the pistol, against the
  client's 8: RQ-33); the armored headcrab took no bullet in 31 s (a
  client's 8 hurts it). Head hits are rare (2 in 16 to 31 bullets), so
  a kind with a head is fired at for up to 60 s (run 2's 31 s gave the
  zombie none). In run 3 a soldier made to hate another soldier fired
  nothing in 61 s, so the check now also tells it where its target is
  (`UpdateEnemyMemory`, as the maps do).
- **Every client grenade takes nothing** (58 to 66 from the host's at 40
  units), as HM-335 found.
- **Drums vary from run to run.** The host's drum's speed where it struck
  (`hlamp_whitfly`) and the client's (its game's own note) are given with
  each line. Over runs 3 to 6, at 1250 a zombie took 500 from the host's
  drum twice (struck at 1179 and 1171) and 100 twice (1198, 1183), and the
  fast headcrab 500 at 853 once and 100 at 1097 another time; at 620 the
  small kinds took 5 or 10 from the host's drum (struck at 470 to 596)
  where the client's table gives 0 under 600, and the soldier took 100 in
  three of four runs (struck at 421 to 599) and 0 in the other. So the game's physics
  damage isn't a function of speed alone (where it strikes and how it
  turns count), and the client's speed table can't match it throw by
  throw; HM-338 has to choose what "the same" means for a throw. The
  client's own strike speeds were sometimes far above the throw (5301,
  5443 for a 1250 throw): its follower read a jump as speed.
- **A manhack can't be held** (s196): held by its place every tick, both
  twins were 630 to 780 from their grenades within seconds. Free (padded,
  not held), the host's twin flies off (900 away), so none of its host
  values are measured. HM-341 found a way ("Keeping a manhack in reach
  (HM-341)" below).
- **Ragdolls in the way.** When the host's game removes a twin, the
  client's game shows its death with a ragdoll (`hlamp_rag_<id>`), which
  stood in the next kind's way: shots met it and drums never reached the
  headcrabs. The check removes it, and any puppet left, in the client's
  game.

### Shots scaled per kind (HM-337)

HM-337 gave the soldier its own scales (`KINDS` `headScale`
`sk_combine_dmg_head`, `bodyScale` `sk_combine_dmg_chest`; the zombie
keeps `sk_zombie_dmg_head`, the rest `sk_npc_head` and `sk_npc_chest`).
`pair --world --hits` on 2026-12-15, shots only (drums and grenades are
HM-338's and HM-339's):

| Kind | Pistol, head | Pistol, body |
| --- | --- | --- |
| Zombie | 13.7 / 14 equal | 8 / 8 equal |
| Combine soldier | 12 / 12 equal (a second run, `--hits-only npc_combine_s`: in the first the reference soldier fired nothing in 61 s) | 8 / 8 equal |
| Headcrab | | 8 / 8 equal |
| Armored headcrab | | 0 / 8: open |
| Poison headcrab | | 8 / 8 equal |
| Fast headcrab | | 8 / 8 equal |
| Manhack | | not measured / 8: open |

Two stay open, with their reasons:
- **The armored headcrab's shell.** The game's bullets took nothing in
  30 s, but a script's damage goes through the shell from any side (s194)
  and which side is soft (the belly, HM-94) was never seen with a held
  facing, so the addon doesn't model it and a client's 8 still counts. It
  is for m5's VR checks.
- **The manhack** can't be held for the soldier's bullets (HM-341); in
  HM-335's table the game's bullets took 7, unscaled, as the client's 8.

### Thrown objects on every kind (HM-338)

The client's speed table was the zombie's alone (HM-56). HM-335 and
HM-336's runs showed the host's game takes other amounts from the other
kinds, and that the same throw doesn't always take the same: the game's
physics damage isn't a function of speed alone (where the drum meets the
enemy and how it turns count). So "the same as the host's" can't be one
amount per throw. HM-338 chose:

- **Per kind, what the host's game takes most often near a speed**
  (superseded by HM-372's measurements, "The check's drum kept off the
  floor (HM-372)" below; hlamp_npcs.lua's `DAMAGE`; speeds as the client's game measures them,
  which read lower than the host's for the same throw in a pair run):

  | Kind | Damage by speed |
  | --- | --- |
  | Zombie (and any kind not listed) | 5 from 450, 100 from 650, 500 from 1280 |
  | Combine soldier | 100 from 450, 500 from 1280 |
  | Headcrabs (all four) | 10 from 250, 100 from 650, never 500 |
  | Manhack | nothing (HM-344): the host's drum strikes one and takes nothing (HM-343). Before, the zombie's |

  Before, every kind took 5 from 600, 100 from 680 and 500 from 1100: a
  throw of 1250 took 500 from a zombie or soldier where the host's game
  mostly takes 100, and a slow drum nothing from a headcrab where the
  host's game takes 10.
- **Light objects:** under 5 a prop hurts at most 5 (a cardboard box of
  4.1 took 5 at 906 and 1139), and under 2 nothing (a paint can of 1.4).
  Before, anything under 5 hurt nobody. Not measured in a pair run.
- **A jump isn't flight.** A frame whose speed is more than 1.5 times the
  one before plus 300 is a jump of place: the speed before it is kept and
  nothing is struck that frame (HM-336's runs read 4924 to 5443 for a
  throw of 1250). `pair --hits` likewise drops a host's drum read faster
  than 1.5 times its throw (14843 and 61064 for 1250, each taking 500).
- **The check:** the host's drum strikes its twin three times at each
  speed, and the client's drum is the same when it takes one of those
  amounts (docs/systems/bots.md, "`--hits`").

`pair --world --hits` on 2026-12-15 (run 1 all kinds, before the headcrabs'
10 started at 250; run 2 the four headcrabs; run 3 the armored and fast
ones again). Host's three strikes / client:

| Kind | Drum at 620 | Drum at 1250 |
| --- | --- | --- |
| Zombie | 5, 100, 10 / 5 equal | 100, 100, 100 / 100 equal |
| Combine soldier | 10, 100, 10 / 100 equal | 100, 100, 100 / 100 equal |
| Headcrab | run 1: 5, 10, 10 / 10; run 2: 10, 10, 100 / 10, equal | run 1: 100, 100, 500 / 100; run 2: 100 x3 / 100, equal |
| Armored headcrab | run 1: client struck at 343, 0 (differ, before the change to 250); run 2: the host's drum passed it 3 times; run 3: 10, 10, 20 / 10 equal | equal in all three |
| Poison headcrab | run 1: client at 397, 0 (differ, before 250); run 2: 5, 10, 5 / 10 equal | run 1: the client's drum never struck; run 2: 100, 500, 100 / 100 equal |
| Fast headcrab | run 1: 0, 10, 5 / 10 equal; run 2: 5, 100, 100 / 10 differ; run 3: 5, 10, 10 / 10 equal | run 1: 500, 500, 10 / 100 (the 500s were jumps, now dropped); run 2 and 3 equal |
| Manhack | not measured (HM-341) | not measured |

The fast headcrab's run 2 at 620 is the variance this can't remove: its
earlier strikes near that speed took 10 nine times in eleven. In run 1 the
poison headcrab's host twin once took 1500 and once 3000 and 800 from
drums struck at 532 and 669, unexplained. `pair --world --thrown` passed
three of four runs; in the other a slow throw struck at 573 asked 5 and the
host's zombie lost 10 from one request (HM-342).

### A client's grenade (HM-339)

Before, a client's grenade went off in its own game only and took nothing
from the host's enemies (HM-335, HM-336). Now its blast is the host's (P-1:
the host decides): the grenade goes off in its thrower's game as the game
makes it there, that game asks the host for its blast at that place
(`WBLAST`, `Action::Blast`), and the host's game sets off its own frag
grenade there at once (docs/systems/shared-world.md). A grenade taken from
the backpack exists only in its thrower's game, so the request carries the
place rather than an id (a shared grenade's id comes along when there is
one). How the host makes the blast, from quiet probes on `a2_train_yard`
(padded targets held still, `hle_standin`, `hle_sinpath`):

- **An `env_explosion` with damage** (`iMagnitude 75`, `iRadiusOverride
  175`) took 60 from a zombie 40 away (s203), as HM-336's host grenade, and
  61 from headcrabs 40 away from any height of its origin (s204: -13, -5
  and +3; it moves its own origin). But it missed targets a grenade
  reaches: a headcrab at 1840,300 took nothing from two blasts (s204,
  s205), and at the two `pair --hits` twin spots (1900 and 2500, where the
  twins stand sunk in a sleeper: the floor reads -1.5 and -2.9 there,
  -11 to -13 beside them) blasts from some sides took nothing while a
  script-armed grenade from the same place took 63 and 58 (s206). In the
  first `pair --hits` run with it, the client's headcrab twin took nothing.
- **`ArmGrenade` takes the fuse as its value** (s207): `ArmGrenade 0.5`
  went off 0.5 s later (60 from a zombie 40 away); `ArmGrenade 0` is the
  game's own 6.9 s. `Break` and 100 blast damage did nothing; 100 bullet
  damage set it off about 3 s later (52). So the host's game makes the
  blast with its own `item_hlvr_grenade_frag`, armed with a 0.1 s fuse:
  the same blast as the host's own grenade, by construction.
- **The players.** The host's no-VR player took nothing from an
  `env_explosion` 100 away, with or without `ignoredClass 1` or
  `ignoredEntity !player` (s203), so what any blast does to a VR host can't
  be seen here. The host's grenade for a client's blast would hurt the
  host's player and the stand-ins as the host's own does, where before a
  client's grenade hurt only its thrower (question 42 is m4's), so the
  stand-ins drop its hits (by its name, `hlamp_cnade_<n>`) and the host's
  player, within its reach, is put back to the health it had for 1.6 s
  after. Unseen without a headset.
- **The check's grenades.** In the first `pair --hits` runs with the
  host's grenade, the client's headcrab twin sometimes took nothing. Its
  grenade, armed at once on the game's 6.9 s fuse, was rolled by its
  flying handle to 2460,288 every time, and from there the host's own
  grenade reached a headcrab held at 2500,300 once in eight (s208), where
  from 1860,288 it reached the host's twin spot eight times in eight.
  Settled for 2 s first and gone off 0.1 s after the pin, a grenade 40 off
  on any side reached both twin spots (s209: 16 in 16). So `pair --hits`
  now lays each grenade, pulls its pin 2 s later and gives it a 0.5 s fuse
  (`hlamp_whitnade x y z 2 0.5`); the client's then went off at 2459,296
  each time. The two grenades still go off a few units apart, so the
  host's amount is moved to the client's distance (75 over 175 units)
  before they are compared, within 3.

`pair --world --hits` on 2026-12-15 with all of this (frag grenades;
host's raw amount, moved to the client's distance / client's, each
grenade having gone off 40 and 41 units from its twin; the client's
exploded once in its game and the host's game made its blast once, every
kind):

| Kind | Frag grenade |
| --- | --- |
| Zombie | 59, 58.6 / 58 equal |
| Combine soldier | 61, 60.6 / 58 equal |
| Headcrab | 61, 60.6 / 60 equal |
| Armored headcrab | 61, 60.6 / 60 equal |
| Poison headcrab | 58, 57.6 / 57 equal |
| Fast headcrab | 61, 60.6 / 60 equal |
| Manhack | not measured: the host's free twin flew 900 off (HM-341); the client's took 52 in an earlier run |

The other lines of that run (drums at 620 on the small kinds, the armored
headcrab's shell, the manhack) are HM-338's, HM-337's and HM-341's, as
before.

### Keeping a manhack in reach (HM-341)

`pair --hits` couldn't give a host value for the manhack: held, both
twins went 630 to 780 units from their grenades (HM-336), and free, the
host's twin flew 900 off. HM-341 found why and measures it where it is.

- **A held place is a show** (s210 to s212, `hle_keep` in the research
  probe). `SetAbsOrigin` every tick seemed to hold a manhack still (s210,
  s211: 0 units off), but those runs read its place right after setting
  it. Let go after 15 s held, it was 830 units above its place (s212): its
  body had flown while its origin was set back each tick. In a pair run,
  read before it was set back, a held twin was 850 to 1430 units east and
  220 above the floor within 1.5 s, and stayed there. Clearing its
  velocity every tick too didn't keep it, and flung the check's drums
  (they flew off the map); parented to an `info_target` it stayed exactly,
  but then the drums passed through it and neither the grenades nor the
  soldier's bullets took anything (a parented manhack has no body to
  meet). `IgnoreDangerSounds` and its neutrality applied again every
  second changed nothing.
- **Free, it hovers.** Not held (padded and neutral only), one hovers
  within about 50 units of where it was made (s210), and two at once the
  same (s212). In the pair run the twins still drift a few hundred units
  east first (to 2600 to 2950), then hover there.
- **No scripted chase meanwhile.** The addon's chase flew a manhack twin
  once to the client's stand-in (HM-323's one flight), which gave its own
  AI an enemy. `pair --hits` turns the chase off for its step
  (`hlamp_sinchase 0`), and the chase never sends or wakes an enemy
  `hlamp_whold` has (`S.hitsHeld`).
- **Measured where it is.** Each grenade is laid 40 units from where its
  twin is when it is made (it was laid from the twin's spot), and for a
  free twin the reference soldier is made 400 units short of where it
  hovers then (at 1500,300 it had fired 30 s at one 1300 away and nothing
  came). `hlamp_wholdinfo` says where the twin is and how far it has gone
  (`at=`, `far=`).

`pair --world --hits-only npc_manhack` on 2026-12-15 with this, and a
second run with the fast headcrab (`--hits-only
npc_headcrab_fast,npc_manhack`):

| Attack | Host / client |
| --- | --- |
| Pistol | 8 / 8 equal both runs (the soldier's bullets took 7, 7, 7 in 6 and 8 s; the host's twin hovered at 2813,272,66 and 2887,281,51, 944 and 1200 from where it was made) |
| Frag grenade | 16.1 / 15 equal (the host's 43 at 82 units, moved to the client's 144); then 55 / 46, differ (the host's 54 at 78, the client's twin 76 off) |
| Drum at 620 and 1250 | not measured on the host's side: its drum passed the hovering twin, fell short of it or jumped in every throw; the client's took 5 and 100 |

Both are measured now. Two stay open, for a ticket of their own: the
host's drum on a manhack (a small target that bobs 20 units up and down;
HM-335's s198 and s201 missed it five times too), and the grenade, where
a free twin moves between the moment its distance is read and the blast,
so the host's amount moved to the client's distance isn't reliable (the
client's 45 and 46 at about 77 fit HM-335's 43 at 78; the host's 54 at 78
doesn't). The full `--hits` run that day gave the zombie to the poison
headcrab as before (every grenade and pistol line equal but the armored
headcrab's shell), then stopped: the fast headcrab the host's game made
never got an id. The second run measured the fast headcrab equal on its
grenade, pistol and both drums.

### The host's drum and grenade on a hovering manhack (HM-343)

HM-341 left two manhack lines open: the host's drum never struck its
hovering twin, and the grenade was compared from where each twin was when
its grenade was laid, 2.5 s before the blast. `pair --world --hits-only
npc_manhack --map a2_train_yard`, ten quiet runs on 2026-12-16:

- **The drum strikes it, and it takes nothing.** Each throw is now set
  again from where its target is when it is let go, and the host's game
  says how near the drum's middle came to the twin's in flight
  (`hlamp_whitfly <drum> <twin>`, `near`). A met drum's middle came 1 to 30
  from the manhack's and its flight turned (a 1250 throw read 821 to 1203
  where it struck); a miss stayed 35 to 70 off. In runs 5 to 10 the host's
  drum met its twin about thirty times at both speeds, and the twin took
  nothing every time: not with `physdamagescale` 1 (the maps' manhacks
  have it), and not with the drum owned by the host's player (`SetOwner`,
  run 4). A drum that met it was often thrown off it at 2000 to 12000
  units a second (its middle 12 from the manhack, then 120 units in one
  frame), so for a free twin that still counts as a strike. So the host's
  game takes no health from a manhack for a thrown drum, where the
  client's table (the zombie's) takes 5 at 620 and 100 at 1250: the two
  drum lines are measured now, and differ. Whether a VR player's throw
  (gloves, the player as the attacker) hurts one isn't seen without a
  headset; HM-344 decides the client's manhack drum (below).
- **A grenade, read where the twin was when it went.** Each hit's grenade
  is told apart in the host's game (the hit's `OnDamaged` activator against
  this game's check grenade or the blast it made for the client's), and
  the twin's place is kept from the tick before that grenade's first hit
  (`hlamp_wholdinfo` `atnade`, `atmade`, `dmgnade`, `dmgmade`). The free
  twins drift together toward the client's player (2687 and 2728 in run 8,
  their grenades 13 apart): the client's twin was knocked 141 up by the
  host's blast before its own came and took 18 at 159, far over the
  blast's fall. So their grenades now go one after the other, the client's
  laid once the host's has gone.

Runs 9 and 10, on the final code (host / client, the host's amount moved
to the client's distance for the grenade):

| Attack | Run 9 | Run 10 |
| --- | --- | --- |
| Drum at 620 | 0, 0, 0 / 5, differ | 0, 0, 0 / 5, differ |
| Drum at 1250 | 0, 0, 0 / 100, differ | 0, 0, 0 / 100, differ |
| Frag grenade | 44.6 / 44 equal (51 at 61; 44 at 76) | 31.7 / 31 equal (34 at 102; 31 at 108) |
| Pistol | 8 / 8 equal | 8 / 8 equal |

In run 6, before the grenades went one after the other, the host's twin
read 1330 from its grenade's place and wasn't measured; runs 5 and 7 gave
19.8 / 20 and 19.7 / 19, both equal. Both games closed normally in every
run.

### A client's thrown object on a manhack takes nothing (HM-344)

HM-343 measured the host's drum on a hovering manhack at 0 every time,
while a client's drum took the zombie's 5 and 100 (kinds `DAMAGE` didn't
list). HM-344 chose to follow the host's game: hlamp_npcs.lua's `DAMAGE`
now has a manhack row that takes nothing, so a client's thrown object that
strikes a manhack's puppet asks the host for no damage.

- **Whether anything thrown hurts one.** One more quiet run of `pair
  --world --hits-only npc_manhack --map a2_train_yard` threw the drums at
  2500 too (a throw added for that run only): the host's drum met its twin
  at 3811 and 2337 (its middle 24 and 17 from the manhack's) and took
  nothing, as at 620 (three strikes) and 1250 (three). With HM-343's
  `physdamagescale` 1 and the drum owned by the host's player, about forty
  strikes in all took no health. A heavier prop than the drum (mass 25)
  wasn't tried.
- **Why follow it.** The host's game is the reference (P-1: the host
  decides); a client that hurt a manhack the host's own throw can't would
  make the two games differ, and the host's player couldn't do the same.
- **For m5 (a VR player only):** whether a VR player's own throw (with the
  gloves, or the gravity gloves' pull let go into one, the player as the
  attacker) hurts a manhack in the host's game; if it does, the client's
  should too. Also a manhack struck by a heavy prop (a barrel, a crate).

Three quiet runs on 2026-12-16 (host's strikes / client):

| Attack | Run A (with 2500) | Run 1 | Run 2 |
| --- | --- | --- | --- |
| Drum at 620 | 0, 0, 0 / 0 equal | 0, 0, 0 / 0 equal | 0, 0, 0 / 0 equal |
| Drum at 1250 | 0, 0, 0 / 0 equal | 0, 0, 0 / 0 equal | 0, 0, 0 / 0 equal |
| Drum at 2500 | 0, 0 / 0 equal | - | - |
| Frag grenade | not measured (the host's grenade read at z -1183, 1262 from its twin) | 40.8 / 40 equal | 24.9 / 33 differ (the host's 38 at 73, the client's 33 at 104) |
| Pistol | not measured (the soldier's bullets took nothing in 30 s) | 8 / 8 equal | not measured (the same) |

The drum lines were equal in every run, and the client's puppet noticed
each strike (`speed:0`). The grenade and pistol lines on a hovering
manhack weren't steady yet: HM-345 (below). Both games closed normally in every
run.

### Steady grenade and pistol lines on a hovering manhack (HM-345)

HM-344's three runs gave the manhack's grenade and pistol lines measured
and equal only once. What went wrong, from those runs' lines:

- **A grenade under the floor.** Each grenade was laid at the yard's
  height (z -6) where the manhack had drifted; in run A the host's, at
  2493,168, went off at z -1183, 1262 from its twin.
- **Distances from a body that moved.** Both grenades were laid, and the
  host's twin was knocked about by both blasts; the bases read
  (`taken + 75 d / 175`, what the blast's fall says it had at its middle)
  were 69 to 78 across the runs, so one pair could differ by 8.
- **A soldier that saw nothing.** The soldier was made 400 short of the
  manhack on the -x side, at the yard's height, once; in runs A and 2 none
  of its bullets took health in 30 s.

What `pair --hits` does now for a free twin (docs/systems/bots.md):
each grenade is laid on the floor a trace finds beside the manhack
(`hlamp_wfloor`), one at a time, its first hit forgotten before the next
(`hlamp_whold <id> reblast`): the host's until three reached its twin,
the client's until one did, at most five a side, one that went off past
the reach or took nothing dropped and laid again. The client's is equal
when it is within 3 of any of the host's three, each moved to the
client's distance. The soldier is made 300 from the manhack on the floor
there, facing it, and made again on its next side every 10 s while none
of its bullets took health.

One grenade at a time, the host's own three fit the blast's fall almost
exactly (bases 77.6 to 77.7 in run 1, 77.6 to 78.4 in run 2, 77 to 78.3
in run 3), and the client's sat on them (76.7, 77.6, 77). The soldier hit within 4 s from
its first place every time, so neither a dropped grenade nor a soldier
made again was needed in these runs.

Three quiet runs of `pair --world --hits-only npc_manhack --map
a2_train_yard` on 2026-12-16 (host / client):

| Attack | Run 1 | Run 2 | Run 3 |
| --- | --- | --- | --- |
| Drum at 620 | 0, 0, 0 / 0 equal | 0, 0, 0 / 0 equal | 0, 0, 0 / 0 equal |
| Drum at 1250 | 0, 0, 0 / 0 equal | 0, 0, 0 / 0 equal | 0, 0, 0 / 0 equal |
| Frag grenade | 42.7, 42.8, 42.6 / 42 equal (host 34 at 102, 18 at 139, 45 at 76; client 42 at 81) | 29.9, 30.5, 29.8 / 30 equal (host 48 at 69, 24 at 127, 46 at 74; client 30 at 111) | 19.9, 21.2, 20 / 20 equal (host 47 at 70, 29 at 115, 39 at 89; client 20 at 133) |
| Pistol | 8 / 8 equal (3 hits in 4 s) | 8 / 8 equal (5 hits in 3 s) | 8 / 8 equal (3 hits in 3 s) |

All four lines were equal in every run, and both games closed normally
each time (130 to 151 s a run).

### The m3 gate's run (HM-340)

The m3 gate ran every attack on every kind on 57edba2, quiet, on
2026-12-16: `pair --world --hits --map a2_train_yard` (all kinds, 492 s),
then `--hits-only npc_combine_s,npc_headcrab,npc_headcrab_armored,npc_headcrab_fast`
again for the kinds whose drums differed. Host / client, what each took
in the host's game:

| Kind | Pistol, head | Pistol, body | Drum at 620 | Drum at 1250 | Frag grenade |
| --- | --- | --- | --- | --- | --- |
| Zombie | 14.3 / 14 equal | 8 / 8 equal | 5, 100, 10 / 5 equal | 100, 500, 100 / 100 equal | 58.6 / 58 equal |
| Combine soldier | 11.8 / 12 equal | 8 / 8 equal | run 1: 5, 0, 10 / 100 differ; run 2: 100, 100, 10 / 100 equal | 5, 100, 110 / 100 equal; run 2 equal | 53.9 / 52 equal |
| Headcrab | | 8 / 8 equal | 10, 0, 0 / 10 equal; run 2 equal | run 1: 500, 500, 500 / 100 differ; run 2: 100, 100, 10 / 100 equal | 61.1 / 60 equal |
| Armored headcrab | | 0 / 8 (the shell, below) | run 1: 0, 5, 5 / 10; run 2: 0, 100, 100 / 10, differ | 100 x3 / 100 equal; run 2 equal | 60.6 / 60 equal |
| Poison headcrab | | 8 / 8 equal | 0, 10, 10 / 10 equal | 10, 10, 100 / 100 equal | 60.6 / 60 equal |
| Fast headcrab | | 8 / 8 equal | run 1: 0, 5, 100 / 10; run 2: 5, 100, 100 / 10, differ | run 1: 500 x3 / 100 differ; run 2: 500, 500, 100 / 100 equal | 60.6 / 60 equal |
| Manhack | | 8 / 8 equal | 0 x3 / 0 equal | 0 x3 / 0 equal | 18.7 / 18 equal |

- **Shots and grenades are equal on every kind**, the manhack included,
  except the armored headcrab's shell: the soldier's bullets took nothing
  in 30 s and the client's 8 counts. That stays open for m5's VR checks
  ("Shots scaled per kind (HM-337)").
- **Drums are the host's game's own spread** (HM-372 found most of this
  spread was the check's own: its drum often met the floor first; see
  below). The host's own drum, thrown
  alike three times, took from one kind anything from 0 to 500 (the
  headcrab at 1250: 500 three times in run 1, 100, 100 and 10 in run 2).
  The client's amount is the one the host's game takes most often near
  that speed (HM-338), so a line differs when the host's three strikes
  happen to miss it. Every drum line that differed in one run was equal in
  the other, except the armored and fast headcrabs at 620, whose host
  strikes took 0, 5 or 100 in these runs where HM-338's runs took 10 most
  often. `--hits` fails while any drum line differs, so it rarely passes
  whole.
- The m2 checks ran again on the same code, each passing: `--enemies` and
  `--thrown` (a2_pistol), `--grunts` (a2_train_yard), `--manhacks`
  (a2_drainage) and `--crabs` (a2_headcrabs_tunnel) three in a row. No
  game crashed and no addon error was printed.

### The check's drum kept off the floor (HM-372)

The tester, watching HM-340's runs, saw the drum often hit the ground
before it reached the enemy, most of all the small headcrabs. It did:
it was let go 16 above the twin's middle, which on a headcrab put its
bottom just over the floor, and the throw falls a few units on the way.
The strike's speed was read where the drum's velocity changed most, so a
floor bounce could be taken as the strike, and the drum arrived bounced
and tumbling. HM-372 changed the check (docs/systems/bots.md, "`--hits`"):

- **Kept off the floor.** Each drum is stood upright and aimed no lower
  than where its lowest point clears the floor under the twin by 3 (14 to
  22 units higher for the headcrabs, unchanged for the zombie, soldier and
  manhack). Its way only falls, so it can't meet the floor before the
  twin.
- **What it met first.** Each game follows its own drum
  (`hlamp_whitfly`, on the client too): its speed is read just before its
  first sudden change (150 a second, as a client's game reads its own
  strike), and what it met then is the twin's box, the floor, both, or
  something else on its way. Only a throw that met the twin first counts;
  in the runs below about one throw in fifteen didn't (met the floor, the
  floor and the twin in one frame, or something else), besides the jumps
  HM-338 already dropped. Each side has five tries, not three.

Quiet runs of `pair --world --hits --map a2_train_yard`, 2026-12-17: runs
1 to 4 with three tries a side (run 2 the four headcrabs only), runs 5 and
6 with five; runs 1 and 2 with the old client amounts, runs 3 to 6 with
the new ones. The host's three strikes, all drums meeting their twin
first (`-`: none counted in three tries; the kind wasn't reached when the
run stopped before it):

| Kind | Drum at 620 (host struck at about 593) | Drum at 1250 (about 1190) |
| --- | --- | --- |
| Zombie | 5 5 5; 5 5 100; 5 5 5; 10 5 5; 10 5 5 | 500 x3 in all five |
| Combine soldier | 100 x3; 100 x3; 0 10 10; 100 x3; 0 100 100 | 100 500 500; 500 x3; 100 100 5; 0 100 5; 500 x3 |
| Headcrab | 5 5 100; then 5 x3 in five runs | 200 100 100; 100 x3; 100 x3; -; 100 x3; 100 x3 |
| Armored headcrab | 5 x3 in six runs | 100 x3; -; then 100 x3 in four runs |
| Poison headcrab | 5 5 0; 5 5 2000; 5 x3; 5 x3; 0 5 0; 5 5 0 | 100 500 100; 100 x3; 100 x3; -; 100 x3; 100 x3 |
| Fast headcrab | 5 x3 in five runs | 100 x3 in five runs |
| Manhack | 0 x3 in three runs | 0 x3 in three runs |

With the new amounts and five tries, runs 5 and 6 (one after the other)
had every drum line equal, all 14; run 4 (three tries) had the soldier
at 1250 differ (100, 100, 5 against the client's 500) and the headcrab
and poison headcrab at 1250 not measured. In runs 1 and 2, on the old
amounts, the headcrabs at 620 differed (host 5, client 10) and in run 1
the zombie at 1250 (host 500, client 100).

- **What changed.** With clean strikes the headcrabs take 5 at about 600
  (before: 10 from 250, which came from drums read after a bounce, slower
  than their throw) and a zombie or soldier 500 at about 1190 (before:
  500 only from 1280, so a client's 1250 took 100). hlamp_npcs.lua's
  `DAMAGE` now has the zombie 5 from 450, 100 from 650 and 500 from 1050;
  the soldier 100 from 450 and 500 from 1050; the headcrabs 5 from 450,
  100 from 650, never 500. A client's game read its drums at 1075 to 1198
  for the throw of 1250, so 500 starts at 1050. Only the two check speeds
  were measured clean: the 100 from 650 rows and the 450 starts are
  HM-338's.
- **Still a spread: the soldier.** Its drums met it first at the same
  speed and still took 0, 10 or 100 at 620 and 0, 5, 100 or 500 at 1250,
  run to run; the zombie and headcrabs took one amount nearly every time
  (a stray 100, 200, 500 or 2000 once in a few runs, as HM-338 saw). The
  soldier is held at its place every tick in its own pose, so where its
  body and gun meet the drum changes; this wasn't pinned down further.
  A client's drum on the soldier's puppet also met it at 162 or 329 once
  each (its puppet slowed the drum before the sudden change), taking 0.
  So `--hits` keeps HM-338's rule: the client's drum is equal when it
  takes one of the host's three amounts.
- Shots and grenades don't use the drum and were unchanged; the runs'
  other failures were the soldier's bullets missing a head in 60 s, the
  armored headcrab's shell (open since HM-340), and once each a twin that
  never got an id or a manhack the host's game couldn't hold (setup, not
  the drums).

### Walking through a stand-in (HM-349)

In the 2026-12-16 VR test the host's player couldn't walk past the other
player. Measured on 2026-12-16 with two desktop games on one PC
(`a2_quarantine_entrance`, both launches with `--command-port`, the host's
player walked 1.6 s with `+forward` from the same place and angle, a target
120 units ahead; `.board/tmp/blocktest.sh`, not kept):

| What stood 120 units ahead | Where the host's player went |
| --- | --- |
| an `info_target` (control); the client's stand-in moved 300 to the side | straight on, 181.5 along, 0.0 to the side |
| the client's real stand-in, or `npc_vr_citizen_male` made as the stand-in is (`rendermode 10`), with or without `DisableCollision` | slid round it: 25.9 to the side (the player's half width 16 plus the citizen's 11) |
| the same with `SetSize` to 0 (bounds read back 0,0,0), `SetModelScale 0.05`, keyvalues `solid 0`, `CollisionGroupOverride 1`, `collisiongroup 2` or `CollisionGroup debris`, `AddOutput "CollisionGroup 2"`, `"collisiongroup 2"` or `"solid 0"`, spawn flag 4096, parented to an `info_target` (`SetParent`), or `SetTeam` to the player's (both 0) | the same, 25.9 to the side |
| `npc_bullseye` (with or without spawn flag 65536), or a `prop_dynamic` citizen with `solid 0` | straight on (but zombies and soldiers ignore a bullseye, s3 to s5) |
| the stand-in made as above, then `SetOwner` the host's player | **straight on, 0.0 to the side**, three times, and through the real stand-in with the change in the addon, twice |

The citizen's bounds are -11,-11,0 to 11,11,72. The game leaves out of a
player's movement whatever that player owns, so the stand-in is now made
owned by the host's player (`hlamp_standins.lua`, `made`; `STANDINFO`
says `owned=1`). It keeps everything it is for: `pair --world --enemies
--map a2_pistol` passed with the zombie's own AI swiping the client's
stand-in (the client's player 100 -> 80), and `pair --world --grunts --map
a2_train_yard` passed with a soldier's own AI shooting it (5 hits) and
throwing a grenade at it (`.board/tmp/HM-349-enemies.out`,
`HM-349-grunts.out`). Not measured: a VR player's hands against a stand-in,
and the VR teleport onto one; both are for the tester.

In VR the owner rule is not enough: the tester's body and hands still met
the stand-in as a solid box (a VR session, the host in VR, a desktop client
standing still). Nothing found makes a live NPC pass-through for a VR body,
so the stand-in now steps aside instead: while the host's eyes or either VR
hand (`GetHMDAvatar():GetVRHand(i)`) come within 40 units of it along the
floor, it is set 1000 units below the player's feet, and it comes back once
all are beyond 56 (`SIN.DODGE`, `DODGE_BACK`, `DODGE_DOWN`; a `STANDIN
what=dodge|back` line each time). The tester then walked and reached
through the client freely. The trade: while the host stands that close, an
enemy can't target the stand-in, so the client's player is safe from
enemies only at arm's length from the host; the tester accepted that.
