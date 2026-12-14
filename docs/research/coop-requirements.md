# What co-op needs to replicate

This page is the requirements list of project P-7
([P-7.md](../projects/P-7.md)): every entity class, system, enemy and
one-off scripted event in Half-Life: Alyx's campaign, in the order a player
meets them, with what co-op has to do about each. It says what needs
replicating, not what the mod gets wrong today; only the *Built* line of
each entry looks at today's mod.

The page grows in three batches, matching P-2's milestones: chapters 1 to 3,
4 to 6, and 7 to 11. Each thing is researched fully where it first appears;
a later batch adds only what is new or used in a new way, to the earlier
entry, never rewriting it. Per-map detail (each chapter's starts, level
changes and routes) stays in [campaign.md](campaign.md), and the findings of
[enemies.md](enemies.md) and [puzzles-and-physics.md](puzzles-and-physics.md)
are cited here, not repeated.

## How to check it is complete

"Every class" is a finite list that a tool checks. `tools/inventory.py`
([Map tools](../systems/map-tools.md)) reads every campaign map, templates
included, and lists every entity class with its count per map, the map and
chapter it first appears in, and its kind. Its `--check` mode names every
class first seen in a chapter range that this page has no entry for:

```
python tools/inventory.py "<game>/game/hlvr/maps" --check docs/research/coop-requirements.md --chapters 1-3
python tools/inventory.py "<game>/game/hlvr/maps" --classes --chapters 1-3 --new
python tools/inventory.py "<game>/game/hlvr/maps" --chapters 1-3
```

The first prints `MISSING <class> <kind> first=<map>` for each class with no
entry and exits 1 if there is any; the second lists the batch's new classes
with their kind and counts; the third prints each map's classes and its
one-off scripted entities (`SCRIPTED` lines: named trains, movers, scenes,
scripted sequences, actors, timers, timed relays and animated props), the
list the per-map research works through. `<game>` is the Half-Life: Alyx
install folder; with no folder the tool uses Steam's usual one.

**What counts as an entry:** a heading that starts with the class in
backticks (several classes may share one heading, for example
`` #### `prop_physics`, `prop_physics_override` ``), or a list item that
starts with it. So each placeholder below already counts, and a ticket that
replaces a placeholder with a full entry keeps the check passing. A class
moved to the "Nothing to replicate" list counts too. The check passes once
every class in the batch has one, and every ticket that edits this page
keeps it passing.

## The entry shape

One entry per class or system, grouped by kind, each with the same labelled
lines:

- **First in:** the map (and chapter) it first appears in, and where else it
  is used in a new way.
- **State:** what a player can see or that changes play: place, animation,
  open or shut, health, who holds it.
- **Changed by:** what changes that state: a player's hands, AI, map logic
  and outputs, physics, time.
- **Alone:** whether two games given the same start and inputs stay the
  same on their own, with the evidence (a chapter run's whole-world compare,
  map data, the game's files).
- **Need:** one of the values below.
- **Built:** built, partly built or not built in today's mod, citing the
  code or tickets (filled in by the batch's marking ticket).

Design questions are marked **Question:** where they first come up and
gathered at the end of each batch's section, with the checks only a person
(a VR player) can do.

### What each Need means

- **Shared, host decides:** one state for everyone. By the rules in
  [Shared world](../systems/shared-world.md) ("Changes: who may cause
  what"), the host's game runs it and its state goes to everyone; a
  client's game puts its own copy back to the host's state (local drift).
- **Shared, a player causes it:** one state for everyone, but a client's
  own player can change it (a press, a grab, a shot, a throw). The client's
  change goes to the host as a request, the host checks it (the entity, the
  action fitting its class, the player in reach) and does it, and the
  result goes to everyone.
- **Each game alone:** each game runs it for itself and nothing is sent,
  because it never changes play or every game gets the same result on its
  own (fog, a soundscape, a light, a load-time relay).
- **Per player:** belongs to one player by nature: their own hands, body,
  resin, view, the screen fade or vignette in their own headset.
- **Needs a decision:** none of these fits on its own, and the user decides
  (two players and Jeff, a wheel both grab, which player an enemy hunts).

## Chapters 1 to 3

Chapters 1 (Entanglement), 2 (The Quarantine Zone) and 3 (Is or Will Be):
`a1_intro_world` to `a2_train_yard`, eight maps. The inventory finds 201
classes first seen here. Each kind below lists its classes as placeholders
(the class and the map it first appears in); the ticket named in the heading
turns them into entries.

### Enemies and NPCs (HM-276, HM-277: enemies)

Enemies, the AI around them (relationships, makers, targets, nodes and nav
markup) and the armor and items enemies carry. HM-276 and HM-277 research
how each senses, targets, moves, attacks, takes damage and dies, and how the
maps script it.

- `ai_relationship` (a1_intro_world)
- `func_hlvr_nav_markup` (a1_intro_world)
- `info_node_air` (a1_intro_world)
- `info_node_air_hint` (a1_intro_world)
- `ai_attached_item_manager` (a2_quarantine_entrance)
- `func_nav_blocker` (a2_quarantine_entrance)
- `npc_barnacle` (a2_quarantine_entrance)
- `func_nav_markup` (a2_pistol)
- `info_node_hint` (a2_pistol)
- `npc_bullseye` (a2_pistol)
- `npc_enemyfinder` (a2_pistol)
- `npc_headcrab` (a2_pistol)
- `npc_template_maker` (a2_pistol)
- `npc_zombie` (a2_pistol)
- `ai_goal_actbusy` (a2_hideout)
- `info_hint` (a2_hideout)
- `info_node` (a2_headcrabs_tunnel)
- `npc_headcrab_armored` (a2_headcrabs_tunnel)
- `npc_headcrab_black` (a2_headcrabs_tunnel)
- `npc_headcrab_fast` (a2_headcrabs_tunnel)
- `npc_manhack` (a2_drainage)
- `ai_markup_hlvr` (a2_train_yard)
- `npc_combine_s` (a2_train_yard)

### NPCs that aren't enemies (HM-278)

- `npc_vr_citizen_female` (a1_intro_world)
- `npc_vr_citizen_male` (a1_intro_world)

### Things a player touches (HM-273)

Props, doors, handles and wheels, buttons, items and weapons, puzzles, the
constraints that hold touched things, and breakables.

- `func_combine_barrier` (a1_intro_world)
- `func_dry_erase_board` (a1_intro_world)
- `func_physbox` (a1_intro_world)
- `func_physical_button` (a1_intro_world)
- `phys_hinge_local` (a1_intro_world)
- `phys_slideconstraint` (a1_intro_world)
- `point_grabbable` (a1_intro_world)
- `prop_animinteractable` (a1_intro_world)
- `prop_door_rotating_physics` (a1_intro_world)
- `prop_dry_erase_marker` (a1_intro_world)
- `prop_handpose` (a1_intro_world)
- `prop_physics` (a1_intro_world)
- `prop_physics_override` (a1_intro_world)
- `prop_ragdoll` (a1_intro_world)
- `hlvr_weapon_energygun` (a1_intro_world_2)
- `item_hlvr_clip_energygun` (a1_intro_world_2)
- `item_hlvr_grenade_frag` (a1_intro_world_2)
- `item_hlvr_weapon_energygun` (a1_intro_world_2)
- `phys_ballsocket` (a1_intro_world_2)
- `phys_constraint` (a1_intro_world_2)
- `phys_hinge` (a1_intro_world_2)
- `phys_ragdollconstraint` (a1_intro_world_2)
- `prop_russell_headset` (a1_intro_world_2)
- `func_breakable` (a2_quarantine_entrance)
- `info_hlvr_holo_hacking_plug` (a2_quarantine_entrance)
- `info_hlvr_holo_hacking_spawn_target` (a2_quarantine_entrance)
- `info_hlvr_toner_junction` (a2_quarantine_entrance)
- `info_hlvr_toner_path` (a2_quarantine_entrance)
- `info_hlvr_toner_path_node` (a2_quarantine_entrance)
- `info_hlvr_toner_port` (a2_quarantine_entrance)
- `item_combine_console` (a2_quarantine_entrance)
- `item_healthcharger` (a2_quarantine_entrance)
- `item_hlvr_crafting_currency_small` (a2_quarantine_entrance)
- `item_hlvr_prop_battery` (a2_quarantine_entrance)
- `phys_spring` (a2_quarantine_entrance)
- `xen_foliage` (a2_quarantine_entrance)
- `func_shatterglass` (a2_pistol)
- `item_healthvial` (a2_pistol)
- `item_hlvr_health_station_vial` (a2_pistol)
- `item_item_crate` (a2_pistol)
- `phys_genericconstraint` (a2_pistol)
- `prop_hlvr_crafting_station` (a2_pistol)
- `func_door_rotating` (a2_hideout)
- `item_hlvr_headcrab_gland` (a2_hideout)
- `item_hlvr_prop_discovery` (a2_hideout)
- `phys_lengthconstraint` (a2_hideout)
- `prop_welded_physics_target` (a2_hideout)
- `prop_welded_physics_to_target` (a2_hideout)
- `info_constraint_anchor` (a2_headcrabs_tunnel)
- `item_hlvr_clip_shotgun_multiple` (a2_headcrabs_tunnel)
- `item_hlvr_clip_shotgun_single` (a2_headcrabs_tunnel)
- `item_hlvr_prop_flashlight` (a2_headcrabs_tunnel)
- `item_hlvr_weapon_shotgun` (a2_headcrabs_tunnel)
- `item_combine_tank_locker` (a2_train_yard)
- `item_hlvr_combine_console_tank` (a2_train_yard)

### Map logic and scripted machinery (HM-274)

Relays, timers, counters, branches, templates, trains and paths, movers,
choreographed scenes, scripted sequences, furniture and actors, and the
animated props the logic drives. Each map's one-off scripted entities are
in the inventory's `SCRIPTED` lines.

- `env_physexplosion` (a1_intro_world)
- `func_brush` (a1_intro_world)
- `func_movelinear` (a1_intro_world)
- `func_rotating` (a1_intro_world)
- `func_tracktrain` (a1_intro_world)
- `generic_actor` (a1_intro_world)
- `ghost_speaker` (a1_intro_world)
- `info_target` (a1_intro_world)
- `logic_auto` (a1_intro_world)
- `logic_branch` (a1_intro_world)
- `logic_case` (a1_intro_world)
- `logic_choreographed_scene` (a1_intro_world)
- `logic_collision_pair` (a1_intro_world)
- `logic_compare` (a1_intro_world)
- `logic_gameevent_listener` (a1_intro_world)
- `logic_relay` (a1_intro_world)
- `logic_timer` (a1_intro_world)
- `math_counter` (a1_intro_world)
- `npc_furniture` (a1_intro_world)
- `path_corner` (a1_intro_world)
- `point_aimat` (a1_intro_world)
- `point_template` (a1_intro_world)
- `prop_dynamic` (a1_intro_world)
- `prop_dynamic_override` (a1_intro_world)
- `scripted_sequence` (a1_intro_world)
- `worldspawn` (a1_intro_world)
- `logic_branch_listener` (a1_intro_world_2)
- `path_track` (a1_intro_world_2)
- `phys_thruster` (a1_intro_world_2)
- `aiscripted_schedule` (a2_pistol)
- `logic_npc_counter_aabb` (a2_pistol)
- `phys_ragdollmagnet` (a2_pistol)

### Sound and effects (HM-274)

Sounds and soundscapes, particles, lights, fog and post-processing, screens
and world text, fades and shakes.

- `env_cubemap_fog` (a1_intro_world)
- `env_fade` (a1_intro_world)
- `env_gradient_fog` (a1_intro_world)
- `env_sky` (a1_intro_world)
- `env_spark` (a1_intro_world)
- `env_spherical_vignette` (a1_intro_world)
- `env_volumetric_fog_controller` (a1_intro_world)
- `env_volumetric_fog_volume` (a1_intro_world)
- `func_monitor` (a1_intro_world)
- `info_dynamic_shadow_hint_box` (a1_intro_world)
- `info_hlvr_offscreen_particle_texture` (a1_intro_world)
- `info_offscreen_movie_texture` (a1_intro_world)
- `info_offscreen_panorama_texture` (a1_intro_world)
- `info_particle_system` (a1_intro_world)
- `info_particle_target` (a1_intro_world)
- `light_environment` (a1_intro_world)
- `light_omni` (a1_intro_world)
- `light_ortho` (a1_intro_world)
- `light_spot` (a1_intro_world)
- `point_camera` (a1_intro_world)
- `point_clientui_world_panel` (a1_intro_world)
- `point_entity_fader` (a1_intro_world)
- `point_render_attr_curve` (a1_intro_world)
- `point_soundevent` (a1_intro_world)
- `post_processing_volume` (a1_intro_world)
- `skybox_reference` (a1_intro_world)
- `snd_event_alignedbox` (a1_intro_world)
- `snd_event_param` (a1_intro_world)
- `snd_event_point` (a1_intro_world)
- `snd_opvar_set_aabb` (a1_intro_world)
- `snd_opvar_set_obb` (a1_intro_world)
- `snd_opvar_set_point` (a1_intro_world)
- `snd_soundscape` (a1_intro_world)
- `snd_stack_save` (a1_intro_world)
- `xen_flora_animatedmover` (a1_intro_world)
- `env_shake` (a1_intro_world_2)
- `env_wind` (a1_intro_world_2)
- `path_particle_rope` (a1_intro_world_2)
- `env_soundscape` (a2_quarantine_entrance)
- `func_precipitation` (a2_quarantine_entrance)
- `info_dynamic_shadow_hint` (a2_pistol)
- `point_worldtext` (a2_pistol)
- `snd_opvar_set` (a2_pistol)
- `hl_vr_texture_based_animatable` (a2_hideout)

### Triggers and player checks (HM-274)

Triggers, filters, teleports and traversal volumes, look and hands-up
listeners, autosaves, landmarks and level changes.

- `filter_activator_class` (a1_intro_world)
- `filter_activator_model` (a1_intro_world)
- `filter_activator_name` (a1_intro_world)
- `filter_damage_type` (a1_intro_world)
- `filter_multi` (a1_intro_world)
- `func_clip_interaction_layer` (a1_intro_world)
- `info_teleport_magnet` (a1_intro_world)
- `logic_autosave` (a1_intro_world)
- `logic_handsup_listener` (a1_intro_world)
- `point_teleport` (a1_intro_world)
- `trigger_look` (a1_intro_world)
- `trigger_multiple` (a1_intro_world)
- `trigger_once` (a1_intro_world)
- `trigger_teleport` (a1_intro_world)
- `trigger_traversal_invalid_spot` (a1_intro_world)
- `trigger_traversal_modifier` (a1_intro_world)
- `trigger_traversal_tp_interrupt` (a1_intro_world)
- `info_landmark` (a1_intro_world_2)
- `trigger_changelevel` (a1_intro_world_2)
- `trigger_detect_bullet_fire` (a1_intro_world_2)
- `trigger_hurt` (a1_intro_world_2)
- `trigger_player_out_of_ammo` (a1_intro_world_2)
- `trigger_push` (a1_intro_world_2)
- `trigger_transition` (a1_intro_world_2)
- `trigger_autosave` (a2_quarantine_entrance)
- `trigger_resource_analyzer` (a2_quarantine_entrance)
- `trigger_lerp_object` (a2_headcrabs_tunnel)
- `trigger_traversal_no_teleport` (a2_headcrabs_tunnel)

### The player's own systems (HM-275)

The classes that set or read the player's own state, and the systems that
aren't one entity: the player's body, health, inventory, resin and ammo,
saves and checkpoints, level changes, Alyx's voice lines and hints.

- `info_hlvr_equip_player` (a1_intro_world)
- `info_player_start` (a1_intro_world)
- `logic_achievement` (a1_intro_world)
- `logic_playerproxy` (a1_intro_world)
- `point_clientcommand` (a1_intro_world)
- `point_hlvr_player_input_modifier` (a1_intro_world)
- `point_instructor_event` (a1_intro_world)
- `haptic_relay` (a1_intro_world_2)
- `hl_vr_accessibility` (a1_intro_world_2)
- `point_training_gravity_gloves` (a1_intro_world_2)
- `point_player_speak` (a2_quarantine_entrance)

### Unsorted (HM-274)

Classes no kind rule knows yet. The ticket that researches one moves it
into its kind (and adds the class to that kind in `tools/inventory.py`).

- `save_photogrammetry_anchor` (a1_intro_world)

## Nothing to replicate

Classes that never change in play and that no player can see change: the
map's editor notes and baked lighting and visibility data. Each game loads
its own copy from the same map.

- `info_notepad`: a note the map's makers left in the editor; no outputs.
- `env_combined_light_probe_volume`: baked lighting data.
- `env_light_probe_volume`: baked lighting data.
- `env_cubemap_box`: a baked reflection.
- `info_visibility_box`: data for the map compiler's visibility; nothing
  in play reads it.
