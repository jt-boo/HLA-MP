# P-2: the table's runs as they were made

history: see docs/systems/bots.md

The dated record of P-2's chapter runs ([its plan](P-2.md)): what each
set of runs behind a row of "The table" found, ticket by ticket. HM-228
moved it out of the plan; this file is not added to.

## The table's runs

Chapter 2's row is HM-87's last set of runs (the 42-step route). The
differences come and go: the first set (the 39-step route) passed plain and
failed both seeds at step 24, "the first train cars" (HM-101); a second set
passed all three; the third failed plain at step 23, "the crafting room"
(HM-103). In each failure the host's props stayed put and the client's
copies moved while zombies there were killing the players, so one pass is
not proof: after HM-101 and HM-103, run the three runs more than once.

The row is now HM-101's set. HM-101 made the client's game claim a copy only
for its player's own input or touch (P-1, physics rule 4) and keep a pile it
can't settle parked until its player touches it; no prop by the first train
cars or in the crafting room differed in any of the three runs, and
`pistol-zombies.route` (players kept by those zombies for 1.5 minutes,
knocked down several times) passed plain and at both seeds, where the old
rule failed it at seed 201. What still differed: hinged props (a hazmat
crate lid, locker doors) 9 to 47 degrees apart, from the 10-degree slack
both games give a tied prop's rest (HM-104), and HM-77's zombie-held bottle
10 degrees apart at the chapter's end (HM-105).

The row is now HM-102's second set. HM-102 added `shoot host|client NAME
[part] [damage]` and a fight for the client's player (`shoot client
4522_npc_zombie_spawning_a head`, the bench zombie by the first train cars):
in all six runs of its two sets, and a replay of seed 201, the zombie died
after 2 head shots with 0 differences at that step. The first set passed
plain and at seed 202 and failed at seed 201 on the fight (the client's
player went down just as the step began and was shot from the checkpoint;
`shoot` now puts the player next to the enemy again before each shot), on
a console relay gone in the client's game (HM-125) and on `room_headcrab`'s
ragdoll (HM-126). The second set failed plain on a board's nails moving in
the client's game from step 30 on (HM-127) and seed 201 on the ragdoll again
(HM-126), and passed seed 202.

The row is now HM-103's set. HM-103 (the crafting room's table pile knocked
in the client's game, plain) needed no change of its own: HM-101's rule
covers it. In the plain run the crafting room's zombie came out and the
client's player went down to it during step 23, as in the failure, and
the step had no difference: the client's game logged its copy's move as
`by=hurt`, froze it and put it back (`by=wait back`). No run of the set,
nor of HM-101's or HM-102's sets, had a difference at step 23 or 24. What
still differed: `room_headcrab`'s ragdoll from the level change into
`a2_hideout` on (plain, HM-126) and the console relay gone in the client's
game (seed 201, HM-125).

The row is now HM-104's second set. HM-104 took the 10-degree slack out
of a tied prop's rest in both games: the host's own sends its settled
pose whenever it isn't exactly its last rest, a client's copy off the
host's rest is set there and put to sleep, and `hlamp_wobs` reports a
settled tied copy's place, so the desync repair compares it. Both seeds
passed with no tied prop apart; `pistol-zombies.route` passed plain and
at both seeds. Plain failed on `a2_pistol`'s padlock, which an enemy's
puppet kept knocking in the client's game until the repair gave up
(HM-128; the slack had hidden it), and on `room_headcrab`'s ragdoll
(HM-126). The first set, before copies were put to sleep, had the
padlock stuck in all three runs, a console relay gone at seed 201
(HM-125) and a prop 229 units apart in the headcrab room at seed 201 (HM-129).

HM-105: an enemy's held prop (HM-77's zombie-held bottle in
`a2_headcrabs_tunnel`) moved with the host's enemy's hand and, in the
client's game, only with the puppet it was handed to, and the chapter run
allowed it 10 units or degrees. Now the host sends its pose as it moves with
the hand (and every second while still), the client's copy in the puppet's
hand plays those samples back, and the run compares it like any other prop,
with no slack of its own. Runs after the change: `chapter2.route` at seed 202
had 0 differences at the chapter's end (it still failed on HM-125's relay and
HM-126's ragdoll), seed 201 passed, and `chapter3.route` plain had no bottle
difference at any step (its other differences are the row's tickets).

HM-107 (chapter 1, P-1 "A tied prop's motion is the host's too"): the host
now sends the motion of a prop held by a constraint while it moves, and
its exact rest when it settles. `a1_intro_world_2`'s carousel, 20 to 130
degrees apart in every `intro-load.route` run before, no longer differed
in its three runs; `pistol-zombies.route` passed plain and at seeds 201 and
202 with no locker door or lid apart.

HM-109: the chapter run gives a tied prop no slack of its own (`TIED_SAME`,
8 units or degrees since HM-44, is gone; HM-105 had already removed
`CARRIED_SAME`). Once the host's tied prop is at its rest (within 0.1),
the client's copy must be at that rest within 0.1, as HM-104 keeps it in
both games; moving, it is compared as any moving prop (1, or at the
client's playback time). Runs after the change (`intro-load.route`,
`pistol-zombies.route`, `chapter2.route`, plain and both seeds each) found
tied copies left 0.1 to 0.7 off the host's rest (`5823_nail_01` in every
`a2_pistol` run, `a1_intro_world_2`'s pictures and fridge door, a
picture in `a1_intro_world`) and a hazmat lid 2.45 degrees off once
(HM-131), an unnamed prop stuck 4.7 units off in `a1_intro_world_2`
(HM-132) and an unnamed prop 2.5 apart once at seed 201 (HM-133); the
rest were already tickets (HM-108, HM-120, HM-124, HM-128).

HM-108: `a1_intro_world_2`'s van grenade handles (and the grenades) ride
the scanner's animation in the host's game, while each client's copy of a
host spawn stands alone, so the copies stayed where they were made. The
host now sends the motion and rests of a prop its game makes riding
something (P-1, "A prop the host's game makes riding something"), and makes
it a shared prop once let go. `intro-load.route`'s three runs after the
change (plain, seeds 901 and 902) had no grenade handle difference at any
step; each failed only at step 1 on the opening's train (HM-124) and a
strider's flags (HM-120). The client's own grenade copies still make
handles of their own, which the desync repair removes (listed as "made by
the client's game by itself").

Chapter 1's row is HM-86's first set of runs (`hlamp-bot runs --route
crates/bot/routes/chapter1.route --chapter 1 --real-time`), on the route from
`a1_intro_world`'s opening through the `map` load into `a1_intro_world_2` to
the level change into `a2_quarantine_entrance`. All three reached the route's
end; each failed on the same three things: the cola can (step 6 or 7) and the
bread and bottle (step 9) stuck in the client's game, and the TV apartment's
door apart from step 14 to the map's end (steps 14 to 19). `a1_intro_world_2`
had no difference in any run: neither HM-107's carousel nor HM-108's van
grenade handles were found apart (the runs list the two handles as made by
the client's game by itself). A trial run before the set also had the opening's train behind
and a strider's `npc_furniture` flags (HM-120) at step 1.
HM-123 ran the set again after HM-121 and HM-122: all three passed (42 of
42 steps, none differed, nothing stuck). The cola can was HM-121's cause (a
template's `prop_dynamic_override` of a physics model) and went with its
fix; the desync repair remade only a few loose `prop_physics` at the
opening and, under seed 101, the shed's garage door. The opening's train
(HM-124) wasn't behind in this set.

Chapter 3's row is HM-88's first set of runs (`hlamp-bot runs --route
crates/bot/routes/chapter3.route --chapter 3`), on the route from
`a2_headcrabs_tunnel` to the level change into `a3_station_street`. All
three reached the route's end. Every run had the same differences: the
electric door (steps 24 to 27), the levers and the 65 to 67 entities the
client's game lost on the failed level change into `a2_train_yard` (steps
28 to 39), and the console handle (steps 35 to 39). Most of the failure is
HM-115: fix it first, then run the three runs again.
