# addon/: the in-game half of HLA-MP (Lua, VScript)

`addon/hlamp/` is a Half-Life: Alyx addon. It runs inside the game as VScript
(Lua), reports to the desktop app with tagged console lines and takes orders
through console commands. The desktop app (`hlamp/`, Rust) talks to it over
VConsole. See `docs/projects/P-1.md` for the plan.

```
addon/hlamp/addoninfo.txt                     name and version
addon/hlamp/scripts/vscripts/hlamp_main.lua   the script
addon/hlamp/scripts/vscripts/hlamp_bench.lua  a measuring script, only for hlamp-bench
addon/hlamp/scripts/vscripts/hlamp_enemies.lua  an enemy research probe (HM-27), only for research runs
addon/hlamp/scripts/vscripts/hlamp_puzzles.lua  a puzzle and physics research probe (HM-28), only for research runs
```

## Loading it

No Workshop Tools are needed for a script-only addon
(`docs/research/testing-without-vr.md`, section 4):

1. Copy `addon/hlamp` to `<game folder>\game\hlvr_addons\hlamp`
   (`hlamp-check` does this for you, and removes it afterwards).
2. With the game at the main menu, over VConsole:
   ```
   addon_enable hlamp
   addon_play a1_intro_world
   ```
   and wait for `Player ... has joined the game`.
3. Start the script:
   ```
   ent_create logic_script {targetname hlamp_main vscripts hlamp_main}
   ```

Running step 3 again is harmless: the game prints
`RegisterCommand replacing command already registered: hlamp_ping` and the
new copy answers.

Once started it prints a `POSE` line 30 times a second (the player's head and
hands) and waits for commands to draw other players.

## Tagged lines (protocol 3)

Every line meant for the desktop app looks like

```
HLAMP <protocol> <TAG> key=value key=value ...
```

- `<protocol>` is `HLAMP_PROTOCOL` in `hlamp_main.lua`, now `3` (1 had only
  HELLO and PONG; 2 added poses and avatars, HM-15; 3 the shared world,
  HM-29: the `W...` lines and commands below). The Rust side
  (`hlamp/check/src/protocol.rs`, `PROTOCOL`) must match; a `cargo test`
  checks that they do. Change both together when the format changes.
- `<TAG>` is upper case.
- Values never contain spaces or `=` (the addon turns them into `_`), are at
  most 64 characters, and an empty value is printed as `_`.
- A **transform** `<t>` is a position and angles written as six numbers with
  two decimals, joined with commas: `x,y,z,pitch,yaw,roll` (game units and
  degrees, angles in (-180, 180]). `none` means there is none.

| Line | When |
| --- | --- |
| `HLAMP 3 HELLO version=<addon version> map=<map>` | The script has started. `version` is `HLAMP_VERSION`, which matches `addonversion` in `addoninfo.txt` (a test checks this too). |
| `HLAMP 3 PONG id=<id> map=<map>` | Answer to `hlamp_ping <id>`. |
| `HLAMP 3 TIME t=<game time> thinks=<n> npc=<x,y,z\|none>` | Answer to `hlamp_time`. For checks (HM-46): the game time, how many times the script's think has run, and where the test enemy made by `hlamp_testnpc` is. |
| `HLAMP 3 TESTNPC ok=<0\|1>` | Answer to `hlamp_testnpc`. |
| `HLAMP 3 POSE seq=<n> vr=<0\|1> head=<t> left=<t> right=<t>` | The local player's head and hands, 30 times a second (see `hlamp_rate`). `seq` counts up from 1. In VR: the headset (`GetHMDAvatar`) and each hand's glove (`GetVRHand(0)` left, `GetVRHand(1)` right). Without VR: `vr=0`, the head is the eyes (`EyePosition`, `EyeAngles`) and both hands are `none`. A VR part that is missing is `none`; the script never stops on one. |
| `HLAMP 3 RATE rate=<n>` | Answer to `hlamp_rate`. |
| `HLAMP 3 SLOT slot=<n> state=added name=<name>` | Answer to `hlamp_add`. `state=broken` if a prop could not be made. |
| `HLAMP 3 SLOT slot=<n> state=removed\|missing` | Answer to `hlamp_remove` (`missing`: that slot had no avatar). |
| `HLAMP 3 SLOT slot=<text> state=bad` | A slot that isn't a whole number from 0 to 15. |
| `HLAMP 3 AVATAR slot=<n> name=<name> ok=<0\|1> head=<t> left=<t> right=<t>` | One per avatar from `hlamp_dump`, in slot order: where its props are drawn now (`none` before its first pose, and for a hand it has no pose for). `ok=0` if a prop is gone. |
| `HLAMP 3 DUMP count=<n>` | Ends `hlamp_dump`'s answer. |
| `HLAMP 3 ENT i=<index> n=<walk> class=<class> name=<name> model=<model> origin=<x,y,z> angles=<p,y,r> parent=<index> sg=<spawn group>` | One per entity from `hlamp_entdump`, in entity index order. `n` is the entity's place in the game's own walk (`Entities:First`/`Next`, the order entities were made), `-` stands for no name, model or parent. Names are cut at 128 characters, models at 160. |
| `HLAMP 3 ENTDONE count=<n> map=<map> time=<game time>` | Ends `hlamp_entdump`'s answer. |
| `HLAMP 3 POSE_BAD at=<i> args=<n>` | A `hlamp_pose` command didn't parse; the rest of it was skipped. |
| `HLAMP 3 ERROR where=<smooth\|pose\|world\|wset\|wdo\|whook> what=<message>` | A Lua error inside the think or a world command, caught so the script keeps running. |
| `HLAMP 3 WENT n=<walk> id=<id\|-> i=<index> class=<class> name=<name\|-> pos=<x,y,z> [at=<x,y,z,pitch,yaw,roll>]` | One per shared entity from `hlamp_wlist`, in the game's walk order (`n` is the place in it). On the host `id` is the entity's id (its `n`); on a client `-` until the app gives the host's ids. On the host a `prop_physics` also carries `at`, its exact place and angles: the app makes that its first rest (HM-73). |
| `HLAMP 3 WLIST count=<n> map=<map> role=<host\|client> time=<seconds>` | Ends `hlamp_wlist`'s answer; `time` is the game time it was made. |
| `HLAMP 3 WSTRIP count=<n> slept=<n> random=<n> guarded=<n>` | A client's game took away the authority of this many shared logic entities (see "The shared world"); `random` of them are random pickers it removed (HM-63); `guarded` props and breakables take damage only from its own player (HM-48, HM-72). |
| `HLAMP 3 WTIES held=<n> missing=<n>` | HM-72, client: this many constraints whose break runs map logic (`MAP_KEYS.ties`) are held by unbreakable stand-ins, the map's own turned off; `missing` listed ones weren't found. |
| `HLAMP 3 WUNTIE id=<id> ties=<n>` | HM-63, HM-72, client: the host's prop came loose, so its constraints here (stand-ins and the map's own) were broken too, running their wiring. |
| `HLAMP 3 WREADY ids=<n> role=<role>` | The addon has its ids and reports from now on (at once on the host; after `hlamp_wready` on a client). |
| `HLAMP 3 WGONE id=<id> by=<player\|world>` | A shared entity is gone from this game (killed, broken apart, picked up for good), and the host never said so. `by` says who caused it (see "Who caused it" below). |
| `HLAMP 3 WHP id=<id> hp=<n> by=<player\|world>` | A shared entity's health changed to something the host never said. |
| `HLAMP 3 WEVENT id=<id> out=<output> by=<player\|world>` | A hooked output fired (`hlamp_whook`), not during a replay. `by=player` when its activator is the local player or one of its things. |
| `HLAMP 3 WCAUSE hooked=<n> events=<n>` | A client's addon is ready to tell its player's doings from the rest: `n` entities with health have their damage outputs hooked, and the pickup, release and break events are listened to. |
| `HLAMP 3 WMOVE list=<id>:<t>,<vx>,<vy>,<vz>,<fast>\|...` | The props this game simulates (`prop_physics`, `func_physbox`, `item_`; HM-31) that moved more than 0.5 units or 1 degree since last sent (HM-76: or, still moving, weren't sent for 0.5 s: a prop afloat or rocking in place), up to 8 a line: where each is, its velocity (units a second, from this look and the one before) and `fast` 1 when our player holds it or took it and it hasn't rested since (sent each look, 30 a second) or 0 (10 a second). |
| `HLAMP 3 WCLAIM id=<id>` | Our player took a prop (picked it up, pulled or caught it with the gloves, or pushed it by hand or body): this game simulates it from now on, and the app asks the host (HM-31). |
| `HLAMP 3 WREST id=<id> at=<t> [tied=1]` | A prop this game simulates has settled (still for 0.5 s, or 5 s after our player let go of it): where it rests (HM-31). HM-74: `tied=1` (host) for a prop still held by its constraints that swung and settled more than 4 units or 10 degrees from its last rest (a lid opened). |
| `HLAMP 3 WSWING id=<id> at=<t>` | HM-74 (client): our player swung a prop still held by its constraints and it settled there; the app asks the host to set its own there (`hlamp_wdo <id> swing`). |
| `HLAMP 3 WSWUNG id=<id> ok=<0\|1>` | HM-74 (host): answer to `hlamp_wdo <id> swing`: whether our tied prop was set there (not if it is no longer tied, or held). |
| `HLAMP 3 WHOLD id=<id> hand=<0\|1\|-> at=<t\|none>` | Our player holds a prop in a VR hand (0 left, 1 right) with the prop at `t`, or let go of it (`-`); other games draw it riding that hand (HM-31). Never without VR. |
| `HLAMP 3 WPROPS count=<n> events=<n> tied=<n>` | The props are set up when the addon becomes ready (HM-31): `n` props, the pickup, glove and (host) break events listened to, and (HM-44) how many are held by a constraint and left to this game's physics. |
| `HLAMP 3 WPROPSINFO props=<n> mine=<n> frozen=<n> pushed=<n> corrected=<n> lost=<n> taken=<n> pupheld=<n> pupsolid=<1\|0\|auto>` | Answer to `hlamp_wprops`. For checks: props by mode, how many moved here by themselves and were frozen, were put back at their rest while asleep, and were taken by our player while another player had them first. HM-62: how many started moving next to our player and were taken as its push, how many of those had one of the host's enemies' puppets touching them and were frozen instead, and the puppets' collision (`hlamp_wpupsolid`). |
| `HLAMP 3 WPLACED id=<prop> ok=<0\|1>` | Answer to `hlamp_wplace` (checks, HM-62). |
| `HLAMP 3 WPUPSOLID mode=<1\|0\|auto>` | Answer to `hlamp_wpupsolid` (checks, HM-62). |
| `HLAMP 3 WNPC list=<id>:<x>,<y>,<z>,<pitch>,<yaw>,<roll>,<anim>\|...` | Host, every 0.05 s (HM-32): each living enemy (zombies, headcrabs) and its animation code (0 idle, 1 walk, 2 run, 3 attack, 4 second attack, 5 flinch, 6 threat), up to 6 a line; one a second when nothing changed. |
| `HLAMP 3 WLOOK id=<id> look=<hash>,<mask>,<scale>,<r>,<g>,<b>[,<model>...]` | Host (HM-52): how our enemy looks (material group, mesh group mask for its body parts, scale in hundredths, render colour, and the clothing models its model attached), from the first look after it gets its id, when it changes (looked at every 2 s) and again every 10 s (the app keeps an unchanged one as it was); at most 255 characters. The app keeps it in the enemy's state. |
| `HLAMP 3 WSCRIPT id=<id> s=<script>\|-` | Host (HM-55): a scripted animation our enemy plays: `<idle\|act>,<loop>,<age-ms>,<yaw>,<x>,<y>,<z>,<a>,<b>,<c>` (`idle`: `a` is the idle a map's `scripted_sequence` holds it in; `act`: `a` the entry, `b` the action, `c` the idle after it, `-` for none; how many ms ago it began, the yaw and place it stood at), when it begins, again every 10 s, and `-` when it ended (the sequence's `OnEndSequence` or `OnCancelSequence`, its death, or it attacked). The app keeps it in the enemy's state with the start on the host's clock. |
| `HLAMP 3 WNPCHIT slot=<slot> id=<id> dmg=<n>` | Host (HM-32): our enemy `id` hit the avatar of the player in `slot`; the app tells that player's game. |
| `HLAMP 3 WHIT id=<id> dmg=<n> by=<player\|world> [grp=<head\|chest\|generic> at=<x,y,z> dir=<x,y,z>] [how=thrown]` | Client (HM-32): our drawing of the host's enemy was hit for `n` (by our player or something else); its health is put back. HM-56: `how=thrown`, a prop our player threw struck the puppet, with the damage one game deals at the speed it struck (`docs/research/enemies.md`, "Thrown objects (HM-56)"). HM-53: with `grp`, our player's shot, placed on the puppet: the part it met (`head` near the head attachment, `chest` the rest, `generic` for a kind without parts), the point relative to that part in the enemy's own axes (forward, left, up), the way the shot went, and `n` the weapon's damage for one bullet. |
| `HLAMP 3 WSHOT id=<id> aim=<part> ent=<puppet\|copy\|world\|none\|class> ok=<0\|1>` | Answer to `hlamp_wshoot` (checks, HM-53): what the ray from our player's eyes met; `ok=1` when it met the enemy's puppet, which then took the damage. Anything else it met is not hurt (a miss). |
| `HLAMP 3 WTHROWN id=<prop> npc=<id> ok=<0\|1> why=<thrown\|reason> mass=<n\|-> pre=<x,y,z> from=<x,y,z> to=<x,y,z> now=<x,y,z>` | Answer to `hlamp_wthrowat` (checks, HM-56): whether the prop was thrown (or why not: `no_prop`, `not_ours_<mode>`, `no_puppet`, ...), its mass, where it was, where it was put, the puppet's middle it was thrown at, and where it is now. |
| `HLAMP 3 WHURT id=<id> dmg=<n> before=<hp> hp=<hp> ok=<0\|1>` | Client (HM-32): a host's enemy hit our player (`hlamp_whurt`). |
| `HLAMP 3 WNPCINFO id=<id> role=<r> npc=<0\|1> valid=<0\|1> hp=<n\|-> at=<t\|none> anim=<code\|-> pup=<0\|1> pupat=<t\|none> seq=<name\|-> rag=<0\|1> chase=<slot\|-> sends=<n\|-> goal=<x,y,z\|-> named=<0\|1> cdist=<n\|-> attacks=<n\|-> hits=<n\|-> look=<look\|-> copylook=<look\|-> raglook=<look\|-> shots=<generic>,<head>,<chest> lastshot=<part>:<n>\|- thrown=<n>/<last>\|- tdbg=<dv>,<n> merged=<0\|1> pdbg=<outputs>,<missed> deathms=<n\|-> script=<s\|-> slag=<ms\|-> swant=<phase>/<n> eyes=<x,y,z\|->` | Answer to `hlamp_wnpcinfo` (checks): what this game has for an enemy: its copy, the client's puppet and its animation, its ragdoll, and (host) whom it chases and its hits. HM-52: the look read back from the host's enemy or the client's puppet, and on a client its copy's and its ragdoll's (as in `WLOOK`). HM-53: shots by part (host: applied to its enemy, `lastshot` with the scaled amount; client: placed on its puppet, with the weapon's damage), and on a client whether the copy is bone merged onto the puppet, how many damage outputs its puppet fired and how many of those met nothing when placed again (`pdbg`), and once the enemy died, the milliseconds from this game's last shot at it to its ragdoll (`deathms`, timed by the game). HM-56: thrown objects (`thrown`: client, the hits its followed props made on the puppet and the last one's `speed:damage`; host, the plain damage requests applied and the last amount; kept after the enemy is gone), and on a client the biggest change of velocity of a prop striking the puppet and how many props are followed now (`tdbg`). HM-55: the scripted animation (host: the `WSCRIPT` text it last sent; client: the animation its puppet plays for the host's script, how many ms after the host's enemy began its action the puppet began it, `slag`, and which script it keeps and how many it was given, `swant`), and where the eyes attachment is (host: its enemy's; client: the puppet's). |
| `HLAMP 3 WHEALTH hp=<n> hurts=<n>` | Answer to `hlamp_whealth` (checks): our player's health and the hits from the host's enemies taken. |
| `HLAMP 3 WNPCSPAWNED ok=<0\|1> i=<index\|->` | Answer to `hlamp_wnpcspawn`. |
| `HLAMP 3 WSPAWN n=<n> i=<index> class=<class> name=<name\|-> model=<model\|-> at=<t>` | Host only, looked for once a second: a shared entity made after the map loaded. The app answers `hlamp_wid <n> <id>`, except for break pieces and ragdolls (HM-45: each game's own), which get no id and are never reported. |
| `HLAMP 3 WSPAWNED id=<id> ok=<0\|1>` | Answer to `hlamp_wspawn`. |
| `HLAMP 3 WLATE id=<id> class=<class> kinds=<door,button,trigger,puzzle>` | HM-47: an entity given its id after the addon became ready (the host's spawn after `hlamp_wid`, a client's `hlamp_wspawn`, one the desync repair made again) was set up as a door, button, trigger or puzzle, the same as a listed one. Printed only when it is one of those. |
| `HLAMP 3 WBOUND id=<id> class=<class> name=<name>` | HM-47, client: `hlamp_wspawn` found an entity of that class and name within 16 units in its own game with no id (its own template ran before its list, the host's after) and gave it the id instead of making a copy, so it keeps the map's wiring. |
| `HLAMP 3 WOBS id=<id> ok=<0\|1> door=<-\|m\|0\|1> solved=<-\|0\|1> on=<-\|0\|1> prog=<n\|-> count=<n\|-> at=<t\|none>` | HM-40, answer to `hlamp_wobs`: how a shared entity looks in this game now, read from the game: there or gone, a door on its way (`m`), shut or open, a puzzle solved or powered, a handle's turn in thousandths, a button's presses, where a prop is (only one the host's game simulates, not held). |
| `HLAMP 3 WUNKNOWN i=<index> class=<class> name=<name\|-> model=<model\|-> by=<player\|world>` | HM-40, during `hlamp_wobs` (a client): an entity of a shared class this game made that has no id (made by a script here), reported once. `by=player` when it is our player's own (held, worn, its owner or parent our player). |
| `HLAMP 3 WOBSEND count=<lines> unknown=<n>` | End of a `hlamp_wobs` pass. |
| `HLAMP 3 WREVIVED id=<id> ok=<0\|1>` | Answer to `hlamp_wrevive`. |
| `HLAMP 3 WDESYNC id=<id> what=<what> ok=<0\|1>` | Answer to `hlamp_wdesync` (checks). |
| `HLAMP 3 WINFO id=<id> valid=<0\|1> known=<flags> hp=<n\|-> class=<class> stripped=<0\|1> shattered=<0\|1> door=<state\|-> at=<t\|none> count=<n\|-> opens=<n\|-> mode=<m\|-> frozen=<0\|1> rest=<t\|none> fixes=<n\|-> moving=<0\|1> held=<0\|1> tied=<0\|1> swing=<ours\|other\|-> tfix=<n> puz=<kind\|-> solved=<0\|1> on=<0\|1> prog=<n\|-> stopped=<0\|1> seq=<name\|->` | Answer to `hlamp_winfo`. For checks. `door` is a door's own state as its outputs said (`closed`, `opening`, `open`, `closing`, `+locked` when a player found it locked), `at` where the entity is, `stripped` whether this game removed it at load (rule 4; HM-63), `shattered` whether this window (`func_shatterglass`) broke in this game (its own `OnBroken` fired; HM-69), `count` the host's presses a button was given (a client) or `0` (the host), `opens` how many times the door started opening; for a prop (HM-31) its `mode` (`mine`, `host`, `player`), whether we froze it, the rest it has, how many times it was put back there, whether this game is sending it as moving, whether our player holds it and whether a constraint still holds it (HM-44), and for a tied one (HM-74) who is swinging it now and how many times it was set back at the host's rest; for a puzzle (HM-33) its kind (`hack`, `console`, `path`, `handle`), whether this game's puzzle is solved or powered, a handle's turn in thousandths and whether a hacking plug's trigger was taken away here; `seq` the model's animation. |
| `HLAMP 3 WPUZZLES hacks=<n> consoles=<n> paths=<n> handles=<n> per_player=<n>` | HM-33: the puzzles set up when the addon became ready; `per_player` hacking plugs next to a crafting station, left alone. |
| `HLAMP 3 WPROG id=<id> value=<0-1000> by=<player\|world>` | HM-33: a wheel or handle in this game turned (by at least 10 thousandths), not by a replay. The host: every change. A client: a request when `by=player`. |
| `HLAMP 3 WNAMED name=<name> valid=<0\|1> at=<t\|none> seq=<name\|->` | Answer to `hlamp_wnamed` (checks, HM-33). |
| `HLAMP 3 WKINDS doors=<n> buttons=<n> triggers=<n> feeds=<n>` | HM-30: the addon set up this many doors, buttons and touch triggers once ready; HM-63: and (a client) this many outputs of props that make a random picker pick, reported when its player did it. |
| `HLAMP 3 WDOOR id=<id> flags=<f> at=<t\|none> by=<player\|world>` | HM-30: a door's state as this game sees it (flags 2 open, 4 locked, 128 moving; `at` where it stopped, `none` while it moves). The host: every change. A client: only a settled door that is open where the host's is closed or the other way, not while a replayed `Open` or `Close` still moves it; once per host state. |
| `HLAMP 3 WBACK id=<id> why=no_answer` | HM-30, a client: the host never followed our player's door push (2.5 s), so our door went back to the host's state. |
| `HLAMP 3 WPRESS id=<id> ok=<0\|1> [why=same_press]` | HM-30, the host: a client's press was done (`ok=1`), or dropped because the host's button was pressed within 0.3 s of it (the same press). |
| `HLAMP 3 WTOUCH id=<id> out=<OnStartTouch\|OnEndTouch> ok=<0\|1> [why=outside\|disabled]` | HM-30, the host: a client's touch was fired, or not: that player's avatar wasn't inside the trigger, or the host's trigger is disabled (no answer to `TouchTest`). |
| `HLAMP 3 SPOT why=<why> map=<map> at=<t>` | HM-34: answer to `hlamp_spot`: where our player's feet are (yaw only). The host's app asks on each autosave: that is the checkpoint. |
| `HLAMP 3 TP why=<why> ok=<0\|1> at=<t>` | HM-34: answer to `hlamp_tp`: our player was moved (`cp` a checkpoint, `arrive` near the host on arrival, `follow` a level change). |
| `HLAMP 3 FOLLOW how=<trigger\|console> name=<name>` | HM-34: answer to `hlamp_follow`: our game began the host's level change, through its own trigger there (named) or the console's `changelevel`. |
| `HLAMP 3 DOWN hp=<hp> at=<t>` | HM-34: our player's health is at 1 or less (`buddha 1` keeps it from dying); said again every 3 s while it stays there. The app answers with `hlamp_respawn`. |
| `HLAMP 3 RESPAWN hp=<hp> moved=<0\|1> at=<t>` | HM-34: answer to `hlamp_respawn`: our player is back with this health. |
| `HLAMP 3 WRESIN id=<id> n=<n>` | HM-43: our player stored resin item `id` in the backpack and our player's count went up by `n`: gone from this game while our player held it lately, with a rise in the count within 1.5 s either side. Once per item. The app asks the host to count it for everyone. |
| `HLAMP 3 RESINADD n=<n> now=<count>` | HM-43: answer to `hlamp_resin_add`: our player was given `n` resin others found and has `now`. |
| `HLAMP 3 RESIN n=<count>` | HM-43: answer to `hlamp_resinq`: our player's resin. |
| `HLAMP 3 WRESINSTORE id=<id> ok=<0\|1> [n=<n>]` | HM-43: answer to `hlamp_wresin`. |
| `HLAMP 3 WAITLEVEL name=<trigger>` | HM-34, a client: our player walked into a level change, which is off in this game (rule 4): it waits for the host's player. Once per visit. |

## Console commands

| Command | Does |
| --- | --- |
| `hlamp_ping <id>` | Prints `PONG`. Used by `hlamp-check` to prove the addon is loaded and answering. |
| `hlamp_time` | Prints `TIME`. For checks (HM-46: a level change's hold). |
| `hlamp_testnpc <class> <x> <y> <z>` | Makes an enemy there for a check and prints `TESTNPC`; `hlamp_time` then says where it is. |
| `hlamp_rate <n>` | `POSE` lines a second, 0 to 90 (0 stops them; default 30, HM-12's rate). Prints `RATE`. |
| `hlamp_add <slot> <name>` | Draws another player in slot 0-15: a headset prop, left and right glove props and a name tag above the head, all non-solid, parked far outside the map until the first pose. Replaces what was in the slot. Prints `SLOT`. In the first second after the script starts (while its models finish loading) the avatar waits: poses sent for it are kept, and it is spawned, and `SLOT` printed, when that second is over. |
| `hlamp_remove <slot>` | Removes a slot's avatar. Prints `SLOT`. |
| `hlamp_pose <slot> <head> <left> <right> [<slot> ...]` | Sets the newest pose of one or more slots; prints nothing when all is well. `<head>` is six numbers (`x y z pitch yaw roll`), each hand six numbers or `-` for no hand (a player without VR; that glove is parked out of sight). A full slot is 19 arguments, so one command takes up to 3 slots (the console keeps only 510 characters and 62 arguments of one command, `docs/research/hla-modding.md`). For more players, send several `hlamp_pose` commands joined with `;` in one console packet (`protocol::pose_commands` in Rust builds them). Slots with no avatar are ignored. |
| `hlamp_dump` | Prints an `AVATAR` line per avatar, then `DUMP`. For checks. |
| `hlamp_wlist host\|client` | Lists the shared entities (`WENT` lines, then `WLIST`) and starts the world over for this map. Asked for in the first second of game time after the script started, it answers when that second is up (HM-57): a game that was already at its menu runs the script before the map's `logic_auto` entities fire, and what they spawn would be missing from the list. The host's addon gives each its id and is ready (`WREADY`); a client's takes away the authority of shared logic (`WSTRIP`; each enemy is replaced by a sleeping, hidden copy, which is handed what the enemy carried, such as a zombie's clip: HM-35) and waits for its ids. |
| `hlamp_wids <n>_<id>,<n>_<id>,...` | A client's ids, from the app's matching. Not `n:id`: the console splits arguments at `:`. At most about 480 characters a command; the app sends several. |
| `hlamp_wready` | A client's ids are all given: report from now on. Prints `WREADY`. |
| `hlamp_wid <n> <id>` | The host's app gives an entity reported by `WSPAWN` its id. HM-50: if the entity is already gone (a `trigger_once` touched and removed in the moment the id took to come back), it answers `WGONE id=<id> by=world` instead, so the host's state says it is removed and no other game keeps a copy. |
| `hlamp_wset <id> <flags> <hp\|-> <count> <x y z pitch yaw roll\|-> [force]` | The host's state of an entity, replayed in a client's game: removed (a copy of the host's enemy first lets go of what it carried, as the host's enemy drops it: HM-35), broken (`Break`), open (`Open`/`Close`), locked (`Lock`/`Unlock`), health (`SetHealth`; HM-53: a host enemy's health at or below 0 shows its death at once, without waiting for the host's game to remove it, about 0.75 s later). It becomes the entity's known state, so its effects are never reported back. With `force` (HM-41: local drift, or a refused request) open/closed and locked/unlocked are fired again even when the known state already says so, since the game may differ from it. HM-30: a door is applied as in "Doors, buttons and triggers" below, the transform being where the host's door stopped; `count` is a button's presses, each new one replayed once. |
| `hlamp_wmove <id> <x y z pitch yaw roll> [<vx vy vz>]` | Places an entity where another game has it. A prop another game simulates is frozen (`DisableMotion`) and placed (angles, then origin); its velocity is kept in case our player takes it over (HM-31). Ignored for a prop this game simulates or one riding a hand. |
| `hlamp_wown <id> <mine\|host\|player> [<x y z pitch yaw roll> [tied]]` | Who simulates a prop now (HM-31): this game, the host's (a client: at rest here, frozen while the host moves it), or another player's (frozen here, following). With a transform, the prop has settled there: it is set exactly (angles, then origin) with motion on, in every game. A prop of ours given to another player is dropped and frozen. HM-74: `tied` means the host's prop still hangs on its constraints there (it swung): a client's tied copy further off is set there with motion on, not broken loose. |
| `hlamp_wride <id> <slot> <hand> <x y z pitch yaw roll>` / `hlamp_wride <id> -` | A prop another player holds rides that player's avatar glove (`SetParent`, local origin and angles), or stops riding (HM-31). |
| `hlamp_wgrab <id>`, `hlamp_wthrow <id> <vx vy vz>`, `hlamp_wpush <id> <vx vy vz> [player]`, `hlamp_wbreak <id> player\|world` | For checks without VR (`hlamp-bot pair --props`): our player picks a prop up; lets go of it at that speed (`ApplyAbsVelocityImpulse`); the prop is knocked by nobody (HM-74: or by our player, with `player`); the prop breaks (`Break`), as our player or the world. HM-72: `hlamp_wgrab`, `hlamp_wthrow` and `hlamp_wpush` also take a name, for routes; HM-76: or `@x,y,z`, the shared prop nearest that point (within 32 units), for props with no name. |
| `hlamp_wprops` | Prints `WPROPSINFO`. For checks. |
| `hlamp_wnpc <id> <x y z pitch yaw roll> <anim>` | Client (HM-32): where the host's enemy is and what it does: moves the puppet there (and our hidden copy, which HM-53 bone merges onto the puppet, with it) and plays the code's animation; a flinch the puppet plays for our own shot (HM-53) plays out first (0.5 s). |
| `hlamp_wlook <id> <look>` | Client (HM-52): the host's look for an enemy (as in `WLOOK`): sets the mesh group mask, material group, scale and colour on the puppet and swaps its own clothing for the host's (bone merged); the hidden copy gets the mask and material group and loses its clothing. Kept for a puppet made later and for the ragdoll. |
| `hlamp_wss <name> <target> <flags> <loop> <x> <y> <z> <yaw> <idle> <entry> <play> <post>` | Both (HM-55): one of the map's `scripted_sequence`s that poses an enemy, as the app read it from the map's `.vpk` (`-` for no animation), sent before the world starts. Host: the sequence (found by name, the nearest of several) has its `OnBeginSequence`, `OnEndSequence` and `OnCancelSequence` hooked, and an enemy whose sequence starts when it spawns (flag 16) is noted in its idle; sequences a template makes later are found within a second. Client: its own copy of the sequence is removed, so only the host's runs. |
| `hlamp_wscript <id> <idle\|act> <loop> <age-ms> <yaw> <a> <b> <c>` / `hlamp_wscript <id> -` | Client (HM-55): the host's scripted animation for an enemy (as in `WSCRIPT`), begun `age-ms` ago by the host's clock; the puppet plays the same named animations from that point (entry, then the action once or looping, then the idle after it), and plays no animation codes until `-` puts it back on them. Kept for a puppet made later. |
| `hlamp_whurt <amount> <id>` | Client (HM-32): the host's enemy `id` hit our player; our player takes `amount`. |
| `hlamp_spot <why>` | HM-34: prints `SPOT` with where our player stands. |
| `hlamp_tp <x> <y> <z> <yaw> <why>` | HM-34: moves our player's feet there. In VR the play space (the HMD anchor) moves by the same amount, so the player keeps their place in the room; without VR the player entity moves. Prints `TP`. |
| `hlamp_follow <x> <y> <z> <yaw> <map> <landmark\|->` | HM-34, a client: the host's game began a level change with its player at (x, y, z). Moves our player there and fires `ChangeLevel` on our own (disabled) level change trigger there, with our player as the activator (without one the trigger never changes level), or runs `changelevel <map> <landmark>` when there is none (a disabled trigger refuses the console's `changelevel` but takes the input), so our player crosses with its health, ammo and inventory. Prints `FOLLOW`. |
| `hlamp_resin_add <n>` | HM-43: gives our player `n` resin others found (`hlvr_addresources 0 0 0 <n>`; cheats are on). That rise is never taken for a find. Prints `RESINADD` 0.3 s later. |
| `hlamp_resinq` | HM-43, checks: prints `RESIN` with our player's resin (the response criterion `current_crafting_currency`, the only way a script reads it). |
| `hlamp_wresin <id>` | HM-43, checks without VR (no backpack): stands in for our player storing resin item `id`: our player's count goes up by what it is worth (small 1, large 5 here; in VR, what the game adds), and the item is gone, our player its cause. Prints `WRESINSTORE`; `WRESIN` follows as for a real find. |
| `hlamp_respawn [<x> <y> <z> <yaw>]` | HM-34: our player was down: full health (its maximum), and moved there when given. Prints `RESPAWN`. |
| `hlamp_whit <id> <n> player\|world` | For checks without a gun: our copy of an enemy takes `n` damage from our player or the world (reported as plain damage). |
| `hlamp_wdamage <id\|name> <n> [player]` | For checks (HM-63, `pair --late`): a shared entity (by id, or HM-48: by name) takes `n` damage in this game only, from our player or the world, so its `OnTakeDamage` wiring runs here (a nailed board's break-or-fall pick). Prints `WDAMAGE id=<id> ok=<0\|1>`. (Named `hlamp_whurt` before HM-66, which hid the enemy-hit command of the same name.) |
| `hlamp_wshoot <id> <head\|chest\|center> <n>` | For checks without a gun (`hlamp-bot pair --enemies`, HM-53): our player shoots enemy `id`'s puppet as a gun would: a ray from its eyes at that part (`head`: the eyes attachment; `center`: the middle; `chest`: the stomach, shot level from at least 48 units out, since from eye height a close zombie's head is in front of its body), traced as a bullet is (`MASK_SHOT`), and the game's bullet damage `n` on what it meets; the hit is then placed like a VR shot. Answers `WSHOT`. |
| `hlamp_wthrowat <prop> <id> <speed> <dist>` | For checks without hands (`hlamp-bot pair --thrown`, HM-56): our player throws a prop it holds at enemy `id`'s puppet. The prop is set (frozen) between the puppet's middle and our player, at most `dist` units from the puppet and at least 48 from our player, and a tenth of a second later let go at the puppet's middle at `speed`, a little upward for the drop; it is then followed like any thrown prop. Answers `WTHROWN`. |
| `hlamp_wplace <prop> <x> <y> <z>` | For checks (`hlamp-bot pair --shove`, HM-62; on the host, whose game owns the props): sets a prop there upright and still, motion back on a tenth of a second later, as nobody; the move is shared like any other. Answers `WPLACED`. |
| `hlamp_wpupsolid 1\|0\|auto` | Client, for checks (HM-62): the host's enemies' puppets' collision. `1` solid (the default: shots meet their hitboxes, and they can shove props); `0` off (`DisableCollision`: props and shots pass through); `auto` off, and on only while our player is within 150 units of the puppet or a hand (without hands, the eyes) points within 48 units of its middle. Answers `WPUPSOLID`. |
| `hlamp_wnpcinfo <id>`, `hlamp_whealth` | Print `WNPCINFO`, `WHEALTH`. For checks. |
| `hlamp_wnpcspawn <class> <x> <y> <z> <yaw> <name>` | Makes an enemy in this game as a map's maker would (checks, on the host). |
| `hlamp_wspawn <id> <class> <model\|-> <x y z pitch yaw roll> <name\|->` | Makes an entity the host's game made (`SpawnEntityFromTableSynchronous`) and gives it the id; HM-48: an `item_item_crate` gets its contents (`MAP_KEYS.crates`, else one energy gun clip), as a crate with no `ItemClass` deletes itself, and on a client takes damage only from its own player (see "Who caused it"); HM-47: on a client, an entity of its own with that class and name within 16 units and no id yet (not an enemy) is given the id instead (`WBOUND`). Once the addon is ready the entity is set up like a listed one (`WLATE`). Prints `WSPAWNED`. |
| `hlamp_wdo <id> remove\|fire <output> [slot]\|damage <n>\|shot <n> <part> <x,y,z> <dx,dy,dz>\|progress <n>\|swing <x,y,z,p,y,r>` | On the host: applies a client's request in the host's own game. HM-74: `swing` sets our prop still held by its constraints where a client's player swung theirs (motion on) and makes that its rest (`WREST ... tied=1`), answered with `WSWUNG`. HM-53: `shot` is a player's shot on an enemy, scaled for the part with this game's skill values (a zombie's head by `sk_zombie_dmg_head`, the body by `sk_npc_chest`, times `sk_dmg_inflict_scale<skill>`) and dealt as the game's bullet damage at the same point of our enemy, pushed the way the shot went. Not a replay, so what changes is reported and goes to everyone. HM-30: a door's `OnOpen`/`OnClose` is done with `Open`/`Close`; a trigger's `OnStartTouch`/`OnEndTouch` is checked first (the avatar of `slot` inside, the trigger enabled) and answered with `WTOUCH`; a button's press waits 0.3 s and is answered with `WPRESS`; HM-33: a puzzle's solve fires its output (a hacking plug's trigger is then taken away) and `progress` turns a handle to `n` thousandths; anything else fires the output with the host's player as its activator. |
| `hlamp_whook <id> <output>` | Reports the entity's output as `WEVENT` (`RedirectOutput`). The door, button and puzzle tickets hook what they share. |
| `hlamp_wtest <id> <output> player\|world` | For checks: fires the entity's output in this game with the local player (or nothing) as its activator, as a player's press or the map's own logic would (`hlamp-bot pair --world`). |
| `hlamp_winfo <id>` | Prints `WINFO`. For checks. |
| `hlamp_wobs [all]` | HM-40: prints `WOBS` for each shared entity whose look changed since the last pass (every one with `all`), on a client `WUNKNOWN` for each new entity of a shared class without an id, then `WOBSEND`. |
| `hlamp_wrevive <id> [x y z pitch yaw roll]` | HM-40: this game lost shared entity `id` that the host's still has: makes it again (the class, model and name it had here; an enemy as a sleeping copy) at that transform, or where it last was, with the id. Prints `WREVIVED`. |
| `hlamp_wpark <id> <x y z pitch yaw roll> [tied]` | HM-40: a prop that is somewhere else here than the host's rest is frozen there (parked) until the host moves it or our player comes near, so a prop the host's game holds up (a nailed board) doesn't fall again here. HM-44: a prop still held by a constraint within 4 units and 10 degrees of that rest is left as it is (freezing it can break the constraint). HM-74: with `tied` (the host's still hangs there), a tied copy further off is set there with motion on, never frozen or broken loose. |
| `hlamp_wkill <index>` | HM-40: removes an entity this game made that the host's world doesn't have (never one with an id). |
| `hlamp_wdesync <id> open\|close\|move <dx dy dz>\|remove`, `hlamp_wdesync 0 spawn <class> <model\|-> <x y z>` | For checks (`hlamp-bot pair --desync`): changes a shared entity in this game behind the sync's back (no report, no put-back of the addon's own: a door's look is hidden from its reports, a moved prop is parked where it was moved), or makes an entity without an id. Prints `WDESYNC`. |
| `hlamp_wturn <id> <0..1> player\|world` | For checks without VR (`hlamp-bot pair --puzzles`, HM-33): turns a wheel or handle as a hand would (`SetCompletionValue`, then its `Position` output with that value, which moves what it drives). |
| `hlamp_wnamed <name>` | Prints `WNAMED` for the first entity of that name, listed or not (what a puzzle opened). For checks. |
| `hlamp_entdump` | A developer command: prints an `ENT` line for every entity in the map, then `ENTDONE`. Used by the `entdump` research tool (`cargo run -p hlamp-check --example entdump`) and `tools/entcompare.py` to find entity ids every game agrees on (`docs/research/chapter.md`). A map has 1,000 to 1,400 entities, so the answer is long. |

**Smoothing.** Every frame (90 a second) each avatar part moves part of the
way to its newest pose, halving the distance left every 20 ms, so it glides
between updates (30 a second) and settles about 0.1 s after the last one.
Angles take the short way round. A part's first pose, or a jump of more than
256 units (a teleport), is taken at once.

**Models.** The avatar models are the ones KCOM used:
`models/props/choreo_office/headset_prop.vmdl`,
`models/hands/alyx_glove_left.vmdl` and `..._right.vmdl` (still in the game).
The script precaches them (`Precache`), so they load in maps that don't use
them; `hlamp-check` fails if the game says a model `is not loaded`. The
precached models finish loading a moment after the script starts: a prop
spawned with one in the first frames can print "requested is still pending
and is not loaded", so `hlamp_add` holds avatars added in the script's first
second (HM-22).

**Running the script twice** keeps the avatars (they live in the global
`HLAMP`) and only the newest copy's think runs, so poses aren't printed
twice. After a map change the old props are gone; their slots are forgotten
and must be added again.

## The shared world (HM-29)

The rules are in `docs/projects/P-1.md` ("Replication rules"); this is the
addon's part of them.

- **Ids.** After each map load the app sends `hlamp_wlist`. Only classes
  HLA-MP shares are listed (props, doors, buttons, breakables, triggers,
  logic, NPCs and makers, items, puzzle entities; `SHARED` in the script),
  never our own `hlamp*` entities. The host's ids are its walk order; a
  client's app matches its list to the host's (class and name, nearest place
  within 16 units, then walk order; `hlamp_net::matching`) and gives the ids
  with `hlamp_wids`.
- **Windows (HM-69).** A `func_shatterglass` ignores `Break`, so the
  break is shared through its `OnBroken`, reported as `WEVENT ... out=OnBreak`
  in either game. The host's sets the window's broken state for everyone,
  and a client's game then fires `Shatter` on its own pane (the shards are
  each game's own). On a client the report is an echo of that state, or a
  request when its player broke the window first; the host's game answers a
  request with `Shatter`.
- **Clients don't run shared logic** (rule 4). A client's `hlamp_wlist`
  disables its `trigger_changelevel`, `trigger_once`, `trigger_multiple`,
  `trigger_autosave` and (HM-48) `trigger_look`, and removes its `logic_autosave`, `npc_maker`,
  `npc_template_maker`, `point_template` and `env_entity_maker` (after they
  are listed, so the ids still match, and never reported as gone). The
  host's game runs them, and what they do comes as state. HM-63: it also
  removes the map's random pickers (`RANDOM_LOGIC` in `hlamp_main.lua`,
  made by `tools/randomlogic.py --lua`: each `logic_case` sent
  `PickRandom` or `PickRandomShuffle`, each `logic_timer` with a random
  interval, any `logic_random_outputs`), so only the host's game picks;
  a hit by its player on a prop that makes one pick (a nailed board's
  `OnTakeDamage`) is reported (`WEVENT by=player`) and the host's game fires
  that output (docs/research/chapter.md, "Random map logic").
  HM-48: a client's player who looks into one of its disabled
  `trigger_look`s (inside it, facing its target for its look time, from the
  `MAP_KEYS.looks` table `tools/mapkeys.py --lua` makes) is reported as
  `WEVENT out=OnTrigger by=player` (`OnTimeout` when the trigger's timeout
  passes first); the host's game checks the avatar is inside and its own
  trigger enabled, fires `OnStartLook` and `OnTrigger` (or `OnTimeout`) and
  removes it if it fires once.
- **Reports only what differs from the host's state** (rule 5). Each listed
  entity has a known state: the last one the host gave (`hlamp_wset`), or
  what the addon last reported. A change is reported only when it differs, so
  a replayed removal or health is never reported back, even when it takes
  effect frames later. A `replaying` flag also covers outputs that fire at
  once during a replay. The app checks again against the host's state
  before it sends a request.
- **Who caused it (HM-41).** Every `WGONE`, `WHP` and `WEVENT` carries
  `by=player` or `by=world`. It is `player` when the local player did it:
  the output's activator (or, for health and removals, the attacker of a
  hooked `OnTakeDamage`, `OnDamaged`, `OnHealthChanged` or `OnBreak`) is the
  player, its HMD avatar, or anything whose owner or parent chain reaches
  them (hands, weapons); or the entity is held by the player, or was hit,
  picked up, released (thrown, dropped) or broken by them (`break_prop`
  with `player_held`, `player_thrown` or `player_dropped`) in the last 5
  seconds. `item_pickup` and `item_released` name a class, not an entity, so
  the nearest listed entity of that class (and name) within 80 units of a
  hand or the eyes is taken. Everything else is `world`: map logic still
  running in a client's game, its own AI, physics knocks, cleanup. A
  client's app sends the host a request only for `by=player`; the rest is
  local drift, put back with `hlamp_wset ... force`. The damage hooks and
  event listeners are set up on a client when it becomes ready (`WCAUSE`).
  HM-48: every `func_physbox` is hooked too (the maps give none any
  health). A client's `item_item_crate`s and `func_physbox`es take damage
  only from its own player (a `filter_activator_class` for `player`, set
  with `SetDamageFilter`; not `a5_ending`'s `brush_target`, which has a
  filter of its own): an enemy's puppet or a shove can't break them there,
  and what the host's game breaks arrives as state.
  HM-72: the same rule for everything whose damage or break drives map
  logic, from the maps' own lists (`MAP_KEYS.damage` and `MAP_KEYS.ties`,
  `tools/mapkeys.py --lua`): a client's listed props and breakables take
  damage only from its own player (unless the map gives one a filter of
  its own), and the damage outputs its player causes (`OnTakeDamage`,
  `OnDamaged`, `OnHealthChanged`, `OnHitByPlayer`) are sent as `WEVENT
  by=player`, which the host's game fires. A listed constraint is turned
  off and an unbreakable stand-in of the same name holds what it held, so
  a shove or a puppet can't break it; a `Break` input (the map's wiring
  its player's hit or pickup runs, or the host's prop coming loose,
  `WUNTIE`) breaks both and the map's own still fires its `OnBreak`. While
  its player holds the prop, the map's own constraint holds it instead, so
  a pull tears it loose as in a plain game. See
  `docs/research/chapter.md`, "Damage and constraint breaks".
- **Doors, buttons and triggers (HM-30).** Set up when the addon becomes
  ready (`WKINDS`); the evidence and the table of what is shared how are in
  `docs/research/chapter.md`.
  - *Doors* (`prop_door_rotating*`, `func_door*`) are STATE, read every look
    from where the door is against where it stood closed: moving (more than
    0.5 degrees or units since the last look, two still looks to settle),
    which way, open (settled more than 3 from closed), where it stopped.
    Their outputs (`OnOpen`, `OnFullyOpen`, `OnClose`, `OnFullyClosed`,
    `OnLockedUse`) only tell the addon the door's own state (`door=` in
    `WINFO`) and that a player found it locked. A client applies the host's
    state so it converges from any start: open or opening is `Unlock` and
    `Open`, closed or closing `Close`, locked `Lock`, each fired only when
    the door isn't already that way (or with `force`); once both have
    settled, its door is put where the host's stopped (`SetAbsOrigin`,
    `SetAngles`) when more than 2 off. A difference it didn't make itself
    (not in the 3 s a replayed `Open` or `Close` moves it) is reported once
    (`WDOOR`), `by=player` when the player is within 128 units or the door's
    output had the player as activator.
  - *Buttons* (`func_physical_button` `OnIn`, `func_button` `OnPressed`): a
    press is reported (`WEVENT`) and the host counts it; a client replays
    each new count step once with `FireOutput`, minus the presses its own
    player made (which already ran there). Its output in the 0.2 s after a
    replay is not reported.
  - *Touch triggers* (`trigger_once`, `trigger_multiple`): the host hooks
    `OnStartTouch`, `OnTrigger` and `OnEndTouch` (`WEVENT`). A client's are
    disabled; every look it tests whether its player's feet or eyes are in
    one (`TransformPointWorldToEntity`, `GetBoundingMins`/`Maxs`) and
    reports `OnStartTouch` when the player walks in (and `OnEndTouch` when
    it leaves a `trigger_multiple`), always `by=player`.
- **Physics props (HM-31).** The rules are in `docs/projects/P-1.md`
  ("Physics props"). Each prop (`prop_physics`, `func_physbox`, `item_`;
  not one parented to something, such as a roller door's physbox, which
  moves with its parent: HM-33) has
  a mode in each game (`mode=` in `WINFO`): `mine` (this game simulates it:
  the host's for every prop nobody holds), `host` (a client's view of those)
  or `player` (another player's game has it). Every 1/30 s the addon looks
  at every prop:
  - *mine*: a prop that moved is reported (`WMOVE`; HM-76: while it
    moves, at least every 0.5 s, so a copy never waits the 1 s below); once it has been
    still (under 0.1 units a look) for 0.5 s, or 5 s after our player let
    go of it, its rest is reported (`WREST`). The app sets the exact rest
    back (`hlamp_wown ... <t>`), even here.
  - *host* and *player*: a frozen copy follows `hlamp_wmove`. A `host` copy
    with no sample for 1 s goes back to its rest with motion on (after 3
    tries it stays frozen there until the host moves it). An unfrozen prop
    that starts moving by itself is frozen at once, unless our player
    caused it (holds it, hit or threw it lately, or is within 72 units),
    which makes it ours (`WCLAIM`). HM-62: within 72 units is not enough
    while one of the host's enemies' puppets touches it (its box, grown by
    12 units, meets the puppet's): a puppet is moved by setting its place
    and can shove props the host's enemy never touched, so that shove is
    frozen like any other. HM-42: only holding, pulling, catching,
    hitting or throwing it starts "lately" (5 s); taking it because it moved does
    not, so a prop the host refused and put back that keeps wobbling here
    is frozen once our player is gone, not claimed again. A still prop more than 0.1 units or 0.1
    degree off its rest is put back there while asleep (up to 3 times per
    rest), as is a prop of ours that settled a little off the rest it was
    given. A client copy that still won't stay is kept frozen at the rest
    (parked) until the host moves it or our player comes within 72 units;
    when the host's own copy won't stay, where it stays is reported as the
    new rest. HM-50: such a new rest within 8 units and 30 degrees of the
    last (a leaning prop creeping in the host's game, re-rested every second
    or two) finds a client copy that had to be put back or parked at the
    last one parked straight away at the new one, unless our player is
    within reach, rather than let go to tip its own way again.
  - *Setting a rest*: a copy already within 0.1 of it is only placed (it
    stays asleep); any other is frozen, placed (angles, then origin), and
    let go two looks later with `Sleep` (turning motion on wakes a prop,
    and in the same frame the place is lost). For 1 s after, it may settle
    unwatched; for 3 s, a slide of under 16 units nobody caused is only
    settling: put back once still, never a new rest or a claim.
  - *Held by a constraint (HM-44)*: when the props are set up, a prop with
    a constraint (`phys_genericconstraint`, `phys_hinge`,
    `phys_ballsocket`, `phys_lengthconstraint` and the like) whose place is
    in its box, or within 2 units of it, is tied (`tied=` in `WINFO`; the
    count in `WPROPS`). `a2_pistol`'s nailed boards hang this way, board to
    wall and nail to board, and freezing a nail for a few seconds and
    letting it go broke two of eight board groups in a plain game. Their
    `OnBreak` outputs then drop or break the board, in that game only. While any of its constraints is
    left, a tied prop is never frozen, placed, put back or parked by the
    addon: the host doesn't report it moving (it only sways), a client
    neither freezes nor claims it when it moves (only a hold, pull or catch
    takes it), a host's rest or a park within 4 units and 10 degrees of
    where it hangs is only noted, and `hlamp_wobs` leaves its place out, so
    the desync repair doesn't park it. A host's rest further off (the
    host's board fell) is set as usual, and (HM-63) a client breaks the
    copy's constraints first (`Break`, which runs their own wiring), so it
    doesn't hang on in that game. Once its constraints are gone it is an
    ordinary prop.
  - *A tied prop's swing is the host's (HM-74)*: `a2_pistol`'s hazmat
    crate lid, on a hinge, swung open in a client's game only, shoved by
    an enemy's puppet. A tied prop that moves and settles more than 4 units
    or 10 degrees from its rest is a swing (along its constraints, so
    setting a copy there holds): the host reports it as its rest
    (`WREST ... tied=1`), and a client sets its tied copy there with motion
    on (`hlamp_wown ... tied`). A client's swing by its own player (held,
    hit or thrown lately, or our player's body within reach with no enemy's
    puppet touching it) is asked of the host (`WSWING`), which sets its own
    there; any other swing is set back at the host's rest once it settles
    (at most 3 times a rest; after that the desync repair's `hlamp_wpark
    ... tied` does it).
  - *Taking a prop*: `item_pickup` (the nearest listed entity of that class
    to a hand or the eyes; `WHOLD` names the hand), `physgun_pickup`,
    `grabbity_glove_pull` and `grabbity_glove_catch` make it ours at once:
    a frozen copy is let go with the velocity the owner last had (at most
    2,000 units a second). `item_released` lets go of it.
  - *Breaking*: the host's `break_prop` on a listed prop becomes `WEVENT
    out=OnBreak` (the prop's state gets broken); a game given that state
    breaks its own copy (`Break`: the pieces are each game's own). A client's
    break by its player is a removal request; the host's game breaks its
    copy (`Break`, removed if it doesn't break), and `hlamp_wdo <id> damage`
    that takes a prop's health to 0 breaks it too.
- **Puzzles (HM-33).** Set up when the addon becomes ready (`WPUZZLES`),
  and (HM-47) one given its id later, such as a crank wheel a template
  makes after the list, as it gets it (`WLATE`; doors, buttons and
  triggers too); the evidence and what is shared how are in
  `docs/research/puzzles-and-physics.md` ("As built (HM-33)"). Each puzzle
  is STATE, never an event: solved (flag 16), a wire path powered (flag
  64), a handle's turn (`count`, thousandths). The addon keeps each
  puzzle's own state from its outputs (`OnHackSuccess` of a holo hacking
  plug, `OnCompleted` of the Combine console, `OnPowerOn`/`OnPowerOff` of a
  wire path, `OnCompletionA` of a `prop_animinteractable`) and a handle's
  turn from its cycle (every look; the cycle reads 0 at the very end). A
  change it didn't replay is reported (`WEVENT`, `WPROG`), `by=player` when
  the output names the player or the player is close (192 units; 2,048 for
  a wire path, which can run far from the junction turned). `hlamp_wset`
  applies the host's state only where this game's puzzle differs, then
  fires the puzzle's own output once (a handle is turned with
  `SetCompletionValue` and its `Position` output), so duplicates, late
  copies, repairs and snapshots fire nothing twice, and a puzzle our player
  already solved is left alone. A client keeps a turn its player made
  (up to 3 s) until the host's state reaches it, since the host's game
  turns there in steps that must not turn the client's back. A hacking plug whose solve was replayed
  (in a client, or on the host for a client's solve) has its trigger
  (`<plug>_trigger`) disabled and removed, so it can't be hacked again. A
  plug within 256 units of a crafting station is per player: not hooked.
- **The desync repair (HM-40).** When the host's digest comes (every 2 s),
  a client's app asks `hlamp_wobs`: the addon reads every shared entity
  back from the game and prints the ones whose look changed, and reports
  entities of a shared class the game made by itself. The app compares the
  looks with the host's state (`app/src/desync.rs`) and has what differs
  put back: `hlamp_wset ... force` (which now also removes an entity the
  host has gone that this game kept), `hlamp_wpark` for a prop off its
  rest, `hlamp_wrevive` then `hlamp_wset` for an entity this game lost (the
  addon keeps each entity's model and name from load for this), and
  `hlamp_wkill` for an enemy or physics object a script made here. A door
  still on its way is looked at again 0.8 s later.
- **Flags** in `hlamp_wset` and `WINFO` are the session's
  (`hlamp_net::world::flags`, `WF_*` in the script; a test keeps them equal):
  1 removed, 2 open, 4 locked, 8 fired, 16 solved, 32 broken, 64 on, 128
  moving.

## The measuring script (`hlamp_bench.lua`)

Not part of normal play: `hlamp-bench` (HM-12) starts it with
`ent_create logic_script {targetname hlamp_bench vscripts hlamp_bench}` to
measure the console. It still tags its lines with protocol 1 (it has its own `PROTOCOL`, apart
from the addon's, as `hlamp-bench` doesn't check versions). It prints
`HLAMP 1 BREADY` and registers `hlamp_b_*`
commands: `hlamp_b <seq>` (count one command), `hlamp_b_poses` and
`hlamp_b_packed` (count pose numbers sent as separate arguments or packed with
commas in one), `hlamp_b_len` and `hlamp_b_args` (report how much of a long
line or how many arguments arrived), `hlamp_b_print` (print numbered `TICK`
lines from a think function), `hlamp_b_spawn` and `hlamp_b_move` (spawn props
and move them), `hlamp_b_reset` and `hlamp_b_report` (zero and print the
counters as a `BENCH` line). The results are in
`docs/research/hla-modding.md`, "Console throughput".

## The enemy research probe (`hlamp_enemies.lua`)

Not part of normal play: the HM-27 research runs (`docs/research/enemies.md`,
steps in `docs/research/enemies-runs/`) start it with cheats on and
`ent_create logic_script {targetname hlamp_enemies vscripts hlamp_enemies}`
from an `entdump` script. It precaches the headcrab, zombie and Combine
soldier, prints `HLAMP 1 HLEHELLO` and registers `hle_*` commands: listing the
script API (`hle_api`, `hle_methods`, `hle_sig`), spawning and moving
entities (`hle_spawn`, `hle_spawnabs`, `hle_move`, `hle_go`, `hle_fire`,
`hle_throw`), reading them (`hle_info`, `hle_try`, `hle_graph`, `hle_att`,
`hle_watch` with `hle_watchgraph`, `hle_class`, `hle_near`, `hle_floor`,
`hle_scan`), copying one enemy onto another as a client would
(`hle_mirror`, `hle_puppetseq`, `hle_steer`, printing `HLEMIR` and
`HLESTEERST` once a second; HM-52: `hle_puppetanim` plays named animations
the way HM-32's puppets do), watching damage and deaths (`hle_damage`,
`hle_outputs`, `hle_events`), and (HM-52) looks: `hle_look`, `hle_lookall`
and `hle_parentof` read an entity's look and its children, `hle_lookcopy`
and `hle_kidcopy` copy them onto another entity, `hle_masktest` and
`hle_maskbits` show how a mesh group mask can be set, `hle_anim` prints the
sequence, cycle and eye point; and (HM-55) scripted sequences: `hle_alias`
names the nearest entity of a class to a point, `hle_ssall` lists every
`scripted_sequence` and reports its outputs (`HLESS`), `hle_npcs` lists the
zombies and headcrabs with their eye points and a few animgraph parameters;
and (HM-65) `hle_flex` reads or sets a flex controller's weight and
`hle_hash` sets a material group hash and reads it back. Its lines are tagged `HLAMP 1 HLE<kind>`.

## The puzzle and physics research probe (`hlamp_puzzles.lua`)

Not part of normal play: the HM-28 research runs
(`docs/research/puzzles-and-physics.md`, steps in
`docs/research/puzzles-runs/`) start it next to the enemy probe with
`ent_create logic_script {targetname hlamp_puzzles vscripts hlamp_puzzles}`.
It prints `HLAMP 1 HLPHELLO` and registers `hlp_*` commands: reporting an
entity's or a whole class's outputs (`hlp_hook`, printing `HLPOUT`) and
pickup, glove, break and save events (`hlp_events`, `HLPEVENT`), firing an
output as the game would (`hlp_fireout`), reading physics state once or
several times a second (`hlp_phys`, `hlp_track`, `hlp_moving`), spawning,
placing and throwing props (`hlp_spawnprop`, `hlp_set`, `hlp_vel`), moving a
prop along a line with `SetAbsOrigin` every frame (`hlp_sweep`), timing
reads and moves of many props (`hlp_bench`, `HLPBENCHSTART`/`END`) and
listing global functions (`hlp_globals`). Its lines are tagged
`HLAMP 1 HLP<kind>`.

## License

MIT, keeping KCOM's credit: see `LICENSE.md` at the repo root. No game files
are copied into this folder.
