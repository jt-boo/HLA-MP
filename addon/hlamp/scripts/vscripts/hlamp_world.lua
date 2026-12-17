-- HLA-MP: the shared world, a module of hlamp_main.lua (P-5).
--
-- What it holds: the shared world (protocol 3, HM-29): the flag bits, which
-- classes are shared and what a client's game must not run by itself, the
-- map key tables (S.MAP_KEYS), the world state (S.world, W), giving ids and
-- listing the shared entities (hlamp_wlist, WENT, WLIST), the client's
-- guards and held constraints, and the commands that give ids and start the
-- reports (hlamp_wids, hlamp_wready, hlamp_wid), plus the constants and
-- helpers the later modules share (listed at its end).
--
-- hlamp_main.lua loads it near its end with DoIncludeScript into its own
-- scope, every time hlamp_main starts (docs/research/lua-modules.md), so it
-- sees the same HLAMP table. It can't see hlamp_main.lua's locals: the
-- helpers it uses come through S, below.

local S = HLAMP
local emit = S.emit
local mapName = S.mapName
local wrap = S.wrap
local fmt = S.fmt
local valid = S.valid
local transformOf = S.transformOf

---------------------------------------------------------------------------
-- The shared world (protocol 3, HM-29). The rules are in
-- docs/systems/shared-world.md ("How it works"); the lines and commands are in
-- addon/README.md.
--
-- hlamp_wlist host|client lists the entities HLA-MP shares (WENT lines,
-- then WLIST). The host's addon gives each its id (its place n in the
-- game's walk order) and is ready at once; a client's app matches the list
-- to the host's and gives the ids (hlamp_wids, then hlamp_wready). A client
-- also takes away the authority of shared logic, so the same logic never
-- runs in two games: its changelevel and one-shot triggers are disabled,
-- its autosaves, NPC makers and templates removed (the host's game runs
-- them and the results come as state).
--
-- Once ready the addon reports what happens to listed entities: WGONE (gone
-- from the game), WHP (health), WEVENT (a hooked output), and on the host
-- WMOVE (moving props, 10 a second) and WSPAWN (a shared entity made after
-- the map loaded). Each report is made only when the entity's state differs
-- from the last state the host gave it (`known`), so a state replayed into
-- this game (hlamp_wset, hlamp_wmove) is never reported back, even when its
-- effects come frames later; `replaying` also covers what fires at once.
--
-- Doors, buttons and triggers (HM-30): a door is shared as STATE (WDOOR:
-- open, closed, opening, closing, locked, where it stopped), read from its
-- place every look and applied in a client's game with inputs that give the
-- same result from any start (Open/Close, Lock/Unlock, then the host's
-- angles). A button's press is counted, and each new press of the host's is
-- replayed once. A client's triggers are disabled (rule 4): the addon tests
-- whether its player is inside one and asks the host, whose addon checks
-- that player's avatar is inside and that its own trigger is enabled
-- (TouchTest) before it fires it.
--
-- Each WGONE, WHP and WEVENT says who caused it (HM-41): by=player when this
-- game's own player did (the output's activator, or the attacker, is the
-- player, a hand or weapon of theirs, or an object they hold or threw in
-- the last CAUSE_WINDOW seconds), else by=world. A client's app asks the
-- host only for by=player changes; the rest is local drift, put back to
-- the host's state.

-- Flag bits, the same numbers as hlamp_net::world::flags (a test checks).
local WF_REMOVED = 1
local WF_OPEN = 2
local WF_LOCKED = 4
local WF_FIRED = 8
local WF_SOLVED = 16
local WF_BROKEN = 32
local WF_ON = 64
local WF_MOVING = 128

-- Classes HLA-MP shares (by prefix): props, doors, buttons, breakables,
-- triggers and logic, NPCs and their makers, items, puzzle entities,
-- Combine fences (HM-92), the gravity-glove training (HM-93: its
-- OnComplete, a client's player's doing, goes to the host). Only these are
-- listed and matched (fewer entries, fewer ties).
local SHARED = {
    "prop_physics", "prop_door_rotating", "prop_dynamic", "prop_ragdoll",
    "prop_animinteractable", "prop_hlvr_", "func_door", "func_button",
    "func_physical_button", "func_physbox", "func_breakable",
    "func_shatterglass", "func_tracktrain", "func_movelinear", "func_rotating",
    "trigger_", "logic_", "math_", "npc_", "point_template",
    "env_entity_maker", "item_", "info_hlvr_", "func_combine_barrier",
    "point_training_gravity_gloves",
    "prop_dry_erase_marker", -- HM-358: markers, as props
    -- HM-120: scripted stand-ins (Olga, the van's scanner), shared as a
    -- scene kind (KINDS), as npc_furniture is
    "generic_actor",
    -- HM-361: a grab point that steers a point_aimat (the tripod camera),
    -- shared as a puzzle (hlamp_mechanisms.lua, kind "aim")
    "point_grabbable",
}

-- What a client's game must not run by itself (rule 4): triggers that move
-- the story are disabled, and autosaves, makers and templates are removed.
-- HM-48: trigger_look too (its outputs start scenes, relays and templates;
-- a fired one removes itself, in that game only).
-- HM-368: logic_distance_autosave too (the distillery's saves for Jeff: a
-- battery's OnPlayerUse fires one in the game of the player who takes it).
local CLIENT_DISABLE = {
    trigger_changelevel = true, trigger_once = true, trigger_multiple = true,
    trigger_autosave = true, trigger_look = true,
}
local CLIENT_REMOVE = {
    logic_autosave = true, logic_distance_autosave = true,
    npc_maker = true, npc_template_maker = true,
    point_template = true, env_entity_maker = true,
}

-- HM-63: map logic that picks at random gives a different answer in each
-- game, so only the host's picks (rule 4). By map: `choose`, the random
-- choosers (a logic_case sent PickRandom or PickRandomShuffle, a
-- logic_timer with a random interval, any logic_random_outputs), which a
-- client's game removes at map load; `feed`, `name:Output` of the props a
-- player hits that make one pick (a2_pistol's nailed boards: OnTakeDamage),
-- which a client reports when its player did it, so the host's game picks.
-- What the host's pick changes in shared entities arrives as state.
-- Generated from the maps' entity lumps (HM-355: with their 3D skybox's,
-- whose logic runs in the same game) by
-- `python tools/randomlogic.py "<game>/game/hlvr/maps" --lua`
-- (docs/research/chapter.md, "Random map logic").
local RANDOM_CLASSES = { logic_case = true, logic_timer = true, logic_random_outputs = true }
local RANDOM_LOGIC = {
    a1_intro_world = {
        choose = [[
            case_pick_walker_courtyard case_walkers_groupA case_walkers_groupB case_window_nags
            lcs_metrocop_idle_case logic_case_biker_groupA_spawner logic_case_biker_groupB_spawner
            logic_case_drone_player logic_push_back logic_timer_alley_looker logic_timer_drone_player
            metrocop_vcd_timer timer_alley_scanners timer_nag timer_spawn_pedestrian_courtyard
        ]],
    },
    a1_intro_world_2 = {
        choose = [[
            case_figure_nag case_skybox_heli_flyby2_loop russell_gg_sparks_timer
            russell_out_of_ammo_case timer_get_moving timer_headset_nag timer_headset_nag_end
            timer_rumblers timer_skybox_heli_flyby2_loop traincar_move_timer
        ]],
    },
    a2_drainage = {
        choose = [[
            2678_5756_relay_break_or_fall 2678_5757_relay_break_or_fall 2678_5758_relay_break_or_fall
            2678_5759_relay_break_or_fall 3338_case_out_of_ammo_first 3338_case_spawn_outofammo
            timer_overwatch_vo_1 timer_overwatch_vo_2
        ]],
        feed = [[
            2678_5756_wooden_board:OnTakeDamage 2678_5757_wooden_board:OnTakeDamage
            2678_5758_wooden_board:OnTakeDamage 2678_5759_wooden_board:OnTakeDamage
        ]],
    },
    a2_headcrabs_tunnel = {
        choose = [[
            12712_293_case_zombie_hitting_walls 12712_293_case_zombie_hitting_walls_level_2
            12712_293_timer_zombie_hitting_wall 12712_293_timer_zombie_hitting_wall_level_2
            12712_293_timer_zombie_hitting_wall_level_3 12712_301_case_zombie_hitting_walls
            12712_301_case_zombie_hitting_walls_level_2 12712_301_timer_zombie_hitting_wall
            12712_301_timer_zombie_hitting_wall_level_2 12712_301_timer_zombie_hitting_wall_level_3
            12712_330_case_zombie_hitting_walls 12712_330_case_zombie_hitting_walls_level_2
            12712_330_timer_zombie_hitting_wall 12712_330_timer_zombie_hitting_wall_level_2
            12712_330_timer_zombie_hitting_wall_level_3 12712_case_foreshadow_sounds
            12712_timer_east_zomie_smash_wall 12712_timer_foreshadow_sounds
            12712_timer_west_zomie_smash_wall 13988_relay_break_or_fall 13989_relay_break_or_fall
            13990_relay_break_or_fall 5665_relay_break_or_fall 5666_relay_break_or_fall
            5667_relay_break_or_fall 5668_relay_break_or_fall 9658_case_hc_intro_no_ammo
            case_phys_explosion flashlight_guy_timer relay_darkness_2_wave_1_random_hc timer_outlet
            timer_outlet_2
        ]],
        feed = [[
            13988_wooden_board:OnTakeDamage 13989_wooden_board:OnTakeDamage
            13990_wooden_board:OnTakeDamage 5665_wooden_board:OnTakeDamage
            5666_wooden_board:OnTakeDamage 5667_wooden_board:OnTakeDamage
            5668_wooden_board:OnTakeDamage
        ]],
    },
    a2_hideout = {
        choose = [[
            @case_player_eat_gland case_entrance_nags case_exit_nags case_headcrabs_scream
            case_phys_reactions case_player_hurt timer_cardboard_explosion timer_entrance_nags
            timer_exit_nags timer_sound_overwatch
        ]],
    },
    a2_pistol = {
        choose = [[
            2691_relay_break_or_fall 2692_relay_break_or_fall 2693_relay_break_or_fall
            2695_relay_break_or_fall 5822_relay_break_or_fall 5823_relay_break_or_fall
            5824_relay_break_or_fall 5825_relay_break_or_fall case_out_of_ammo_first
        ]],
        feed = [[
            2691_wooden_board:OnTakeDamage 2692_wooden_board:OnTakeDamage
            2693_wooden_board:OnTakeDamage 2695_wooden_board:OnTakeDamage
            5822_wooden_board:OnTakeDamage 5823_wooden_board:OnTakeDamage
            5824_wooden_board:OnTakeDamage 5825_wooden_board:OnTakeDamage
        ]],
    },
    a2_quarantine_entrance = {
        choose = [[
            case_out_of_ammo_barnacle case_out_of_ammo_barnacles case_out_of_ammo_first timer_outlet
            timer_wire_sparks traincar_move_timer
        ]],
    },
    a2_train_yard = {
        choose = [[
            5325_4205_5031_sparks_timer_1 6589_case_combine_static 6589_timer_combine_static
            6921_case_combine_static 6921_timer_combine_static eli_rescue_nag_case
            timer_bridge_lower_left_combine_move_to_positions train_switch_control_override_nag_case
            trainwreck_shake_timer
        ]],
    },
    a3_c17_processing_plant = {
        choose = [[
            1517_4537_env_spark_timer_1 1517_7724_relay_break_or_fall 1517_7725_relay_break_or_fall
            1517_7726_relay_break_or_fall 1517_7727_relay_break_or_fall 1517_7728_relay_break_or_fall
            1519_12_sgun_zombie_timer_breathing shack_path_8_fx_spark_timer_1
            shack_path_8_fx_spark_timer_2 shack_path_9_fx_spark_timer_1
            shack_path_wire_2_fx_spark_1_timer skybox_sub_disconnect_pre_amble
            skybox_sub_explode_preamble_random supp_snd_hint_far_random supp_snd_hint_far_random_timer
            supp_snd_hint_near_random supp_snd_hint_near_random_timer
        ]],
        feed = [[
            1517_7724_wooden_board:OnTakeDamage 1517_7725_wooden_board:OnTakeDamage
            1517_7726_wooden_board:OnTakeDamage 1517_7727_wooden_board:OnTakeDamage
            1517_7728_wooden_board:OnTakeDamage
        ]],
    },
    a3_distillery = {
        choose = [[
            11479_elevator_sparks_timer 11479_logic_case_elevator_push_triggers
            11479_timer_elevator_phys_props_bounce 11950_elevator_sparks_timer
            11950_logic_case_elevator_push_triggers 11950_timer_elevator_phys_props_bounce
            @flicker_timer_a @lc_hatresponse_helmet @lc_hatresponse_mask @lc_larry_hatresponse_hat
            @logic_case_elevator_physexplosion @timer_bz_hc_prefight_sounds
            @timer_elevator_malfunction_light_spark @timer_elevator_phys_props_physexplosions
            logic_case_elevator_pre_ride_bashing logic_case_flicker out_of_ammo_case_cellar_padlock
            timer_gun_equipped
        ]],
    },
    a3_hotel_interior_rooftop = {
        choose = [[
            1308_3090_relay_break_or_fall 1308_3091_relay_break_or_fall
            2_590_rev_arena_reviver_searching_timer hcr_noammo_pick_random_1 hcr_noammo_pick_random_2
        ]],
        feed = [[
            1308_3090_wooden_board:OnTakeDamage 1308_3091_wooden_board:OnTakeDamage
        ]],
    },
    a3_hotel_lobby_basement = {
        choose = [[
            hint_reviver_1_refire_timer lift_power_hint_timer_1 lift_power_hint_timer_2
            lift_powerdown_reviver_searching_timer power_stake_wire_path_hint_timer timer_outlet
        ]],
    },
    a3_hotel_street = {
        choose = [[
            167_18969_env_spark_timer_1 case_catwalk_nags hose_a_release hose_b_release hose_c_release
            hose_d_release hose_e_release timer_catwalk_nags trap_spark_timer_1_1 trap_spark_timer_1_2
            trap_spark_timer_2_1 trap_spark_timer_2_2
        ]],
    },
    a3_hotel_underground_pit = {
        choose = [[
            2_203_elev_fx_case 2_203_elev_fx_timer_random hose_a_release hose_b_release hose_c_release
            hose_d_release hose_e_release snd_hcr_idle_timer snd_hcr_idle_timer_nearby
        ]],
    },
    a3_station_street = {
        choose = [[
            2_7532_relay_break_or_fall 2_7533_relay_break_or_fall 2_7534_relay_break_or_fall
            2_7535_relay_break_or_fall 2_7536_relay_break_or_fall 2_7784_sparks_timer_1 hose_a_release
            hose_b_release hose_c_release hose_d_release hose_e_release timer_wire_sparks_hallway
        ]],
        feed = [[
            2_7532_wooden_board:OnTakeDamage 2_7533_wooden_board:OnTakeDamage
            2_7534_wooden_board:OnTakeDamage 2_7535_wooden_board:OnTakeDamage
            2_7536_wooden_board:OnTakeDamage
        ]],
    },
    a4_c17_parking_garage = {
        choose = [[
            14675_1406_timer_electrical_sparks 18918_3178_10_relay_break_or_fall
            18918_3178_11_relay_break_or_fall 18918_3178_5_relay_break_or_fall
            18918_3178_6_relay_break_or_fall 18918_3178_8_relay_break_or_fall
            18918_3178_9_relay_break_or_fall 19130_10_case_dust 19130_10_timer_dust 19130_11_case_dust
            19130_11_timer_dust 19130_12_case_dust 19130_12_timer_dust 19130_13_case_dust
            19130_13_timer_dust 19130_14_case_dust 19130_14_timer_dust 19130_15_case_dust
            19130_15_timer_dust 19130_16_case_dust 19130_16_timer_dust 19130_17_case_dust
            19130_17_timer_dust 19130_18_case_dust 19130_18_timer_dust 19130_19_case_dust
            19130_19_timer_dust 19130_20_case_dust 19130_20_timer_dust 19130_21_case_dust
            19130_21_timer_dust 19130_22_case_dust 19130_22_timer_dust 19130_30_case_dust
            19130_30_timer_dust 19130_31_case_dust 19130_31_timer_dust 19130_32_case_dust
            19130_32_timer_dust 19130_33_case_dust 19130_33_timer_dust 19130_34_case_dust
            19130_34_timer_dust 19130_35_case_dust 19130_35_timer_dust 19130_36_case_dust
            19130_36_timer_dust 19130_37_case_dust 19130_37_timer_dust 19130_38_case_dust
            19130_38_timer_dust 19130_39_case_dust 19130_39_timer_dust 19130_40_case_dust
            19130_40_timer_dust 19130_41_case_dust 19130_41_timer_dust 19130_42_case_dust
            19130_42_timer_dust 19130_44_case_dust 19130_44_timer_dust 19130_45_case_dust
            19130_45_timer_dust 19130_46_case_dust 19130_46_timer_dust 19130_48_case_dust
            19130_48_timer_dust 19130_49_case_dust 19130_49_timer_dust 19130_50_case_dust
            19130_50_timer_dust 19130_51_case_dust 19130_51_timer_dust 19130_54_case_dust
            19130_54_timer_dust 19130_55_case_dust 19130_55_timer_dust 19130_56_case_dust
            19130_56_timer_dust 19130_57_case_dust 19130_57_timer_dust 19130_58_case_dust
            19130_58_timer_dust 19130_59_case_dust 19130_59_timer_dust 19130_5_case_dust
            19130_5_timer_dust 19130_60_case_dust 19130_60_timer_dust 19130_61_case_dust
            19130_61_timer_dust 19130_62_case_dust 19130_62_timer_dust 19130_63_case_dust
            19130_63_timer_dust 19130_64_case_dust 19130_64_timer_dust 19130_65_case_dust
            19130_65_timer_dust 19130_66_case_dust 19130_66_timer_dust 19130_67_case_dust
            19130_67_timer_dust 19130_68_case_dust 19130_68_timer_dust 19130_69_case_dust
            19130_69_timer_dust 19130_6_case_dust 19130_6_timer_dust 19130_70_case_dust
            19130_70_timer_dust 19130_71_case_dust 19130_71_timer_dust 19130_72_case_dust
            19130_72_timer_dust 19130_73_case_dust 19130_73_timer_dust 19130_74_case_dust
            19130_74_timer_dust 19130_75_case_dust 19130_75_timer_dust 19130_76_case_dust
            19130_76_timer_dust 19130_7_case_dust 19130_7_timer_dust 19130_82_case_dust
            19130_82_timer_dust 19130_83_case_dust 19130_83_timer_dust 19130_84_case_dust
            19130_84_timer_dust 19130_85_case_dust 19130_85_timer_dust 19130_86_case_dust
            19130_86_timer_dust 19130_87_case_dust 19130_87_timer_dust 19130_88_case_dust
            19130_88_timer_dust 19130_8_case_dust 19130_8_timer_dust 19130_90_case_dust
            19130_90_timer_dust 19130_91_case_dust 19130_91_timer_dust 19130_92_case_dust
            19130_92_timer_dust 19130_93_case_dust 19130_93_timer_dust 19130_94_case_dust
            19130_94_timer_dust 19130_95_case_dust 19130_95_timer_dust 19130_96_case_dust
            19130_96_timer_dust 19130_9_case_dust 19130_9_timer_dust debris_ufo_beam_case
            debris_ufo_beam_timer snd_music_vault_warp_timer timer_electrical_sparks
            timer_sparks_call_button
        ]],
        feed = [[
            18918_3178_10_wooden_board:OnTakeDamage 18918_3178_11_wooden_board:OnTakeDamage
            18918_3178_5_wooden_board:OnTakeDamage 18918_3178_6_wooden_board:OnTakeDamage
            18918_3178_8_wooden_board:OnTakeDamage 18918_3178_9_wooden_board:OnTakeDamage
        ]],
    },
    a4_c17_tanker_yard = {
        choose = [[
            19_7533_relay_break_or_fall 19_7534_relay_break_or_fall 19_7535_relay_break_or_fall
            19_7536_relay_break_or_fall 19_7557_relay_break_or_fall 3_8731_514_relay_break_or_fall
            3_8731_515_relay_break_or_fall 3_8731_516_relay_break_or_fall
            3_8731_517_relay_break_or_fall 3_8731_616_relay_break_or_fall
            3_8731_617_relay_break_or_fall 3_8731_6192_relay_break_or_fall
            3_8731_6193_relay_break_or_fall 3_8731_6194_relay_break_or_fall
            3_8731_6195_relay_break_or_fall 3_8731_6196_relay_break_or_fall
            3_8731_6197_relay_break_or_fall 3_8731_6198_relay_break_or_fall
            3_8731_6199_relay_break_or_fall logic_case_new_bullseye out_of_ammo_case_spitter_building
            timer_news_bullseye
        ]],
        feed = [[
            19_7533_wooden_board:OnTakeDamage 19_7534_wooden_board:OnTakeDamage
            19_7535_wooden_board:OnTakeDamage 19_7536_wooden_board:OnTakeDamage
            19_7557_wooden_board:OnTakeDamage 3_8731_514_wooden_board:OnTakeDamage
            3_8731_515_wooden_board:OnTakeDamage 3_8731_516_wooden_board:OnTakeDamage
            3_8731_517_wooden_board:OnTakeDamage 3_8731_616_wooden_board:OnTakeDamage
            3_8731_617_wooden_board:OnTakeDamage 3_8731_6192_wooden_board:OnTakeDamage
            3_8731_6193_wooden_board:OnTakeDamage 3_8731_6194_wooden_board:OnTakeDamage
            3_8731_6195_wooden_board:OnTakeDamage 3_8731_6196_wooden_board:OnTakeDamage
            3_8731_6197_wooden_board:OnTakeDamage 3_8731_6198_wooden_board:OnTakeDamage
            3_8731_6199_wooden_board:OnTakeDamage
        ]],
    },
    a4_c17_water_tower = {
        choose = [[
            11570_1361_10_relay_break_or_fall 11570_1361_11_relay_break_or_fall
            11570_1361_5_relay_break_or_fall 11570_1361_6_relay_break_or_fall
            11570_1361_8_relay_break_or_fall 11570_1361_9_relay_break_or_fall
            11570_1570_10_relay_break_or_fall 11570_1570_11_relay_break_or_fall
            11570_1570_5_relay_break_or_fall 11570_1570_6_relay_break_or_fall
            11570_1570_8_relay_break_or_fall 11570_1570_9_relay_break_or_fall
            11571_2190_10_relay_break_or_fall 11571_2190_11_relay_break_or_fall
            11571_2190_5_relay_break_or_fall 11571_2190_6_relay_break_or_fall
            11571_2190_8_relay_break_or_fall 11571_2190_9_relay_break_or_fall
            11571_2294_10_relay_break_or_fall 11571_2294_11_relay_break_or_fall
            11571_2294_5_relay_break_or_fall 11571_2294_6_relay_break_or_fall
            11571_2294_8_relay_break_or_fall 11571_2294_9_relay_break_or_fall
            2679_3129_10_relay_break_or_fall 2679_3129_11_relay_break_or_fall
            2679_3129_5_relay_break_or_fall 2679_3129_6_relay_break_or_fall
            2679_3129_8_relay_break_or_fall 2679_3129_9_relay_break_or_fall
            2679_3280_10_relay_break_or_fall 2679_3280_11_relay_break_or_fall
            2679_3280_5_relay_break_or_fall 2679_3280_6_relay_break_or_fall
            2679_3280_8_relay_break_or_fall 2679_3280_9_relay_break_or_fall
            2679_3283_10_relay_break_or_fall 2679_3283_11_relay_break_or_fall
            2679_3283_5_relay_break_or_fall 2679_3283_6_relay_break_or_fall
            2679_3283_8_relay_break_or_fall 2679_3283_9_relay_break_or_fall
            2679_3690_10_relay_break_or_fall 2679_3690_11_relay_break_or_fall
            2679_3690_5_relay_break_or_fall 2679_3690_6_relay_break_or_fall
            2679_3690_8_relay_break_or_fall 2679_3690_9_relay_break_or_fall
            2679_6516_10_relay_break_or_fall 2679_6516_11_relay_break_or_fall
            2679_6516_5_relay_break_or_fall 2679_6516_6_relay_break_or_fall
            2679_6516_8_relay_break_or_fall 2679_6516_9_relay_break_or_fall
            2679_6790_relay_break_or_fall 2679_6791_relay_break_or_fall 2679_6792_relay_break_or_fall
            2679_6793_relay_break_or_fall 2679_6794_relay_break_or_fall 2679_6795_relay_break_or_fall
            out_of_ammo_case out_of_ammo_spitter_chasm_case out_of_ammo_substation_case
        ]],
        feed = [[
            11570_1361_10_wooden_board:OnTakeDamage 11570_1361_11_wooden_board:OnTakeDamage
            11570_1361_5_wooden_board:OnTakeDamage 11570_1361_6_wooden_board:OnTakeDamage
            11570_1361_8_wooden_board:OnTakeDamage 11570_1361_9_wooden_board:OnTakeDamage
            11570_1570_10_wooden_board:OnTakeDamage 11570_1570_11_wooden_board:OnTakeDamage
            11570_1570_5_wooden_board:OnTakeDamage 11570_1570_6_wooden_board:OnTakeDamage
            11570_1570_8_wooden_board:OnTakeDamage 11570_1570_9_wooden_board:OnTakeDamage
            11571_2190_10_wooden_board:OnTakeDamage 11571_2190_11_wooden_board:OnTakeDamage
            11571_2190_5_wooden_board:OnTakeDamage 11571_2190_6_wooden_board:OnTakeDamage
            11571_2190_8_wooden_board:OnTakeDamage 11571_2190_9_wooden_board:OnTakeDamage
            11571_2294_10_wooden_board:OnTakeDamage 11571_2294_11_wooden_board:OnTakeDamage
            11571_2294_5_wooden_board:OnTakeDamage 11571_2294_6_wooden_board:OnTakeDamage
            11571_2294_8_wooden_board:OnTakeDamage 11571_2294_9_wooden_board:OnTakeDamage
            2679_3129_10_wooden_board:OnTakeDamage 2679_3129_11_wooden_board:OnTakeDamage
            2679_3129_5_wooden_board:OnTakeDamage 2679_3129_6_wooden_board:OnTakeDamage
            2679_3129_8_wooden_board:OnTakeDamage 2679_3129_9_wooden_board:OnTakeDamage
            2679_3280_10_wooden_board:OnTakeDamage 2679_3280_11_wooden_board:OnTakeDamage
            2679_3280_5_wooden_board:OnTakeDamage 2679_3280_6_wooden_board:OnTakeDamage
            2679_3280_8_wooden_board:OnTakeDamage 2679_3280_9_wooden_board:OnTakeDamage
            2679_3283_10_wooden_board:OnTakeDamage 2679_3283_11_wooden_board:OnTakeDamage
            2679_3283_5_wooden_board:OnTakeDamage 2679_3283_6_wooden_board:OnTakeDamage
            2679_3283_8_wooden_board:OnTakeDamage 2679_3283_9_wooden_board:OnTakeDamage
            2679_3690_10_wooden_board:OnTakeDamage 2679_3690_11_wooden_board:OnTakeDamage
            2679_3690_5_wooden_board:OnTakeDamage 2679_3690_6_wooden_board:OnTakeDamage
            2679_3690_8_wooden_board:OnTakeDamage 2679_3690_9_wooden_board:OnTakeDamage
            2679_6516_10_wooden_board:OnTakeDamage 2679_6516_11_wooden_board:OnTakeDamage
            2679_6516_5_wooden_board:OnTakeDamage 2679_6516_6_wooden_board:OnTakeDamage
            2679_6516_8_wooden_board:OnTakeDamage 2679_6516_9_wooden_board:OnTakeDamage
            2679_6790_wooden_board:OnTakeDamage 2679_6791_wooden_board:OnTakeDamage
            2679_6792_wooden_board:OnTakeDamage 2679_6793_wooden_board:OnTakeDamage
            2679_6794_wooden_board:OnTakeDamage 2679_6795_wooden_board:OnTakeDamage
        ]],
    },
    a4_c17_zoo = {
        choose = [[
            567_5529_case_combine_static 567_5529_timer_combine_static 589_electrical_box_1_spark_timer
            589_timer_looping_toner_sparks 589_toner_looping_spark_random_pick
            589_vertical_door_flicker_light_off_timer 589_vertical_door_flicker_light_on_timer
            timer_wire_sparks_health_trap
        ]],
    },
    a5_ending = {
        choose = [[
            case_mask_prompt gmancage_energy_case
        ]],
    },
    a5_vault = {
        choose = [[
            firstroom_dust_particle_case firstroom_dust_particle_timer lock1_energysource_case
            lock2_energysource_case stairwell_object_case stairwell_object_timer
            updownapt_evac_exitdoor_creak_timer
        ]],
    },
}

-- The names in a RANDOM_LOGIC list, as a set.
local function wordSet(text)
    local set = {}
    for word in string.gmatch(text or "", "%S+") do
        set[word] = true
    end
    return set
end

-- HM-48: key values VScript can't read, by map. S.MAP_KEYS.looks: each
-- trigger_look by its brush model (many have no name): "model target fov
-- looktime once timeout". A client's trigger_looks are disabled (rule 4);
-- its addon tests its own player's look with these and asks the host's
-- game to fire the trigger (S.lookLook). S.MAP_KEYS.crates: a named
-- item_item_crate's contents, "name itemclass itemcount crateappearance
-- ammobalancing_removable": a crate a client makes for the host's spawn or
-- the desync repair needs them (a crate with no ItemClass deletes itself).
-- HM-72: S.MAP_KEYS.damage: each prop or breakable whose damage or break
-- outputs drive map logic, "name|@x,y,z outputs ownfilter class" (S.guard,
-- S.damageFeeds); S.MAP_KEYS.ties: each constraint whose OnBreak drives
-- map logic, "name class attach1 attach2 axes" (S.holdTies).
-- HM-110: S.MAP_KEYS.triggers: each trigger by its brush model, "model no"
-- when a player never sets it off (its spawnflags or its filter: the host
-- refuses a client's touch of it), or "model act out,input,param,delay ..."
-- for its outputs aimed at !activator (sent to the touching client's game,
-- S.fireFor). HM-366: an act "out,HLAMP_Teleport,<teleport>,delay" is a
-- zombie clip's teleport aimed at !player: the host holds its own and the
-- touching client's game fires its own (S.holdTeleport, hlamp_wact).
-- HM-92: S.MAP_KEYS.fences: each Combine fence (func_combine_barrier; an
-- unnamed one by its place), "name|@x,y,z on|off feed ...", a feed being
-- "source,output,on|off|toggle,delay": VScript can't read whether a fence
-- is on or see its inputs, so each game keeps it from its start and these
-- outputs (S.setupFence).
-- HM-116: S.MAP_KEYS.wires: each named puzzle or button a template makes,
-- "name out,target,input,param,delay ...": a client's copy of the host's
-- one (spawnAs) has none of the map's wiring, so S.fireOut fires these
-- inputs when the addon replays one of its outputs (a crank wheel's
-- Position raising its door).
-- HM-328: S.MAP_KEYS.made: each named physics prop a template makes, "name
-- class": the host never lists one as a map entity (S.madeByTemplate), so
-- one its template made just before the listing still goes out as a spawn.
-- Generated from the maps' entity lumps by
-- `python tools/mapkeys.py "<game>/game/hlvr/maps" --lua`
-- (docs/research/chapter.md, "Looks, crates and the cardboard cage").
S.MAP_KEYS = {
looks = {
    a1_intro_world = [[
            273_3620_pigeons_beer_garden_roof_look_trigger_273_3620_51 273_3620_pigeons_beer_garden_roof_target 0.7 1.5 1 0
            273_3620_trigger_look_pigeon_beer_garden_b_273_3620_42 273_3620_info_target_pigeon_beer_garden 0.2 0 1 0
            4754_trigger_look_metrocop_alley_4754_21 4754_alley_transport_look_target 0.6 0.3 1 0
            greenhouse_door_look_trigger_205_5331 greenhouse_door_target 0.9 0.5 1 5
            look_trigger_start_cyclists_273_3449 look_target_basement_window 0.6 0.5 1 0
            look_trigger_tv_citizen_1198_86 look_target_window 0.9 0.5 1 3
            teleport_tutorial_trigger_205_4564 teleport_tutorial_target 0.9 0.5 1 23
            trigger_look_alley_intro_273_4072_726 @target_look_olga_alley 0.7 0.1 1 0
            trigger_look_at_citizen_alley_lookieloo_205_5773_60 citizen_alley_lookieloo_look_at 0.9 0.1 1 0
            trigger_look_bike_walkoff_205_5773_92 bike_walkoff_look_at 0.9 0.5 1 0
            trigger_look_courtyard_alley_cits_1109_162 target_citizen 0.6 0.3 1 0
            trigger_look_metrocop_alley_594_1025 tgt_look_metrocop_alley 0.6 0.3 1 0
            trigger_look_neighbor_1109_134 @tgt_look_neighbor 0.8 0.8 1 0
            trigger_look_patio_guy_594_1003 tgt_top_of_stairs 0.9 0.3 1 2
        ]],
    a1_intro_world_2 = [[
            russell_ammo_look_trigger_621_2249_450 russell_window_target 0.9 0.5 1 0
            trigger_look_dispenser_621_2249_462 target_gloves 0.9 0.5 1 0
            trigger_look_russell_621_2249_466 target_russell 0.9 0.5 1 0
            trigger_look_van_crash_3616_291 look_target_van_crash 0.9 0.5 1 0
            trigger_see_drone_3616_443 target_drone 0.9 0.5 1 0
            van_start_trigger_11228_292 van_divider_target 0.9 0.5 1 0
        ]],
    a2_drainage = [[
            trigger_look_manhack_5956_11 manhack_start 0.9 0.5 1 0
            trigger_see_hanging_combine_5956_40 target_hanging_combine 0.9 0.5 0 0
        ]],
    a2_headcrabs_tunnel = [[
            12712_look_east_shotgun_zombie_smash_wall_12712_303 12712_target_east_shotgun_zombie_smash_wall 0.9 0.5 1 0
            12712_look_west_shotgun_zombie_smash_wall_12712_295 12712_target_west_shotgun_zombie_smash_wall 0.9 0.5 1 0
            12712_trigger_see_shotgun_zombie_12712_1658 12712_target_shotgun_zombie 0.9 0.5 1 2
            flashlight_comment_trigger_11836 dark_lookat1 0.7 0.5 1 0
            flashlight_comment_trigger_8104 darkcomment4 0.7 0.5 0 0
            flashlight_comment_trigger_9133_30 darkcomment3 0.7 0.5 0 0
            unnamed_11936_17 11936_lookat_headcrab_fight 0.6 0.25 0 0
        ]],
    a2_hideout = [[
            trigger_black_mesa_7840_28 target_see_black_mesa 0.9 0.5 1 0
            trigger_look_at_vortigaunt_2861_1542_813 tgt_lookat_vort 0.75 0.01 1 10
            trigger_mural_far_7840_19 target_see_mural 0.9 0.5 1 0
            trigger_start_barge_viewpuzzle_7566 target_start_barge_viewpuzzle 0.9 0.5 1 0
            trigger_vorts_2_7840_26 target_see_vorts_2 0.9 0.5 1 0
            trigger_vorts_7840_24 target_see_vorts 0.9 0.5 1 0
            unnamed_2673_7 lookat_target 0.35 0.01 1 0
            unnamed_7840_43 target_vort_door 0.9 0.25 1 0
        ]],
    a2_pistol = [[
            look_trigger_for_hc_intro_5751_251 target_look_at_headcrabs 0.9 0.5 1 1.5
            trigger_look_rr_key_4482 tgt_rr_key 0.9 1.5 1 0
            trigger_look_zombie_5956 npc_zombie_spawning_a 0.9 0.35 1 0
            trigger_see_second_headcrab_5751_868 room_headcrab 0.9 0.5 1 0
            unnamed_7943_5 target_upgrade_station 0.9 0.5 0 0
        ]],
    a2_quarantine_entrance = [[
            19551_trigger_look_rafters_rat_1_19551_45 19551_target_rat_rafters_1 0.9 0.2 1 0
            19551_trigger_look_rafters_rat_2_19551_56 19551_target_rat_rafters_2 0.9 0.2 1 0
            19551_trigger_look_rafters_rat_3_19551_61 19551_target_rat_rafters_3 0.9 0.2 1 0
            19551_trigger_look_rafters_rat_4_19551_66 19551_target_rat_rafters_4 0.9 9 1 0
            19551_trigger_rat_barnacle_room_crate_19551_33 19551_target_rat_barnacle_room_crate 0.9 0.1 1 0
            19551_trigger_rat_garbage_animate_19551_24 19551_target_rat_garbage_bag 0.9 0 1 0
            snd_music_gate_intro_trigger_922_180 snd_music_gate_target 0.5 0.01 1 0
            trigger_first_zombie_3950_13 target_zombie_corpse 0.9 0.25 0 0
            trigger_look_conduit_3950_58 target_look_conduit 0.9 0.25 1 0
            trigger_look_health_station_3950_83 health_station 0.9 0.5 1 0
            trigger_look_toilet_3950_76 target_toilet 0.9 0.5 1 0
            trigger_see_console_3950_30 target_gate_console 0.9 0.5 0 0
            trigger_see_gate_3950_64 target_gate 0.9 0.25 1 0
            unnamed_3950_18 target_zombie_corpse_2 0.8 0.5 0 0
        ]],
    a2_train_yard = [[
            Look_target_fence_lower_right_2313 target_fence_lower_right 0.9 0.5 0 0
            eli_pod_look_trigger_5325_4205_3209 eli_pod_target 0.9 0.5 1 2
            look_bridge_trigger_left_2070 target_bridge_look_trigger_left 0.9 0.5 1 0
            mission_fail_look_trigger_5325_6216 mission_fail_look_target 0.9 0.5 1 10
            traincar_01_advisor_look_5325_4205_2175_95 advisor_target 0.9 0.5 1 2
        ]],
    a3_c17_processing_plant = [[
            1517_197_supp_intro_trigger_look_retreat_1517_197_54 1517_197_supp_intro_look_target 0.9 0.3 1 0
            270_trip_trap_trigger_start_270_726 270_trip_trap_trigger_start_look_target 0.8 0.5 1 0
            hardware_zombie_trigger_look_1519_2834 hardware_zombie_target_look 0.85 0.4 1 0
            officer_intro_look_trigger_start_1517_5440_18 officer_intro_look_target_start 0.9 0.2 1 0
            scanner_return_trigger_look_254_16756_4 scanner_return_trigger_look_target 0.75 0.2 1 0
            scanner_return_trigger_start_254_16756_2 scanner_return_trigger_start_target 0.8 0.5 1 0
            sweep_vo_warn_trigger_look_600_4846 sweep_vo_warn_trigger_look_target 0.9 0.5 1 0
        ]],
    a3_distillery = [[
            look_trigger_cheeky_headcrab_escapee_b_11553_3972_37 look_target_cheeky_escape_b 0.3 0 1 0
            look_trigger_headcrab_run_11553_797 look_target_bench_headcrab 0.5 0.1 1 0
            trigger_gross_cough_11578_2635_515 look_target_gross_cough 0.8 1.25 1 0
            trigger_look_larry_cough_5628_1312_146 look_target_larry_cough 0.3 2.5 1 3
            trigger_look_larry_cough_5628_1312_151 look_target_larry_cough 0.3 3 1 0
            trigger_look_larry_talks_5628_1312_135 look_target_larry_talks 0.9 0.25 1 0
            trigger_russell_sees_jeff_01_11578_6913 look_target_russell_sees_jeff_whispered_01 0.8 0.2 1 0
            trigger_russell_sees_jeff_01_11578_6965 look_target_russell_sees_jeff_01 0.8 0.2 1 0
            trigger_russell_sees_jeff_02_11578_6916 look_target_russell_sees_jeff_whispered_02 0.8 0.2 1 0
            trigger_russell_sees_jeff_02_11578_6967 look_target_russell_sees_jeff_02 0.8 0.2 1 0
            unnamed_11553_2988 look_target_vent_crawl 0.7 0.1 1 0
            unnamed_11553_3972_26 look_target_cheeky_escape 0.9 0.1 1 0
            unnamed_11632_2922 11632_look_target_balcony_pigeons 0.9 0.1 1 0
        ]],
    a3_hotel_interior_rooftop = [[
            2_590_rev_arena_intro_look_trigger_2_590_124 2_590_rev_arena_intro_look_target 0.9 0.5 1 0
            bloater_intro_trigger_look_7_13303 bloater_intro_trigger_look_target 0.9 0.6 1 0
            combine_barrier_look_trigger_351_16228 combine_barrier_look_trigger_target 0.9 0.5 1 0
            crabarea_infestcrab_triggers_351_4374 crab_jumpspawn_01_target 0.9 0.5 1 5
            crabarea_infestcrab_triggers_351_4656 raftercrab1_looktrigger_target 0.9 0.5 1 10
            crabarea_infestcrab_triggers_351_5639 doorframecrab1_looktrigger_target 0.9 0.1 1 10
            infest_intro_looktrigger_351_3845 infest_intro_looktrigger_target 0.9 0.5 1 0
            rapidfiregun1_trigger_look_vo_intro_351_16784 rapidfiregun1 0.9 0.5 1 0
            trigger_mattress_man_7_13181 target_mattress_man 0.9 0.4 1 0
            trigger_mattress_man_close_7_13182 target_mattress_man_2 0.9 0.5 1 0
            unnamed_351_1672 blackcrabarea_light2_flicker_target 0.3 0.1 1 0
            vo_player_third_reviver_trigger_2_13000 vo_player_third_reviver_trigger_target 0.9 0.45 1 0
        ]],
    a3_hotel_lobby_basement = [[
            bloater_intro_trigger_look_2_13303 bloater_intro_trigger_look_target 0.9 0.6 1 0
            hint_jump_shaft_417_1794 hint_jump_shaft_target 0.9 0.5 0 0
            lift_powerdown_look_trigger_417_524 lift_powerdown_fx_look_target 0.9 0.25 1 0
            lobby_bar_hc_trigger_look_start_417_425 lobby_bar_hc_look_target 0.9 0.5 1 0
            player_radio_lobby_breaker_trigger_enter_417_1642 player_radio_lobby_breaker_target 0.9 0.35 1 0
            player_radio_lobby_ladder_trigger_look_417_1702 player_radio_lobby_ladder_target 0.8 0.2 1 0
            player_radio_lobby_stairs_trigger_417_1433 player_radio_lobby_enter_hotel_trigger_target 0.9 0.4 1 0
            trigger_mattress_man_2_13181 target_mattress_man 0.9 0.4 1 0
            trigger_mattress_man_close_2_13182 target_mattress_man_2 0.9 0.5 1 0
        ]],
    a3_hotel_street = [[
            167_18697_stairwell_headcrab_trigger_leaper_look_167_18697_3610 167_18697_stairwell_headcrab_trigger_leaper_look_target 0.9 0.1 1 0
            167_mannequin_trigger_react_167_22582 167_mannequin_trigger_react_target 0.9 1.5 1 0
            player_radio_substation_trigger_controls_1065_280 player_radio_substation_trigger_arrive_target 0.75 0.5 1 0
        ]],
    a3_hotel_underground_pit = [[
            bathroom_zombie_trigger_shirtless_1908 hotel_interior_start_ragdoll_bathroom 0.9 0.5 1 0
            player_radio_substation_trigger_controls_1646_280 player_radio_substation_trigger_arrive_target 0.75 0.5 1 0
            player_radio_underground_trigger_see_elevator_2_8793 player_radio_underground_trigger_see_elevator_target 0.85 0.5 1 0
            trigger_end_attract_2_121_23 target_location_hcr 0.7 0.5 1 0
        ]],
    a3_station_street = [[
            gvent_hc_trigger_look_2_3801 gvent_hc_look_target 0.9 0.5 1 0
            hint_mantle_railing_trigger_1_2_14278 hint_mantle_railing_trigger_target_1 0.75 0.1 0 0
            player_radio_look_substation_cables_trigger_891_235 player_radio_look_substation_cables_target 0.9 0.5 1 0
            player_radio_look_substation_trigger_891_232 player_radio_look_substation_target 0.9 0.5 1 0
            player_radio_substation_trigger_controls_3013_280 player_radio_substation_trigger_arrive_target 0.75 0.5 1 0
            player_radio_vault_look_trigger_2_11725 player_radio_vault_look_target 0.85 0.4 1 0
            player_radio_vault_look_trigger_cables_2_14263 player_radio_vault_look_target 0.85 0.4 1 0
        ]],
    a4_c17_parking_garage = [[
            @trigger_see_strider_19205 target_look_see_strider 0.75 0.5 1 2
            trigger_parking_garage_combine_18918_394 target_look_spawn_charger 0.9 0.5 1 4
            unnamed_19266 target_see_apc_gun 0.9 0.5 1 0
        ]],
    a4_c17_tanker_yard = [[
            19_7493_trigger_look_at_antlions_03_19_7493_70 19_7493_target_look_at_antlions_03 0.9 0.5 1 0
            3_8731_856_trigger_look_at_antlions_01_3_8731_856_1283 3_8731_856_target_look_at_antlions_01 0.9 0.5 1 0
            3_8731_856_trigger_look_at_antlions_02_3_8731_856_1280 3_8731_856_target_look_at_antlions_02 0.9 0.5 1 0
            @roof_b_look_trigger_19_6324 roof_look_target 0.9 0.1 1 0
            eavesdrop_start_trigger_3_8731_5938 eavesdrop_look_target 0.5 0.25 1 4
            eavesdrop_start_trigger_b_3_8731_5997 eavesdrop_look_target_b 0.7 0.25 1 0
            roof_look_trigger_19_616 roof_look_target 0.9 0.1 1 0
            rumpel_light_look_trigger_3_8731_950_3604 look_target_rumpel_light 0.85 0.5 1 4
            scientist_start_look_trigger_3_8731_950_704 look_target_rumpel_scene_start 0.5 0.25 1 20
            trigger_cables_fall_3_9306 look_target_cables_fall 0.6 0.1 1 0
        ]],
    a4_c17_water_tower = [[
            trigger_look_vault_falls_11571_900 target_look_vault_falls 0.75 0.5 1 0
        ]],
    a4_c17_zoo = [[
            589_look_trigger_floor_drain_hc_589_13731 589_look_target_floor_drain_hc 0.8 0.2 1 0
            589_look_trigger_floor_drain_hc_589_13732 589_look_target_floor_drain_hc 0.8 0.2 1 0
            look_trigger_tripmine_zombie_567_5975 look_target_tripmine_zombie 0.85 0.1 1 15
            trigger_look_gorilla_1534 target_look_gorilla 0.5 0.5 1 0
            unnamed_14_385 antlion_crawl_target 0.9 0.1 1 1
            unnamed_14_7577 target_aquariumHeadcrab 0.9 1.2 1 0
            unnamed_567_5553_381 567_5553_look_target_exhibit_b_zombie_01 0.9 0.1 1 0
        ]],
    a5_ending = [[
            trigger_look_gman_1902_676 gman_balcony 0.9 0.1 1 0
        ]],
    a5_vault = [[
            corridor2_looktrigger_3340_844 corridor2_boards_trigger_target 0.9 0.5 1 0
            firstcorridor_looktrigger_4055 firstcorridor_trigger_target 0.9 0.2 1 1
            soldiercloset_door_looktrigger_5_3714 soldiercloset_door_looktrigger_target 0.5 0.2 1 0
            soldiers_assemble_looktrigger_3337_1942 soldiers_assemle_trigger_target 0.9 0.5 1 0
            updownapt_evac_start_trigger_3405_1861 updownapt_evac_start_trigger_target 0.5 0.3 1 0
        ]],
},
crates = {
    a2_pistol = [[
            crate_ammo_second_car item_healthvial 1 2 1
        ]],
    a2_train_yard = [[
            track_switch_items item_hlvr_clip_energygun 1 2 0
        ]],
    a3_c17_processing_plant = [[
            porto_items item_hlvr_clip_energygun 1 2 1
            shack_items_inside item_hlvr_clip_energygun 1 2 1
            tunnel_item_1 item_healthvial 1 2 0
            yard_item_bin item_hlvr_clip_energygun 1 2 1
        ]],
    a3_hotel_lobby_basement = [[
            upstairs_breakroom_items item_hlvr_clip_shotgun_single 1 2 1
        ]],
    a3_hotel_underground_pit = [[
            basement_items item_hlvr_clip_energygun 1 2 1
            bhc_room_items item_hlvr_clip_energygun 2 2 1
        ]],
    a3_station_street = [[
            grenade_drop_items item_hlvr_clip_energygun 1 2 1
            keycard_return_supply_crate_1 item_hlvr_clip_energygun 2 2 0
        ]],
    a4_c17_parking_garage = [[
            building_core_items_1 item_hlvr_clip_energygun 1 2 1
        ]],
    a4_c17_tanker_yard = [[
            alley_item_interior_2 item_hlvr_grenade_frag 1 2 1
            rumpel_items_1 item_hlvr_clip_rapidfire 1 2 1
            tanker_yard_arena_items_1 item_hlvr_clip_energygun 2 2 1
            tanker_yard_arena_items_2 item_hlvr_clip_rapidfire 2 2 1
            tanker_yard_items_1 item_hlvr_grenade_frag 1 2 1
            tanker_yard_items_2 item_hlvr_clip_energygun 2 2 1
            waste_ammo_building_items_1 item_hlvr_clip_rapidfire 1 2 1
        ]],
    a4_c17_zoo = [[
            589_storage_toner_items_1 item_hlvr_clip_energygun 2 2 1
            exhibit_c_items_2 item_hlvr_clip_energygun 1 2 1
            exhibit_items_1 item_hlvr_clip_energygun 1 2 1
        ]],
},
damage = {
    a1_intro_world = [[
            1658_132_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            1658_133_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            1658_134_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            1658_135_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            1658_car_bonnet OnTakeDamage 0 prop_dynamic
            1658_car_door_rear_window OnTakeDamage 0 prop_physics
            1658_car_door_right_front_window OnTakeDamage 0 prop_physics
            1658_car_front_grille OnTakeDamage 0 prop_dynamic
            1658_car_headlight_left OnTakeDamage 0 prop_dynamic
            1658_car_headlight_right OnTakeDamage 0 prop_dynamic
            1658_car_right_rear_window OnTakeDamage 0 prop_physics
            1658_car_windscreen OnTakeDamage 0 prop_physics
        ]],
    a1_intro_world_2 = [[
            4962_137_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            4962_138_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            4962_139_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            4962_140_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            4962_car_bonnet OnTakeDamage 0 prop_dynamic
            4962_car_door_left_front_window OnTakeDamage 0 prop_physics
            4962_car_door_rear_window OnTakeDamage 0 prop_physics
            4962_car_front_grille OnTakeDamage 0 prop_dynamic
            4962_car_headlight_left OnTakeDamage 0 prop_dynamic
            4962_car_headlight_right OnTakeDamage 0 prop_dynamic
            4962_car_left_rear_window OnTakeDamage 0 prop_physics
            4962_car_windscreen OnTakeDamage 0 prop_physics
            621_3389_137_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            621_3389_138_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            621_3389_139_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            621_3389_140_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            621_3389_car_bonnet OnTakeDamage 0 prop_dynamic
            621_3389_car_door_rear_window OnTakeDamage 0 prop_physics
            621_3389_car_door_right_front_window OnTakeDamage 0 prop_physics
            621_3389_car_front_grille OnTakeDamage 0 prop_dynamic
            621_3389_car_headlight_left OnTakeDamage 0 prop_dynamic
            621_3389_car_headlight_right OnTakeDamage 0 prop_dynamic
            621_3389_car_right_rear_window OnTakeDamage 0 prop_physics
            621_3389_car_windscreen OnTakeDamage 0 prop_physics
            621_4001_toilet_cistern OnBreak 0 prop_physics
            621_4219_256_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            621_4219_257_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            621_4219_258_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            621_4219_259_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            621_4219_car_bonnet OnTakeDamage 0 prop_dynamic
            621_4219_car_door_left_front_window OnTakeDamage 0 prop_physics
            621_4219_car_door_rear_window OnTakeDamage 0 prop_physics
            621_4219_car_door_right_front_window OnTakeDamage 0 prop_physics
            621_4219_car_front_grille OnTakeDamage 0 prop_dynamic
            621_4219_car_front_grille_frame OnTakeDamage 0 prop_dynamic
            621_4219_car_headlight_left OnTakeDamage 0 prop_dynamic
            621_4219_car_headlight_right OnTakeDamage 0 prop_dynamic
            621_4219_car_left_rear_window OnTakeDamage 0 prop_physics
            621_4219_car_right_rear_window OnTakeDamage 0 prop_physics
            621_4219_car_windscreen OnTakeDamage 0 prop_physics
            621_5007_padlock OnTakeDamage 1 prop_physics
            621_6568_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            621_6569_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            621_6570_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            621_6571_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            @-2153,141,80 OnBreak 0 prop_physics
            car_bonnet OnTakeDamage 0 prop_dynamic
            car_door_left_front_window OnTakeDamage 0 prop_physics
            car_door_rear_window OnTakeDamage 0 prop_physics
            car_door_right_front_window OnTakeDamage 0 prop_physics
            car_front_grille OnTakeDamage 0 prop_dynamic
            car_headlight_left OnTakeDamage 0 prop_dynamic
            car_headlight_right OnTakeDamage 0 prop_dynamic
            car_left_rear_window OnTakeDamage 0 prop_physics
            car_right_rear_window OnTakeDamage 0 prop_physics
            car_windscreen OnTakeDamage 0 prop_physics
        ]],
    a2_drainage = [[
            2678_5756_nail_01 OnBreak 0 prop_physics
            2678_5756_nail_02 OnBreak 0 prop_physics
            2678_5756_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2678_5757_nail_01 OnBreak 0 prop_physics
            2678_5757_nail_02 OnBreak 0 prop_physics
            2678_5757_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2678_5758_nail_01 OnBreak 0 prop_physics
            2678_5758_nail_02 OnBreak 0 prop_physics
            2678_5758_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2678_5759_nail_01 OnBreak 0 prop_physics
            2678_5759_nail_02 OnBreak 0 prop_physics
            2678_5759_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3338_2522_padlock OnTakeDamage 1 prop_physics
            3338_3018_industrial_door_1_padlock OnBreak 1 prop_physics
            3338_motion_disabled_explosive_props OnHealthChanged 0 prop_physics
            3338_rolling_tank OnHealthChanged 0 prop_physics
            @1000,-1881,203 OnHealthChanged 0 prop_physics
            @1004,-1513,114 OnHealthChanged 0 prop_physics
            @1015,-2039,101 OnHealthChanged 0 prop_physics
            @1027,-1814,205 OnHealthChanged 0 prop_physics
            @1033,-2783,62 OnHealthChanged 0 prop_physics
            @1099,-2749,114 OnHealthChanged 0 prop_physics
            @1119,-1734,-32 OnHealthChanged 0 prop_physics
            @1135,-2219,265 OnHealthChanged 0 prop_physics
            @1139,-2850,170 OnHealthChanged 0 prop_physics
            @1141,-2161,264 OnHealthChanged 0 prop_physics
            @1144,-1610,123 OnHealthChanged 0 prop_physics
            @1158,-2385,258 OnHealthChanged 0 prop_physics
            @1174,-2195,264 OnHealthChanged 0 prop_physics
            @1174,-2729,132 OnHealthChanged 0 prop_physics
            @1177,-2105,266 OnHealthChanged 0 prop_physics
            @1177,-2140,275 OnHealthChanged 0 prop_physics
            @1182,-1646,69 OnHealthChanged 0 prop_physics
            @1182,-2167,275 OnHealthChanged 0 prop_physics
            @1187,-2598,178 OnHealthChanged 0 prop_physics
            @1194,-2331,254 OnHealthChanged 0 prop_physics
            @1195,-1607,31 OnHealthChanged 0 prop_physics
            @1195,-2837,74 OnHealthChanged 0 prop_physics
            @1196,-2530,259 OnHealthChanged 0 prop_physics
            @1201,-2449,256 OnHealthChanged 0 prop_physics
            @1252,-1933,32 OnHealthChanged 0 prop_physics
            @1254,-2625,107 OnHealthChanged 0 prop_physics
            @1273,-2578,198 OnHealthChanged 0 prop_physics
            @1293,-2056,116 OnHealthChanged 0 prop_physics
            @1301,-2855,39 OnHealthChanged 0 prop_physics
            @1330,-2758,167 OnHealthChanged 0 prop_physics
            @1341,-1784,194 OnHealthChanged 0 prop_physics
            @1351,-2036,122 OnHealthChanged 0 prop_physics
            @1351,-2815,192 OnHealthChanged 0 prop_physics
            @1370,-2566,221 OnHealthChanged 0 prop_physics
            @1375,-1948,32 OnHealthChanged 0 prop_physics
            @1377,-2557,192 OnHealthChanged 0 prop_physics
            @1390,-2027,78 OnHealthChanged 0 prop_physics
            @1448,-1975,54 OnHealthChanged 0 prop_physics
            @1490,-1974,117 OnHealthChanged 0 prop_physics
            @1497,-1933,98 OnHealthChanged 0 prop_physics
            @238,-1761,-32 OnHealthChanged 0 prop_physics
            @2631,-3795,40 OnHealthChanged 1 func_breakable
            @266,-1578,3 OnHealthChanged 0 prop_physics
            @267,-1546,36 OnHealthChanged 0 prop_physics
            @269,-1675,-32 OnHealthChanged 0 prop_physics
            @2751,-3846,39 OnHealthChanged 1 func_breakable
            @286,-1711,-32 OnHealthChanged 0 prop_physics
            @2944,-4061,21 OnHealthChanged 1 func_breakable
            @358,-1407,54 OnHealthChanged 0 prop_physics
            @362,-1411,6 OnHealthChanged 0 prop_physics
            @375,-1586,202 OnHealthChanged 0 prop_physics
            @388,-1770,0 OnHealthChanged 0 prop_physics
            @432,-1470,200 OnHealthChanged 0 prop_physics
            @440,-1394,-32 OnHealthChanged 0 prop_physics
            @493,-2633,139 OnHealthChanged 0 prop_physics
            @508,-1340,-1 OnHealthChanged 0 prop_physics
            @516,-2603,89 OnHealthChanged 0 prop_physics
            @530,-1343,39 OnHealthChanged 0 prop_physics
            @578,-1857,198 OnHealthChanged 0 prop_physics
            @593,-1829,205 OnHealthChanged 0 prop_physics
            @597,-1860,18 OnHealthChanged 0 prop_physics
            @637,-1792,197 OnHealthChanged 0 prop_physics
            @641,-1820,206 OnHealthChanged 0 prop_physics
            @641,-2664,90 OnHealthChanged 0 prop_physics
            @652,-2750,159 OnHealthChanged 0 prop_physics
            @661,-2867,59 OnHealthChanged 0 prop_physics
            @684,-2936,137 OnHealthChanged 0 prop_physics
            @696,-1902,203 OnHealthChanged 0 prop_physics
            @698,-3038,102 OnHealthChanged 0 prop_physics
            @730,-2964,107 OnHealthChanged 0 prop_physics
            @734,-1895,199 OnHealthChanged 0 prop_physics
            @746,-2676,84 OnHealthChanged 0 prop_physics
            @761,-2533,92 OnHealthChanged 0 prop_physics
            @762,-1986,201 OnHealthChanged 0 prop_physics
            @779,-1959,198 OnHealthChanged 0 prop_physics
            @845,-2935,55 OnHealthChanged 0 prop_physics
            @873,-2117,197 OnHealthChanged 0 prop_physics
            @887,-2037,199 OnHealthChanged 0 prop_physics
            @888,-2845,121 OnHealthChanged 0 prop_physics
            @890,-2029,-32 OnHealthChanged 0 prop_physics
            @895,-1972,-32 OnHealthChanged 0 prop_physics
            @913,-2910,170 OnHealthChanged 0 prop_physics
            @924,-1950,202 OnHealthChanged 0 prop_physics
            @941,-2799,143 OnHealthChanged 0 prop_physics
            @956,-1874,200 OnHealthChanged 0 prop_physics
            @996,-2807,130 OnHealthChanged 0 prop_physics
        ]],
    a2_headcrabs_tunnel = [[
            13988_nail_01 OnBreak 0 prop_physics
            13988_nail_02 OnBreak 0 prop_physics
            13988_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            13989_nail_01 OnBreak 0 prop_physics
            13989_nail_02 OnBreak 0 prop_physics
            13989_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            13990_nail_01 OnBreak 0 prop_physics
            13990_nail_02 OnBreak 0 prop_physics
            13990_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            5665_nail_01 OnBreak 0 prop_physics
            5665_nail_02 OnBreak 0 prop_physics
            5665_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            5666_nail_01 OnBreak 0 prop_physics
            5666_nail_02 OnBreak 0 prop_physics
            5666_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            5667_nail_01 OnBreak 0 prop_physics
            5667_nail_02 OnBreak 0 prop_physics
            5667_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            5668_nail_01 OnBreak 0 prop_physics
            5668_nail_02 OnBreak 0 prop_physics
            5668_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            6391_prop_physics_oildrum OnTakeDamage 0 prop_physics
            8999_2164_industrial_door_1_padlock OnBreak 1 prop_physics
            9658_hcdoor_padlock_1 OnBreak,OnTakeDamage 1 prop_physics
        ]],
    a2_pistol = [[
            2691_nail_01 OnBreak 0 prop_physics
            2691_nail_02 OnBreak 0 prop_physics
            2691_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2692_nail_01 OnBreak 0 prop_physics
            2692_nail_02 OnBreak 0 prop_physics
            2692_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2693_nail_01 OnBreak 0 prop_physics
            2693_nail_02 OnBreak 0 prop_physics
            2693_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2695_nail_01 OnBreak 0 prop_physics
            2695_nail_02 OnBreak 0 prop_physics
            2695_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            5822_nail_01 OnBreak 0 prop_physics
            5822_nail_02 OnBreak 0 prop_physics
            5822_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            5823_nail_01 OnBreak 0 prop_physics
            5823_nail_02 OnBreak 0 prop_physics
            5823_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            5824_nail_01 OnBreak 0 prop_physics
            5824_nail_02 OnBreak 0 prop_physics
            5824_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            5825_nail_01 OnBreak 0 prop_physics
            5825_nail_02 OnBreak 0 prop_physics
            5825_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            6372_padlock OnTakeDamage 1 prop_physics
            9074_rebar OnTakeDamage 0 prop_physics
            9075_rebar OnTakeDamage 0 prop_physics
        ]],
    a2_quarantine_entrance = [[
            18981_padlock OnTakeDamage 1 prop_physics
            18986_padlock OnTakeDamage 1 prop_physics
            18992_hasp OnBreak 0 prop_physics
            19551_glass_rat_trigger OnBreak 0 func_breakable
            19551_rat_barnacle_room_door_detect OnBreak 0 func_breakable
            @-676,1290,89 OnBreak 0 prop_physics
            stairs_drum OnHealthChanged 0 prop_physics
        ]],
    a3_c17_processing_plant = [[
            1517_7273_industrial_door_1_padlock OnBreak 1 prop_physics
            1517_7724_nail_01 OnBreak 0 prop_physics
            1517_7724_nail_02 OnBreak 0 prop_physics
            1517_7724_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            1517_7725_nail_01 OnBreak 0 prop_physics
            1517_7725_nail_02 OnBreak 0 prop_physics
            1517_7725_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            1517_7726_nail_01 OnBreak 0 prop_physics
            1517_7726_nail_02 OnBreak 0 prop_physics
            1517_7726_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            1517_7727_nail_01 OnBreak 0 prop_physics
            1517_7727_nail_02 OnBreak 0 prop_physics
            1517_7727_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            1517_7728_nail_01 OnBreak 0 prop_physics
            1517_7728_nail_02 OnBreak 0 prop_physics
            1517_7728_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            254_15056_car_left_rear_window OnTakeDamage 0 prop_physics
            254_15056_car_right_rear_window OnTakeDamage 0 prop_physics
            254_15056_car_windscreen OnTakeDamage 0 prop_physics
            254_16475_truck_door_left_front_window OnTakeDamage 0 prop_physics
            254_16475_truck_door_rear_window OnTakeDamage 0 prop_physics
            254_16475_truck_door_right_front_window OnTakeDamage 0 prop_physics
            254_16475_truck_left_rear_window OnTakeDamage 0 prop_physics
            254_16475_truck_right_rear_window OnTakeDamage 0 prop_physics
            254_16475_truck_windscreen OnTakeDamage 0 prop_physics
            254_16476_truck_door_left_front_window OnTakeDamage 0 prop_physics
            254_16476_truck_door_rear_window OnTakeDamage 0 prop_physics
            254_16476_truck_door_right_front_window OnTakeDamage 0 prop_physics
            254_16476_truck_left_rear_window OnTakeDamage 0 prop_physics
            254_16476_truck_right_rear_window OnTakeDamage 0 prop_physics
            254_16476_truck_windscreen OnTakeDamage 0 prop_physics
            254_16963_van_bumper OnTakeDamage 0 prop_physics
            254_16963_van_door_left_front_window OnTakeDamage 0 prop_physics
            254_16963_van_door_left_rear_window OnTakeDamage 0 prop_physics
            254_16963_van_door_rear_window OnTakeDamage 0 prop_physics
            254_16963_van_door_right_front_window OnTakeDamage 0 prop_physics
            254_16963_van_door_right_rear_window OnTakeDamage 0 prop_physics
            254_16963_van_front_grille OnTakeDamage 0 prop_dynamic
            254_16963_van_headlight_left OnTakeDamage 0 prop_dynamic
            254_16963_van_headlight_right OnTakeDamage 0 prop_dynamic
            254_16963_van_hood OnTakeDamage 0 prop_dynamic
            254_16963_van_left_front_tyre OnTakeDamage 0 prop_dynamic
            254_16963_van_left_rear_tyre OnTakeDamage 0 prop_dynamic
            254_16963_van_left_rear_window OnTakeDamage 0 prop_physics
            254_16963_van_right_front_tyre OnTakeDamage 0 prop_dynamic
            254_16963_van_right_rear_tyre OnTakeDamage 0 prop_dynamic
            254_16963_van_right_rear_window OnTakeDamage 0 prop_physics
            254_16963_van_windscreen OnTakeDamage 0 prop_physics
            270_2108_padlock OnTakeDamage 1 prop_physics
            270_trip_barrel_1 OnHealthChanged 0 prop_physics
            @116,-3440,304 OnBreak 1 prop_physics
            control_zombie_prop_fake OnBreak 0 prop_dynamic_override
            shed_padlock_name OnBreak 1 prop_physics
        ]],
    a3_distillery = [[
            11478_6250_padlocked_door_padlock OnBreak 1 prop_physics
            5628_6120_padlock OnBreak 1 prop_physics
            rollerdoor_cabinet_bottle OnBreak 0 prop_physics
        ]],
    a3_hotel_interior_rooftop = [[
            129_491_toilet_cistern OnBreak 0 prop_physics
            1308_2982_toilet_cistern OnBreak 0 prop_physics
            1308_3090_nail_01 OnBreak 0 prop_physics
            1308_3090_nail_02 OnBreak 0 prop_physics
            1308_3090_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            1308_3091_nail_01 OnBreak 0 prop_physics
            1308_3091_nail_02 OnBreak 0 prop_physics
            1308_3091_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            1308_3124_toilet_cistern OnBreak 0 prop_physics
            1308_3124_toilet_cistern_lid OnBreak 0 prop_physics
            1308_3124_toilet_handle OnBreak 0 prop_physics
            351_12726_toilet_cistern OnBreak 0 prop_physics
            351_14150_padlock OnTakeDamage 1 prop_physics
            351_3815_toilet_cistern OnBreak 0 prop_physics
            351_3816_toilet_cistern OnBreak 0 prop_physics
            351_3827_toilet_cistern OnBreak 0 prop_physics
            351_3828_toilet_cistern OnBreak 0 prop_physics
            7_5429_toilet_cistern OnBreak 0 prop_physics
            7_7903_toilet_cistern OnBreak 0 prop_physics
            7_7977_toilet_cistern OnBreak 0 prop_physics
            @1248,-1910,408 OnBreak 0 prop_physics
            @1360,-1464,408 OnBreak 0 prop_physics
            @1873,-1398,272 OnBreak 0 prop_physics
            @1991,-1583,272 OnBreak 0 prop_physics
            @2204,-1912,680 OnBreak 0 prop_physics
            @2209,-1912,536 OnBreak 0 prop_physics
            @2256,-2224,832 OnBreak 0 prop_physics
            @2256,-2228,688 OnBreak 0 prop_physics
            @2256,-2236,544 OnBreak 0 prop_physics
            @860,-1832,544 OnBreak 0 prop_physics
            @896,-1584,544 OnBreak 0 prop_physics
        ]],
    a3_hotel_lobby_basement = [[
            2_5429_toilet_cistern OnBreak 0 prop_physics
            2_7903_toilet_cistern OnBreak 0 prop_physics
            2_7977_toilet_cistern OnBreak 0 prop_physics
            @1248,-1910,408 OnBreak 0 prop_physics
            @1873,-1398,272 OnBreak 0 prop_physics
            @1991,-1583,272 OnBreak 0 prop_physics
            hidden_panel_painting_prop OnTakeDamage 0 prop_physics
        ]],
    a3_hotel_street = [[
            167_18697_2226_toilet_cistern OnBreak 0 prop_physics
            167_18697_2396_toilet_cistern OnBreak 0 prop_physics
            167_18697_2599_toilet_cistern OnBreak 0 prop_physics
            3296_64_132_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            3296_64_133_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            3296_64_134_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            3296_64_135_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            3296_64_car_bonnet OnTakeDamage 0 prop_dynamic
            3296_64_car_door_left_front_window OnTakeDamage 0 prop_physics
            3296_64_car_door_rear_window OnTakeDamage 0 prop_physics
            3296_64_car_door_right_front_window OnTakeDamage 0 prop_physics
            3296_64_car_front_grille OnTakeDamage 0 prop_dynamic
            3296_64_car_headlight_left OnTakeDamage 0 prop_dynamic
            3296_64_car_headlight_right OnTakeDamage 0 prop_dynamic
            3296_64_car_left_rear_window OnTakeDamage 0 prop_physics
            3296_64_car_right_rear_window OnTakeDamage 0 prop_physics
            3296_64_car_windscreen OnTakeDamage 0 prop_physics
            3296_65_van_bumper OnTakeDamage 0 prop_physics
            3296_65_van_door_left_front_window OnTakeDamage 0 prop_physics
            3296_65_van_door_left_rear_window OnTakeDamage 0 prop_physics
            3296_65_van_door_right_rear_window OnTakeDamage 0 prop_physics
            3296_65_van_front_grille OnTakeDamage 0 prop_dynamic
            3296_65_van_headlight_left OnTakeDamage 0 prop_dynamic
            3296_65_van_headlight_right OnTakeDamage 0 prop_dynamic
            3296_65_van_hood OnTakeDamage 0 prop_dynamic
            3296_65_van_left_front_tyre OnTakeDamage 0 prop_dynamic
            3296_65_van_left_rear_tyre OnTakeDamage 0 prop_dynamic
            3296_65_van_left_rear_window OnTakeDamage 0 prop_physics
            3296_65_van_right_front_tyre OnTakeDamage 0 prop_dynamic
            3296_65_van_right_rear_tyre OnTakeDamage 0 prop_dynamic
            3296_65_van_right_rear_window OnTakeDamage 0 prop_physics
            3296_65_van_windscreen OnTakeDamage 0 prop_physics
            3296_66_137_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            3296_66_138_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            3296_66_139_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            3296_66_140_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            3296_66_car_bonnet OnTakeDamage 0 prop_dynamic
            3296_66_car_door_left_front_window OnTakeDamage 0 prop_physics
            3296_66_car_door_rear_window OnTakeDamage 0 prop_physics
            3296_66_car_door_right_front_window OnTakeDamage 0 prop_physics
            3296_66_car_front_grille OnTakeDamage 0 prop_dynamic
            3296_66_car_headlight_left OnTakeDamage 0 prop_dynamic
            3296_66_car_headlight_right OnTakeDamage 0 prop_dynamic
            3296_66_car_left_rear_window OnTakeDamage 0 prop_physics
            3296_66_car_right_rear_window OnTakeDamage 0 prop_physics
            3296_66_car_windscreen OnTakeDamage 0 prop_physics
            @1358,893,224 OnBreak 0 prop_physics
            @1677,619,224 OnBreak 0 prop_physics
            @1702,356,224 OnBreak 0 prop_physics
            mannequin_prop OnTakeDamage 0 prop_physics
        ]],
    a3_hotel_underground_pit = [[
            2_7999_dangly_prop_tile_1 OnHealthChanged 0 prop_physics
            2_7999_dangly_prop_tile_2 OnHealthChanged 0 prop_physics
            2_7999_dangly_prop_tile_3 OnHealthChanged 0 prop_physics
            2_7999_dangly_prop_tile_4 OnHealthChanged 0 prop_physics
            2_7999_dangly_ragdoll_jiggery_pokery OnHealthChanged 0 func_breakable
            39_491_toilet_cistern OnBreak 0 prop_physics
            @1360,-1464,408 OnBreak 0 prop_physics
            @2069,-1378,-80 OnBreak 0 prop_physics
            @2090,-1368,-77 OnBreak 0 prop_physics
        ]],
    a3_station_street = [[
            2_7532_nail_01 OnBreak 0 prop_physics
            2_7532_nail_02 OnBreak 0 prop_physics
            2_7532_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2_7533_nail_01 OnBreak 0 prop_physics
            2_7533_nail_02 OnBreak 0 prop_physics
            2_7533_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2_7534_nail_01 OnBreak 0 prop_physics
            2_7534_nail_02 OnBreak 0 prop_physics
            2_7534_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2_7535_nail_01 OnBreak 0 prop_physics
            2_7535_nail_02 OnBreak 0 prop_physics
            2_7535_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2_7536_nail_01 OnBreak 0 prop_physics
            2_7536_nail_02 OnBreak 0 prop_physics
            2_7536_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3226_64_132_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            3226_64_133_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            3226_64_134_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            3226_64_135_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            3226_64_car_bonnet OnTakeDamage 0 prop_dynamic
            3226_64_car_door_left_front_window OnTakeDamage 0 prop_physics
            3226_64_car_door_rear_window OnTakeDamage 0 prop_physics
            3226_64_car_door_right_front_window OnTakeDamage 0 prop_physics
            3226_64_car_front_grille OnTakeDamage 0 prop_dynamic
            3226_64_car_headlight_left OnTakeDamage 0 prop_dynamic
            3226_64_car_headlight_right OnTakeDamage 0 prop_dynamic
            3226_64_car_left_rear_window OnTakeDamage 0 prop_physics
            3226_64_car_right_rear_window OnTakeDamage 0 prop_physics
            3226_64_car_windscreen OnTakeDamage 0 prop_physics
            3226_65_van_bumper OnTakeDamage 0 prop_physics
            3226_65_van_door_left_front_window OnTakeDamage 0 prop_physics
            3226_65_van_door_left_rear_window OnTakeDamage 0 prop_physics
            3226_65_van_door_right_rear_window OnTakeDamage 0 prop_physics
            3226_65_van_front_grille OnTakeDamage 0 prop_dynamic
            3226_65_van_headlight_left OnTakeDamage 0 prop_dynamic
            3226_65_van_headlight_right OnTakeDamage 0 prop_dynamic
            3226_65_van_hood OnTakeDamage 0 prop_dynamic
            3226_65_van_left_front_tyre OnTakeDamage 0 prop_dynamic
            3226_65_van_left_rear_tyre OnTakeDamage 0 prop_dynamic
            3226_65_van_left_rear_window OnTakeDamage 0 prop_physics
            3226_65_van_right_front_tyre OnTakeDamage 0 prop_dynamic
            3226_65_van_right_rear_tyre OnTakeDamage 0 prop_dynamic
            3226_65_van_right_rear_window OnTakeDamage 0 prop_physics
            3226_65_van_windscreen OnTakeDamage 0 prop_physics
            3226_66_137_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            3226_66_138_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            3226_66_139_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            3226_66_140_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            3226_66_car_bonnet OnTakeDamage 0 prop_dynamic
            3226_66_car_door_left_front_window OnTakeDamage 0 prop_physics
            3226_66_car_door_rear_window OnTakeDamage 0 prop_physics
            3226_66_car_door_right_front_window OnTakeDamage 0 prop_physics
            3226_66_car_front_grille OnTakeDamage 0 prop_dynamic
            3226_66_car_headlight_left OnTakeDamage 0 prop_dynamic
            3226_66_car_headlight_right OnTakeDamage 0 prop_dynamic
            3226_66_car_left_rear_window OnTakeDamage 0 prop_physics
            3226_66_car_right_rear_window OnTakeDamage 0 prop_physics
            3226_66_car_windscreen OnTakeDamage 0 prop_physics
            @1093,552,-488 OnBreak 0 prop_physics
            @984,535,-488 OnBreak 0 prop_physics
            padlock OnBreak,OnTakeDamage 1 prop_physics
            vault_view_tile_1 OnTakeDamage 0 prop_physics
        ]],
    a4_c17_parking_garage = [[
            14675_236_car_bonnet OnTakeDamage 0 prop_dynamic
            14675_236_car_front_grille OnTakeDamage 0 prop_dynamic
            14675_236_car_headlight_left OnTakeDamage 0 prop_dynamic
            14675_236_car_headlight_right OnTakeDamage 0 prop_dynamic
            14675_2642_138_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            14675_2642_139_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            14675_2642_car_bonnet OnTakeDamage 0 prop_dynamic
            14675_2642_car_door_left_front_window OnTakeDamage 0 prop_physics
            14675_2642_car_door_rear_window OnTakeDamage 0 prop_physics
            14675_2642_car_door_right_front_window OnTakeDamage 0 prop_physics
            14675_2642_car_front_grille OnTakeDamage 0 prop_dynamic
            14675_2642_car_headlight_left OnTakeDamage 0 prop_dynamic
            14675_2642_car_headlight_right OnTakeDamage 0 prop_dynamic
            14675_2642_car_right_rear_window OnTakeDamage 0 prop_physics
            14675_2642_car_windscreen OnTakeDamage 0 prop_physics
            18915_1154_256_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18915_1154_257_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18915_1154_258_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18915_1154_259_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18915_1154_car_bonnet OnTakeDamage 0 prop_dynamic
            18915_1154_car_door_left_front_window OnTakeDamage 0 prop_physics
            18915_1154_car_door_rear_window OnTakeDamage 0 prop_physics
            18915_1154_car_front_grille OnTakeDamage 0 prop_dynamic
            18915_1154_car_front_grille_frame OnTakeDamage 0 prop_dynamic
            18915_1154_car_headlight_left OnTakeDamage 0 prop_dynamic
            18915_1154_car_headlight_right OnTakeDamage 0 prop_dynamic
            18915_1154_car_left_rear_window OnTakeDamage 0 prop_physics
            18915_1154_car_right_rear_window OnTakeDamage 0 prop_physics
            18915_2842_140_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            18915_2842_car_bonnet OnTakeDamage 0 prop_dynamic
            18915_2842_car_door_rear_window OnTakeDamage 0 prop_physics
            18915_2842_car_front_grille OnTakeDamage 0 prop_dynamic
            18915_2842_car_headlight_left OnTakeDamage 0 prop_dynamic
            18915_2842_car_headlight_right OnTakeDamage 0 prop_dynamic
            18915_2842_car_left_rear_window OnTakeDamage 0 prop_physics
            18915_2842_car_right_rear_window OnTakeDamage 0 prop_physics
            18915_2842_car_windscreen OnTakeDamage 0 prop_physics
            18915_2892_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18915_2893_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1131_van_bumper OnTakeDamage 0 prop_physics
            18918_1131_van_door_left_front_window OnTakeDamage 0 prop_physics
            18918_1131_van_door_left_rear_window OnTakeDamage 0 prop_physics
            18918_1131_van_door_rear_window OnTakeDamage 0 prop_physics
            18918_1131_van_front_grille OnTakeDamage 0 prop_dynamic
            18918_1131_van_headlight_left OnTakeDamage 0 prop_dynamic
            18918_1131_van_headlight_right OnTakeDamage 0 prop_dynamic
            18918_1131_van_hood OnTakeDamage 0 prop_dynamic
            18918_1131_van_left_front_tyre OnTakeDamage 0 prop_dynamic
            18918_1131_van_left_rear_tyre OnTakeDamage 0 prop_dynamic
            18918_1131_van_left_rear_window OnTakeDamage 0 prop_physics
            18918_1131_van_right_front_tyre OnTakeDamage 0 prop_dynamic
            18918_1131_van_right_rear_tyre OnTakeDamage 0 prop_dynamic
            18918_1131_van_right_rear_window OnTakeDamage 0 prop_physics
            18918_1131_van_windscreen OnTakeDamage 0 prop_physics
            18918_1137_137_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            18918_1137_138_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            18918_1137_139_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            18918_1137_140_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            18918_1137_car_bonnet OnTakeDamage 0 prop_dynamic
            18918_1137_car_door_rear_window OnTakeDamage 0 prop_physics
            18918_1137_car_door_right_front_window OnTakeDamage 0 prop_physics
            18918_1137_car_front_grille OnTakeDamage 0 prop_dynamic
            18918_1137_car_headlight_left OnTakeDamage 0 prop_dynamic
            18918_1137_car_headlight_right OnTakeDamage 0 prop_dynamic
            18918_1137_car_left_rear_window OnTakeDamage 0 prop_physics
            18918_1137_car_right_rear_window OnTakeDamage 0 prop_physics
            18918_1137_car_windscreen OnTakeDamage 0 prop_physics
            18918_1139_256_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18918_1139_257_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18918_1139_258_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18918_1139_259_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18918_1139_car_bonnet OnTakeDamage 0 prop_dynamic
            18918_1139_car_door_left_front_window OnTakeDamage 0 prop_physics
            18918_1139_car_front_grille OnTakeDamage 0 prop_dynamic
            18918_1139_car_front_grille_frame OnTakeDamage 0 prop_dynamic
            18918_1139_car_headlight_left OnTakeDamage 0 prop_dynamic
            18918_1139_car_headlight_right OnTakeDamage 0 prop_dynamic
            18918_1139_car_left_rear_window OnTakeDamage 0 prop_physics
            18918_1139_car_right_rear_window OnTakeDamage 0 prop_physics
            18918_1139_car_windscreen OnTakeDamage 0 prop_physics
            18918_1140_132_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1140_133_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1140_134_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1140_135_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1140_car_bonnet OnTakeDamage 0 prop_dynamic
            18918_1140_car_door_rear_window OnTakeDamage 0 prop_physics
            18918_1140_car_door_right_front_window OnTakeDamage 0 prop_physics
            18918_1140_car_front_grille OnTakeDamage 0 prop_dynamic
            18918_1140_car_headlight_left OnTakeDamage 0 prop_dynamic
            18918_1140_car_headlight_right OnTakeDamage 0 prop_dynamic
            18918_1140_car_left_rear_window OnTakeDamage 0 prop_physics
            18918_1140_car_right_rear_window OnTakeDamage 0 prop_physics
            18918_1140_car_windscreen OnTakeDamage 0 prop_physics
            18918_1142_132_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1142_133_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1142_134_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1142_135_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1142_car_bonnet OnTakeDamage 0 prop_dynamic
            18918_1142_car_door_rear_window OnTakeDamage 0 prop_physics
            18918_1142_car_door_right_front_window OnTakeDamage 0 prop_physics
            18918_1142_car_front_grille OnTakeDamage 0 prop_dynamic
            18918_1142_car_headlight_left OnTakeDamage 0 prop_dynamic
            18918_1142_car_headlight_right OnTakeDamage 0 prop_dynamic
            18918_1142_car_left_rear_window OnTakeDamage 0 prop_physics
            18918_1142_car_right_rear_window OnTakeDamage 0 prop_physics
            18918_1142_car_windscreen OnTakeDamage 0 prop_physics
            18918_1150_256_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18918_1150_257_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18918_1150_258_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18918_1150_259_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            18918_1150_car_bonnet OnTakeDamage 0 prop_dynamic
            18918_1150_car_door_left_front_window OnTakeDamage 0 prop_physics
            18918_1150_car_front_grille OnTakeDamage 0 prop_dynamic
            18918_1150_car_front_grille_frame OnTakeDamage 0 prop_dynamic
            18918_1150_car_headlight_left OnTakeDamage 0 prop_dynamic
            18918_1150_car_headlight_right OnTakeDamage 0 prop_dynamic
            18918_1150_car_left_rear_window OnTakeDamage 0 prop_physics
            18918_1150_car_right_rear_window OnTakeDamage 0 prop_physics
            18918_1150_car_windscreen OnTakeDamage 0 prop_physics
            18918_1912_132_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1912_133_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1912_134_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1912_135_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            18918_1912_car_bonnet OnTakeDamage 0 prop_dynamic
            18918_1912_car_door_rear_window OnTakeDamage 0 prop_physics
            18918_1912_car_door_right_front_window OnTakeDamage 0 prop_physics
            18918_1912_car_front_grille OnTakeDamage 0 prop_dynamic
            18918_1912_car_headlight_left OnTakeDamage 0 prop_dynamic
            18918_1912_car_headlight_right OnTakeDamage 0 prop_dynamic
            18918_1912_car_right_rear_window OnTakeDamage 0 prop_physics
            18918_1912_car_windscreen OnTakeDamage 0 prop_physics
            18918_3178_10_nail_01 OnBreak 0 prop_physics
            18918_3178_10_nail_02 OnBreak 0 prop_physics
            18918_3178_10_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            18918_3178_11_nail_01 OnBreak 0 prop_physics
            18918_3178_11_nail_02 OnBreak 0 prop_physics
            18918_3178_11_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            18918_3178_5_nail_01 OnBreak 0 prop_physics
            18918_3178_5_nail_02 OnBreak 0 prop_physics
            18918_3178_5_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            18918_3178_6_nail_01 OnBreak 0 prop_physics
            18918_3178_6_nail_02 OnBreak 0 prop_physics
            18918_3178_6_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            18918_3178_8_nail_01 OnBreak 0 prop_physics
            18918_3178_8_nail_02 OnBreak 0 prop_physics
            18918_3178_8_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            18918_3178_9_nail_01 OnBreak 0 prop_physics
            18918_3178_9_nail_02 OnBreak 0 prop_physics
            18918_3178_9_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            18918_5093_138_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            18918_5093_139_car_sedan_a03_tire OnTakeDamage 0 prop_dynamic
            18918_5093_car_headlight_left OnTakeDamage 0 prop_dynamic
            18918_5093_car_headlight_right OnTakeDamage 0 prop_dynamic
            2843_car_door_rear_window OnTakeDamage 0 prop_physics
            2843_car_right_rear_window OnTakeDamage 0 prop_physics
        ]],
    a4_c17_tanker_yard = [[
            1489_1611_256_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            1489_1611_257_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            1489_1611_258_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            1489_1611_259_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            1489_1611_car_bonnet OnTakeDamage 0 prop_dynamic
            1489_1611_car_door_left_front_window OnTakeDamage 0 prop_physics
            1489_1611_car_front_grille OnTakeDamage 0 prop_dynamic
            1489_1611_car_front_grille_frame OnTakeDamage 0 prop_dynamic
            1489_1611_car_headlight_left OnTakeDamage 0 prop_dynamic
            1489_1611_car_headlight_right OnTakeDamage 0 prop_dynamic
            1489_1611_car_left_rear_window OnTakeDamage 0 prop_physics
            1489_1611_car_right_rear_window OnTakeDamage 0 prop_physics
            1489_1611_car_windscreen OnTakeDamage 0 prop_physics
            19_7533_nail_01 OnBreak 0 prop_physics
            19_7533_nail_02 OnBreak 0 prop_physics
            19_7533_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            19_7534_nail_01 OnBreak 0 prop_physics
            19_7534_nail_02 OnBreak 0 prop_physics
            19_7534_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            19_7535_nail_01 OnBreak 0 prop_physics
            19_7535_nail_02 OnBreak 0 prop_physics
            19_7535_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            19_7536_nail_01 OnBreak 0 prop_physics
            19_7536_nail_02 OnBreak 0 prop_physics
            19_7536_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            19_7557_nail_01 OnBreak 0 prop_physics
            19_7557_nail_02 OnBreak 0 prop_physics
            19_7557_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_5576_133_car_sedan_01_tire OnTakeDamage 0 prop_dynamic
            3_5576_car_bonnet OnTakeDamage 0 prop_dynamic
            3_5576_car_door_left_front_window OnTakeDamage 0 prop_physics
            3_5576_car_door_rear_window OnTakeDamage 0 prop_physics
            3_5576_car_front_grille OnTakeDamage 0 prop_dynamic
            3_5576_car_headlight_left OnTakeDamage 0 prop_dynamic
            3_5576_car_headlight_right OnTakeDamage 0 prop_dynamic
            3_7101_256_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            3_7101_257_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            3_7101_258_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            3_7101_259_car_hatchback_b01_tire OnTakeDamage 0 prop_dynamic
            3_7101_car_bonnet OnTakeDamage 0 prop_dynamic
            3_7101_car_door_left_front_window OnTakeDamage 0 prop_physics
            3_7101_car_door_rear_window OnTakeDamage 0 prop_physics
            3_7101_car_front_grille OnTakeDamage 0 prop_dynamic
            3_7101_car_front_grille_frame OnTakeDamage 0 prop_dynamic
            3_7101_car_headlight_left OnTakeDamage 0 prop_dynamic
            3_7101_car_headlight_right OnTakeDamage 0 prop_dynamic
            3_7101_car_left_rear_window OnTakeDamage 0 prop_physics
            3_7101_car_right_rear_window OnTakeDamage 0 prop_physics
            3_8731_514_nail_01 OnBreak 0 prop_physics
            3_8731_514_nail_02 OnBreak 0 prop_physics
            3_8731_514_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_515_nail_01 OnBreak 0 prop_physics
            3_8731_515_nail_02 OnBreak 0 prop_physics
            3_8731_515_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_516_nail_01 OnBreak 0 prop_physics
            3_8731_516_nail_02 OnBreak 0 prop_physics
            3_8731_516_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_517_nail_01 OnBreak 0 prop_physics
            3_8731_517_nail_02 OnBreak 0 prop_physics
            3_8731_517_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_616_nail_01 OnBreak 0 prop_physics
            3_8731_616_nail_02 OnBreak 0 prop_physics
            3_8731_616_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_617_nail_01 OnBreak 0 prop_physics
            3_8731_617_nail_02 OnBreak 0 prop_physics
            3_8731_617_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_6192_nail_01 OnBreak 0 prop_physics
            3_8731_6192_nail_02 OnBreak 0 prop_physics
            3_8731_6192_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_6193_nail_01 OnBreak 0 prop_physics
            3_8731_6193_nail_02 OnBreak 0 prop_physics
            3_8731_6193_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_6194_nail_01 OnBreak 0 prop_physics
            3_8731_6194_nail_02 OnBreak 0 prop_physics
            3_8731_6194_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_6195_nail_01 OnBreak 0 prop_physics
            3_8731_6195_nail_02 OnBreak 0 prop_physics
            3_8731_6195_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_6196_nail_01 OnBreak 0 prop_physics
            3_8731_6196_nail_02 OnBreak 0 prop_physics
            3_8731_6196_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_6197_nail_01 OnBreak 0 prop_physics
            3_8731_6197_nail_02 OnBreak 0 prop_physics
            3_8731_6197_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_6198_nail_01 OnBreak 0 prop_physics
            3_8731_6198_nail_02 OnBreak 0 prop_physics
            3_8731_6198_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_8731_6199_nail_01 OnBreak 0 prop_physics
            3_8731_6199_nail_02 OnBreak 0 prop_physics
            3_8731_6199_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            3_9146_van_bumper OnTakeDamage 0 prop_physics
            3_9146_van_door_left_front_window OnTakeDamage 0 prop_physics
            3_9146_van_door_left_rear_window OnTakeDamage 0 prop_physics
            3_9146_van_door_rear_window OnTakeDamage 0 prop_physics
            3_9146_van_door_right_front_window OnTakeDamage 0 prop_physics
            3_9146_van_door_right_rear_window OnTakeDamage 0 prop_physics
            3_9146_van_front_grille OnTakeDamage 0 prop_dynamic
            3_9146_van_headlight_left OnTakeDamage 0 prop_dynamic
            3_9146_van_headlight_right OnTakeDamage 0 prop_dynamic
            3_9146_van_hood OnTakeDamage 0 prop_dynamic
            3_9146_van_left_front_tyre OnTakeDamage 0 prop_dynamic
            3_9146_van_left_rear_tyre OnTakeDamage 0 prop_dynamic
            3_9146_van_left_rear_window OnTakeDamage 0 prop_physics
            3_9146_van_right_front_tyre OnTakeDamage 0 prop_dynamic
            3_9146_van_right_rear_tyre OnTakeDamage 0 prop_dynamic
            3_9146_van_right_rear_window OnTakeDamage 0 prop_physics
            3_9146_van_windscreen OnTakeDamage 0 prop_physics
            hatch_breakable OnBreak,OnHealthChanged 0 func_breakable
            prop_phys_zombie_cone OnTakeDamage 0 prop_physics
            scanner_damage_hull OnBreak 0 func_breakable
            tripwire_room_gascan OnBreak 0 prop_physics
            tripwire_room_oildrums OnBreak 0 prop_physics
        ]],
    a4_c17_water_tower = [[
            11570_1361_10_nail_01 OnBreak 0 prop_physics
            11570_1361_10_nail_02 OnBreak 0 prop_physics
            11570_1361_10_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1361_11_nail_01 OnBreak 0 prop_physics
            11570_1361_11_nail_02 OnBreak 0 prop_physics
            11570_1361_11_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1361_5_nail_01 OnBreak 0 prop_physics
            11570_1361_5_nail_02 OnBreak 0 prop_physics
            11570_1361_5_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1361_6_nail_01 OnBreak 0 prop_physics
            11570_1361_6_nail_02 OnBreak 0 prop_physics
            11570_1361_6_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1361_8_nail_01 OnBreak 0 prop_physics
            11570_1361_8_nail_02 OnBreak 0 prop_physics
            11570_1361_8_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1361_9_nail_01 OnBreak 0 prop_physics
            11570_1361_9_nail_02 OnBreak 0 prop_physics
            11570_1361_9_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1570_10_nail_01 OnBreak 0 prop_physics
            11570_1570_10_nail_02 OnBreak 0 prop_physics
            11570_1570_10_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1570_11_nail_01 OnBreak 0 prop_physics
            11570_1570_11_nail_02 OnBreak 0 prop_physics
            11570_1570_11_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1570_5_nail_01 OnBreak 0 prop_physics
            11570_1570_5_nail_02 OnBreak 0 prop_physics
            11570_1570_5_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1570_6_nail_01 OnBreak 0 prop_physics
            11570_1570_6_nail_02 OnBreak 0 prop_physics
            11570_1570_6_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1570_8_nail_01 OnBreak 0 prop_physics
            11570_1570_8_nail_02 OnBreak 0 prop_physics
            11570_1570_8_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11570_1570_9_nail_01 OnBreak 0 prop_physics
            11570_1570_9_nail_02 OnBreak 0 prop_physics
            11570_1570_9_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_1324_van_bumper OnTakeDamage 0 prop_physics
            11571_1324_van_door_left_front_window OnTakeDamage 0 prop_physics
            11571_1324_van_door_left_rear_window OnTakeDamage 0 prop_physics
            11571_1324_van_door_rear_window OnTakeDamage 0 prop_physics
            11571_1324_van_door_right_front_window OnTakeDamage 0 prop_physics
            11571_1324_van_door_right_rear_window OnTakeDamage 0 prop_physics
            11571_1324_van_front_grille OnTakeDamage 0 prop_dynamic
            11571_1324_van_headlight_left OnTakeDamage 0 prop_dynamic
            11571_1324_van_headlight_right OnTakeDamage 0 prop_dynamic
            11571_1324_van_hood OnTakeDamage 0 prop_dynamic
            11571_1324_van_left_front_tyre OnTakeDamage 0 prop_dynamic
            11571_1324_van_left_rear_tyre OnTakeDamage 0 prop_dynamic
            11571_1324_van_left_rear_window OnTakeDamage 0 prop_physics
            11571_1324_van_right_front_tyre OnTakeDamage 0 prop_dynamic
            11571_1324_van_right_rear_tyre OnTakeDamage 0 prop_dynamic
            11571_1324_van_right_rear_window OnTakeDamage 0 prop_physics
            11571_1324_van_windscreen OnTakeDamage 0 prop_physics
            11571_1601_truck_door_left_front_window OnTakeDamage 0 prop_physics
            11571_1601_truck_door_rear_window OnTakeDamage 0 prop_physics
            11571_1601_truck_door_right_front_window OnTakeDamage 0 prop_physics
            11571_1601_truck_left_rear_window OnTakeDamage 0 prop_physics
            11571_1601_truck_right_rear_window OnTakeDamage 0 prop_physics
            11571_1601_truck_windscreen OnTakeDamage 0 prop_physics
            11571_2190_10_nail_01 OnBreak 0 prop_physics
            11571_2190_10_nail_02 OnBreak 0 prop_physics
            11571_2190_10_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2190_11_nail_01 OnBreak 0 prop_physics
            11571_2190_11_nail_02 OnBreak 0 prop_physics
            11571_2190_11_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2190_5_nail_01 OnBreak 0 prop_physics
            11571_2190_5_nail_02 OnBreak 0 prop_physics
            11571_2190_5_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2190_6_nail_01 OnBreak 0 prop_physics
            11571_2190_6_nail_02 OnBreak 0 prop_physics
            11571_2190_6_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2190_8_nail_01 OnBreak 0 prop_physics
            11571_2190_8_nail_02 OnBreak 0 prop_physics
            11571_2190_8_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2190_9_nail_01 OnBreak 0 prop_physics
            11571_2190_9_nail_02 OnBreak 0 prop_physics
            11571_2190_9_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2294_10_nail_01 OnBreak 0 prop_physics
            11571_2294_10_nail_02 OnBreak 0 prop_physics
            11571_2294_10_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2294_11_nail_01 OnBreak 0 prop_physics
            11571_2294_11_nail_02 OnBreak 0 prop_physics
            11571_2294_11_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2294_5_nail_01 OnBreak 0 prop_physics
            11571_2294_5_nail_02 OnBreak 0 prop_physics
            11571_2294_5_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2294_6_nail_01 OnBreak 0 prop_physics
            11571_2294_6_nail_02 OnBreak 0 prop_physics
            11571_2294_6_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2294_8_nail_01 OnBreak 0 prop_physics
            11571_2294_8_nail_02 OnBreak 0 prop_physics
            11571_2294_8_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2294_9_nail_01 OnBreak 0 prop_physics
            11571_2294_9_nail_02 OnBreak 0 prop_physics
            11571_2294_9_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            11571_2337_padlock OnTakeDamage 1 prop_physics
            11571_320_van_bumper OnTakeDamage 0 prop_physics
            11571_320_van_door_left_front_window OnTakeDamage 0 prop_physics
            11571_320_van_door_left_rear_window OnTakeDamage 0 prop_physics
            11571_320_van_door_rear_window OnTakeDamage 0 prop_physics
            11571_320_van_door_right_front_window OnTakeDamage 0 prop_physics
            11571_320_van_door_right_rear_window OnTakeDamage 0 prop_physics
            11571_320_van_front_grille OnTakeDamage 0 prop_dynamic
            11571_320_van_headlight_left OnTakeDamage 0 prop_dynamic
            11571_320_van_headlight_right OnTakeDamage 0 prop_dynamic
            11571_320_van_hood OnTakeDamage 0 prop_dynamic
            11571_320_van_left_front_tyre OnTakeDamage 0 prop_dynamic
            11571_320_van_left_rear_tyre OnTakeDamage 0 prop_dynamic
            11571_320_van_left_rear_window OnTakeDamage 0 prop_physics
            11571_320_van_right_front_tyre OnTakeDamage 0 prop_dynamic
            11571_320_van_right_rear_tyre OnTakeDamage 0 prop_dynamic
            11571_320_van_right_rear_window OnTakeDamage 0 prop_physics
            11571_320_van_windscreen OnTakeDamage 0 prop_physics
            11571_9310_truck_door_left_front_window OnTakeDamage 0 prop_physics
            11571_9310_truck_door_rear_window OnTakeDamage 0 prop_physics
            11571_9310_truck_door_right_front_window OnTakeDamage 0 prop_physics
            11571_9310_truck_left_rear_window OnTakeDamage 0 prop_physics
            11571_9310_truck_right_rear_window OnTakeDamage 0 prop_physics
            11571_9310_truck_windscreen OnTakeDamage 0 prop_physics
            2679_3129_10_nail_01 OnBreak 0 prop_physics
            2679_3129_10_nail_02 OnBreak 0 prop_physics
            2679_3129_10_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3129_11_nail_01 OnBreak 0 prop_physics
            2679_3129_11_nail_02 OnBreak 0 prop_physics
            2679_3129_11_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3129_5_nail_01 OnBreak 0 prop_physics
            2679_3129_5_nail_02 OnBreak 0 prop_physics
            2679_3129_5_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3129_6_nail_01 OnBreak 0 prop_physics
            2679_3129_6_nail_02 OnBreak 0 prop_physics
            2679_3129_6_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3129_8_nail_01 OnBreak 0 prop_physics
            2679_3129_8_nail_02 OnBreak 0 prop_physics
            2679_3129_8_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3129_9_nail_01 OnBreak 0 prop_physics
            2679_3129_9_nail_02 OnBreak 0 prop_physics
            2679_3129_9_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3280_10_nail_01 OnBreak 0 prop_physics
            2679_3280_10_nail_02 OnBreak 0 prop_physics
            2679_3280_10_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3280_11_nail_01 OnBreak 0 prop_physics
            2679_3280_11_nail_02 OnBreak 0 prop_physics
            2679_3280_11_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3280_5_nail_01 OnBreak 0 prop_physics
            2679_3280_5_nail_02 OnBreak 0 prop_physics
            2679_3280_5_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3280_6_nail_01 OnBreak 0 prop_physics
            2679_3280_6_nail_02 OnBreak 0 prop_physics
            2679_3280_6_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3280_8_nail_01 OnBreak 0 prop_physics
            2679_3280_8_nail_02 OnBreak 0 prop_physics
            2679_3280_8_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3280_9_nail_01 OnBreak 0 prop_physics
            2679_3280_9_nail_02 OnBreak 0 prop_physics
            2679_3280_9_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3283_10_nail_01 OnBreak 0 prop_physics
            2679_3283_10_nail_02 OnBreak 0 prop_physics
            2679_3283_10_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3283_11_nail_01 OnBreak 0 prop_physics
            2679_3283_11_nail_02 OnBreak 0 prop_physics
            2679_3283_11_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3283_5_nail_01 OnBreak 0 prop_physics
            2679_3283_5_nail_02 OnBreak 0 prop_physics
            2679_3283_5_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3283_6_nail_01 OnBreak 0 prop_physics
            2679_3283_6_nail_02 OnBreak 0 prop_physics
            2679_3283_6_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3283_8_nail_01 OnBreak 0 prop_physics
            2679_3283_8_nail_02 OnBreak 0 prop_physics
            2679_3283_8_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3283_9_nail_01 OnBreak 0 prop_physics
            2679_3283_9_nail_02 OnBreak 0 prop_physics
            2679_3283_9_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3558_padlocked_door_padlock OnBreak 1 prop_physics
            2679_3690_10_nail_01 OnBreak 0 prop_physics
            2679_3690_10_nail_02 OnBreak 0 prop_physics
            2679_3690_10_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3690_11_nail_01 OnBreak 0 prop_physics
            2679_3690_11_nail_02 OnBreak 0 prop_physics
            2679_3690_11_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3690_5_nail_01 OnBreak 0 prop_physics
            2679_3690_5_nail_02 OnBreak 0 prop_physics
            2679_3690_5_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3690_6_nail_01 OnBreak 0 prop_physics
            2679_3690_6_nail_02 OnBreak 0 prop_physics
            2679_3690_6_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3690_8_nail_01 OnBreak 0 prop_physics
            2679_3690_8_nail_02 OnBreak 0 prop_physics
            2679_3690_8_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_3690_9_nail_01 OnBreak 0 prop_physics
            2679_3690_9_nail_02 OnBreak 0 prop_physics
            2679_3690_9_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6516_10_nail_01 OnBreak 0 prop_physics
            2679_6516_10_nail_02 OnBreak 0 prop_physics
            2679_6516_10_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6516_11_nail_01 OnBreak 0 prop_physics
            2679_6516_11_nail_02 OnBreak 0 prop_physics
            2679_6516_11_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6516_5_nail_01 OnBreak 0 prop_physics
            2679_6516_5_nail_02 OnBreak 0 prop_physics
            2679_6516_5_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6516_6_nail_01 OnBreak 0 prop_physics
            2679_6516_6_nail_02 OnBreak 0 prop_physics
            2679_6516_6_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6516_8_nail_01 OnBreak 0 prop_physics
            2679_6516_8_nail_02 OnBreak 0 prop_physics
            2679_6516_8_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6516_9_nail_01 OnBreak 0 prop_physics
            2679_6516_9_nail_02 OnBreak 0 prop_physics
            2679_6516_9_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6790_nail_01 OnBreak 0 prop_physics
            2679_6790_nail_02 OnBreak 0 prop_physics
            2679_6790_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6791_nail_01 OnBreak 0 prop_physics
            2679_6791_nail_02 OnBreak 0 prop_physics
            2679_6791_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6792_nail_01 OnBreak 0 prop_physics
            2679_6792_nail_02 OnBreak 0 prop_physics
            2679_6792_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6793_nail_01 OnBreak 0 prop_physics
            2679_6793_nail_02 OnBreak 0 prop_physics
            2679_6793_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6794_nail_01 OnBreak 0 prop_physics
            2679_6794_nail_02 OnBreak 0 prop_physics
            2679_6794_wooden_board OnBreak,OnTakeDamage 0 prop_physics
            2679_6795_nail_01 OnBreak 0 prop_physics
            2679_6795_nail_02 OnBreak 0 prop_physics
            2679_6795_wooden_board OnBreak,OnTakeDamage 0 prop_physics
        ]],
    a4_c17_zoo = [[
            567_2825_van_bumper OnTakeDamage 0 prop_physics
            567_2825_van_door_left_rear_window OnTakeDamage 0 prop_physics
            567_2825_van_door_right_rear_window OnTakeDamage 0 prop_physics
            567_2825_van_front_grille OnTakeDamage 0 prop_dynamic
            567_2825_van_headlight_left OnTakeDamage 0 prop_dynamic
            567_2825_van_headlight_right OnTakeDamage 0 prop_dynamic
            567_2825_van_hood OnTakeDamage 0 prop_dynamic
            567_2825_van_left_front_tyre OnTakeDamage 0 prop_dynamic
            567_2825_van_left_rear_tyre OnTakeDamage 0 prop_dynamic
            567_2825_van_left_rear_window OnTakeDamage 0 prop_physics
            567_2825_van_right_front_tyre OnTakeDamage 0 prop_dynamic
            567_2825_van_right_rear_tyre OnTakeDamage 0 prop_dynamic
            567_2825_van_right_rear_window OnTakeDamage 0 prop_physics
            567_5553_11_padlock_door_padlock OnBreak 1 prop_physics
            surprise_tiger_stand_1 OnTakeDamage 0 prop_physics_override
        ]],
    a5_ending = [[
            brush_target OnDamaged 1 func_physbox
        ]],
    a5_vault = [[
            20691_toilet_cistern OnBreak 0 prop_physics
            3739_81_toilet_cistern OnBreak 0 prop_physics
            5_3178_mug OnBreak 1 prop_physics
            5_3193_mug OnBreak 1 prop_physics
            5_4194_mug OnBreak 1 prop_physics
            5_7087_mug OnBreak 1 prop_physics
            @248,3004,-460 OnBreak 0 prop_physics
            @386,2601,-531 OnBreak 0 prop_physics
        ]],
},
ties = {
    a2_drainage = [[
            2678_5756_board_constraint_01 phys_genericconstraint 2678_5756_wooden_board - LLLFLL
            2678_5756_board_constraint_02 phys_genericconstraint 2678_5756_wooden_board - LLLFLL
            2678_5756_constraint_01 phys_genericconstraint 2678_5756_wooden_board - LLLFLL
            2678_5756_constraint_nail_01 phys_genericconstraint 2678_5756_nail_01 2678_5756_wooden_board LLLLLL
            2678_5756_constraint_nail_02 phys_genericconstraint 2678_5756_nail_02 2678_5756_wooden_board LLLLLL
            2678_5757_board_constraint_01 phys_genericconstraint 2678_5757_wooden_board - LLLFLL
            2678_5757_board_constraint_02 phys_genericconstraint 2678_5757_wooden_board - LLLFLL
            2678_5757_constraint_01 phys_genericconstraint 2678_5757_wooden_board - LLLFLL
            2678_5757_constraint_nail_01 phys_genericconstraint 2678_5757_nail_01 2678_5757_wooden_board LLLLLL
            2678_5757_constraint_nail_02 phys_genericconstraint 2678_5757_nail_02 2678_5757_wooden_board LLLLLL
            2678_5758_board_constraint_01 phys_genericconstraint 2678_5758_wooden_board - LLLFLL
            2678_5758_board_constraint_02 phys_genericconstraint 2678_5758_wooden_board - LLLFLL
            2678_5758_constraint_01 phys_genericconstraint 2678_5758_wooden_board - LLLFLL
            2678_5758_constraint_nail_01 phys_genericconstraint 2678_5758_nail_01 2678_5758_wooden_board LLLLLL
            2678_5758_constraint_nail_02 phys_genericconstraint 2678_5758_nail_02 2678_5758_wooden_board LLLLLL
            2678_5759_board_constraint_01 phys_genericconstraint 2678_5759_wooden_board - LLLFLL
            2678_5759_board_constraint_02 phys_genericconstraint 2678_5759_wooden_board - LLLFLL
            2678_5759_constraint_01 phys_genericconstraint 2678_5759_wooden_board - LLLFLL
            2678_5759_constraint_nail_01 phys_genericconstraint 2678_5759_nail_01 2678_5759_wooden_board LLLLLL
            2678_5759_constraint_nail_02 phys_genericconstraint 2678_5759_nail_02 2678_5759_wooden_board LLLLLL
        ]],
    a2_headcrabs_tunnel = [[
            13988_board_constraint_01 phys_genericconstraint 13988_wooden_board - LLLFLL
            13988_board_constraint_02 phys_genericconstraint 13988_wooden_board - LLLFLL
            13988_constraint_01 phys_genericconstraint 13988_wooden_board - LLLFLL
            13988_constraint_nail_01 phys_genericconstraint 13988_nail_01 13988_wooden_board LLLLLL
            13988_constraint_nail_02 phys_genericconstraint 13988_nail_02 13988_wooden_board LLLLLL
            13989_board_constraint_01 phys_genericconstraint 13989_wooden_board - LLLFLL
            13989_board_constraint_02 phys_genericconstraint 13989_wooden_board - LLLFLL
            13989_constraint_01 phys_genericconstraint 13989_wooden_board - LLLFLL
            13989_constraint_nail_01 phys_genericconstraint 13989_nail_01 13989_wooden_board LLLLLL
            13989_constraint_nail_02 phys_genericconstraint 13989_nail_02 13989_wooden_board LLLLLL
            13990_board_constraint_01 phys_genericconstraint 13990_wooden_board - LLLFLL
            13990_board_constraint_02 phys_genericconstraint 13990_wooden_board - LLLFLL
            13990_constraint_01 phys_genericconstraint 13990_wooden_board - LLLFLL
            13990_constraint_nail_01 phys_genericconstraint 13990_nail_01 13990_wooden_board LLLLLL
            13990_constraint_nail_02 phys_genericconstraint 13990_nail_02 13990_wooden_board LLLLLL
            5665_board_constraint_01 phys_genericconstraint 5665_wooden_board - LLLFLL
            5665_board_constraint_02 phys_genericconstraint 5665_wooden_board - LLLFLL
            5665_constraint_01 phys_genericconstraint 5665_wooden_board - LLLFLL
            5665_constraint_nail_01 phys_genericconstraint 5665_nail_01 5665_wooden_board LLLLLL
            5665_constraint_nail_02 phys_genericconstraint 5665_nail_02 5665_wooden_board LLLLLL
            5666_board_constraint_01 phys_genericconstraint 5666_wooden_board - LLLFLL
            5666_board_constraint_02 phys_genericconstraint 5666_wooden_board - LLLFLL
            5666_constraint_01 phys_genericconstraint 5666_wooden_board - LLLFLL
            5666_constraint_nail_01 phys_genericconstraint 5666_nail_01 5666_wooden_board LLLLLL
            5666_constraint_nail_02 phys_genericconstraint 5666_nail_02 5666_wooden_board LLLLLL
            5667_board_constraint_01 phys_genericconstraint 5667_wooden_board - LLLFLL
            5667_board_constraint_02 phys_genericconstraint 5667_wooden_board - LLLFLL
            5667_constraint_01 phys_genericconstraint 5667_wooden_board - LLLFLL
            5667_constraint_nail_01 phys_genericconstraint 5667_nail_01 5667_wooden_board LLLLLL
            5667_constraint_nail_02 phys_genericconstraint 5667_nail_02 5667_wooden_board LLLLLL
            5668_board_constraint_01 phys_genericconstraint 5668_wooden_board - LLLFLL
            5668_board_constraint_02 phys_genericconstraint 5668_wooden_board - LLLFLL
            5668_constraint_01 phys_genericconstraint 5668_wooden_board - LLLFLL
            5668_constraint_nail_01 phys_genericconstraint 5668_nail_01 5668_wooden_board LLLLLL
            5668_constraint_nail_02 phys_genericconstraint 5668_nail_02 5668_wooden_board LLLLLL
        ]],
    a2_pistol = [[
            2691_board_constraint_01 phys_genericconstraint 2691_wooden_board - LLLFLL
            2691_board_constraint_02 phys_genericconstraint 2691_wooden_board - LLLFLL
            2691_constraint_01 phys_genericconstraint 2691_wooden_board - LLLFLL
            2691_constraint_nail_01 phys_genericconstraint 2691_nail_01 2691_wooden_board LLLLLL
            2691_constraint_nail_02 phys_genericconstraint 2691_nail_02 2691_wooden_board LLLLLL
            2692_board_constraint_01 phys_genericconstraint 2692_wooden_board - LLLFLL
            2692_board_constraint_02 phys_genericconstraint 2692_wooden_board - LLLFLL
            2692_constraint_01 phys_genericconstraint 2692_wooden_board - LLLFLL
            2692_constraint_nail_01 phys_genericconstraint 2692_nail_01 2692_wooden_board LLLLLL
            2692_constraint_nail_02 phys_genericconstraint 2692_nail_02 2692_wooden_board LLLLLL
            2693_board_constraint_01 phys_genericconstraint 2693_wooden_board - LLLFLL
            2693_board_constraint_02 phys_genericconstraint 2693_wooden_board - LLLFLL
            2693_constraint_01 phys_genericconstraint 2693_wooden_board - LLLFLL
            2693_constraint_nail_01 phys_genericconstraint 2693_nail_01 2693_wooden_board LLLLLL
            2693_constraint_nail_02 phys_genericconstraint 2693_nail_02 2693_wooden_board LLLLLL
            2695_board_constraint_01 phys_genericconstraint 2695_wooden_board - LLLFLL
            2695_board_constraint_02 phys_genericconstraint 2695_wooden_board - LLLFLL
            2695_constraint_01 phys_genericconstraint 2695_wooden_board - LLLFLL
            2695_constraint_nail_01 phys_genericconstraint 2695_nail_01 2695_wooden_board LLLLLL
            2695_constraint_nail_02 phys_genericconstraint 2695_nail_02 2695_wooden_board LLLLLL
            5822_board_constraint_01 phys_genericconstraint 5822_wooden_board - LLLFLL
            5822_board_constraint_02 phys_genericconstraint 5822_wooden_board - LLLFLL
            5822_constraint_01 phys_genericconstraint 5822_wooden_board - LLLFLL
            5822_constraint_nail_01 phys_genericconstraint 5822_nail_01 5822_wooden_board LLLLLL
            5822_constraint_nail_02 phys_genericconstraint 5822_nail_02 5822_wooden_board LLLLLL
            5823_board_constraint_01 phys_genericconstraint 5823_wooden_board - LLLFLL
            5823_board_constraint_02 phys_genericconstraint 5823_wooden_board - LLLFLL
            5823_constraint_01 phys_genericconstraint 5823_wooden_board - LLLFLL
            5823_constraint_nail_01 phys_genericconstraint 5823_nail_01 5823_wooden_board LLLLLL
            5823_constraint_nail_02 phys_genericconstraint 5823_nail_02 5823_wooden_board LLLLLL
            5824_board_constraint_01 phys_genericconstraint 5824_wooden_board - LLLFLL
            5824_board_constraint_02 phys_genericconstraint 5824_wooden_board - LLLFLL
            5824_constraint_01 phys_genericconstraint 5824_wooden_board - LLLFLL
            5824_constraint_nail_01 phys_genericconstraint 5824_nail_01 5824_wooden_board LLLLLL
            5824_constraint_nail_02 phys_genericconstraint 5824_nail_02 5824_wooden_board LLLLLL
            5825_board_constraint_01 phys_genericconstraint 5825_wooden_board - LLLFLL
            5825_board_constraint_02 phys_genericconstraint 5825_wooden_board - LLLFLL
            5825_constraint_01 phys_genericconstraint 5825_wooden_board - LLLFLL
            5825_constraint_nail_01 phys_genericconstraint 5825_nail_01 5825_wooden_board LLLLLL
            5825_constraint_nail_02 phys_genericconstraint 5825_nail_02 5825_wooden_board LLLLLL
            9074_constraint_rebar phys_constraint 9074_rebar - -
            9075_constraint_rebar phys_constraint 9075_rebar - -
        ]],
    a2_quarantine_entrance = [[
            constraint_window_ragdoll phys_constraint window_ragdoll - -
        ]],
    a3_c17_processing_plant = [[
            1517_7724_board_constraint_01 phys_genericconstraint 1517_7724_wooden_board - LLLFLL
            1517_7724_board_constraint_02 phys_genericconstraint 1517_7724_wooden_board - LLLFLL
            1517_7724_constraint_01 phys_genericconstraint 1517_7724_wooden_board - LLLFLL
            1517_7724_constraint_nail_01 phys_genericconstraint 1517_7724_nail_01 1517_7724_wooden_board LLLLLL
            1517_7724_constraint_nail_02 phys_genericconstraint 1517_7724_nail_02 1517_7724_wooden_board LLLLLL
            1517_7725_board_constraint_01 phys_genericconstraint 1517_7725_wooden_board - LLLFLL
            1517_7725_board_constraint_02 phys_genericconstraint 1517_7725_wooden_board - LLLFLL
            1517_7725_constraint_01 phys_genericconstraint 1517_7725_wooden_board - LLLFLL
            1517_7725_constraint_nail_01 phys_genericconstraint 1517_7725_nail_01 1517_7725_wooden_board LLLLLL
            1517_7725_constraint_nail_02 phys_genericconstraint 1517_7725_nail_02 1517_7725_wooden_board LLLLLL
            1517_7726_board_constraint_01 phys_genericconstraint 1517_7726_wooden_board - LLLFLL
            1517_7726_board_constraint_02 phys_genericconstraint 1517_7726_wooden_board - LLLFLL
            1517_7726_constraint_01 phys_genericconstraint 1517_7726_wooden_board - LLLFLL
            1517_7726_constraint_nail_01 phys_genericconstraint 1517_7726_nail_01 1517_7726_wooden_board LLLLLL
            1517_7726_constraint_nail_02 phys_genericconstraint 1517_7726_nail_02 1517_7726_wooden_board LLLLLL
            1517_7727_board_constraint_01 phys_genericconstraint 1517_7727_wooden_board - LLLFLL
            1517_7727_board_constraint_02 phys_genericconstraint 1517_7727_wooden_board - LLLFLL
            1517_7727_constraint_01 phys_genericconstraint 1517_7727_wooden_board - LLLFLL
            1517_7727_constraint_nail_01 phys_genericconstraint 1517_7727_nail_01 1517_7727_wooden_board LLLLLL
            1517_7727_constraint_nail_02 phys_genericconstraint 1517_7727_nail_02 1517_7727_wooden_board LLLLLL
            1517_7728_board_constraint_01 phys_genericconstraint 1517_7728_wooden_board - LLLFLL
            1517_7728_board_constraint_02 phys_genericconstraint 1517_7728_wooden_board - LLLFLL
            1517_7728_constraint_01 phys_genericconstraint 1517_7728_wooden_board - LLLFLL
            1517_7728_constraint_nail_01 phys_genericconstraint 1517_7728_nail_01 1517_7728_wooden_board LLLLLL
            1517_7728_constraint_nail_02 phys_genericconstraint 1517_7728_nail_02 1517_7728_wooden_board LLLLLL
        ]],
    a3_distillery = [[
            door_chair_constraint_a phys_constraint hall_door_lock - -
            door_chair_constraint_b phys_constraint hall_door_lock - -
        ]],
    a3_hotel_interior_rooftop = [[
            1308_3090_board_constraint_01 phys_genericconstraint 1308_3090_wooden_board - LLLFLL
            1308_3090_board_constraint_02 phys_genericconstraint 1308_3090_wooden_board - LLLFLL
            1308_3090_constraint_01 phys_genericconstraint 1308_3090_wooden_board - LLLFLL
            1308_3090_constraint_nail_01 phys_genericconstraint 1308_3090_nail_01 1308_3090_wooden_board LLLLLL
            1308_3090_constraint_nail_02 phys_genericconstraint 1308_3090_nail_02 1308_3090_wooden_board LLLLLL
            1308_3091_board_constraint_01 phys_genericconstraint 1308_3091_wooden_board - LLLFLL
            1308_3091_board_constraint_02 phys_genericconstraint 1308_3091_wooden_board - LLLFLL
            1308_3091_constraint_01 phys_genericconstraint 1308_3091_wooden_board - LLLFLL
            1308_3091_constraint_nail_01 phys_genericconstraint 1308_3091_nail_01 1308_3091_wooden_board LLLLLL
            1308_3091_constraint_nail_02 phys_genericconstraint 1308_3091_nail_02 1308_3091_wooden_board LLLLLL
            1308_3124_cisternlid_constraint phys_constraint 1308_3124_toilet_cistern_lid 1308_3124_toilet_cistern -
        ]],
    a3_station_street = [[
            2_7532_board_constraint_01 phys_genericconstraint 2_7532_wooden_board - LLLFLL
            2_7532_board_constraint_02 phys_genericconstraint 2_7532_wooden_board - LLLFLL
            2_7532_constraint_01 phys_genericconstraint 2_7532_wooden_board - LLLFLL
            2_7532_constraint_nail_01 phys_genericconstraint 2_7532_nail_01 2_7532_wooden_board LLLLLL
            2_7532_constraint_nail_02 phys_genericconstraint 2_7532_nail_02 2_7532_wooden_board LLLLLL
            2_7533_board_constraint_01 phys_genericconstraint 2_7533_wooden_board - LLLFLL
            2_7533_board_constraint_02 phys_genericconstraint 2_7533_wooden_board - LLLFLL
            2_7533_constraint_01 phys_genericconstraint 2_7533_wooden_board - LLLFLL
            2_7533_constraint_nail_01 phys_genericconstraint 2_7533_nail_01 2_7533_wooden_board LLLLLL
            2_7533_constraint_nail_02 phys_genericconstraint 2_7533_nail_02 2_7533_wooden_board LLLLLL
            2_7534_board_constraint_01 phys_genericconstraint 2_7534_wooden_board - LLLFLL
            2_7534_board_constraint_02 phys_genericconstraint 2_7534_wooden_board - LLLFLL
            2_7534_constraint_01 phys_genericconstraint 2_7534_wooden_board - LLLFLL
            2_7534_constraint_nail_01 phys_genericconstraint 2_7534_nail_01 2_7534_wooden_board LLLLLL
            2_7534_constraint_nail_02 phys_genericconstraint 2_7534_nail_02 2_7534_wooden_board LLLLLL
            2_7535_board_constraint_01 phys_genericconstraint 2_7535_wooden_board - LLLFLL
            2_7535_board_constraint_02 phys_genericconstraint 2_7535_wooden_board - LLLFLL
            2_7535_constraint_01 phys_genericconstraint 2_7535_wooden_board - LLLFLL
            2_7535_constraint_nail_01 phys_genericconstraint 2_7535_nail_01 2_7535_wooden_board LLLLLL
            2_7535_constraint_nail_02 phys_genericconstraint 2_7535_nail_02 2_7535_wooden_board LLLLLL
            2_7536_board_constraint_01 phys_genericconstraint 2_7536_wooden_board - LLLFLL
            2_7536_board_constraint_02 phys_genericconstraint 2_7536_wooden_board - LLLFLL
            2_7536_constraint_01 phys_genericconstraint 2_7536_wooden_board - LLLFLL
            2_7536_constraint_nail_01 phys_genericconstraint 2_7536_nail_01 2_7536_wooden_board LLLLLL
            2_7536_constraint_nail_02 phys_genericconstraint 2_7536_nail_02 2_7536_wooden_board LLLLLL
        ]],
    a4_c17_parking_garage = [[
            18918_3178_10_board_constraint_01 phys_genericconstraint 18918_3178_10_wooden_board - LLLFLL
            18918_3178_10_board_constraint_02 phys_genericconstraint 18918_3178_10_wooden_board - LLLFLL
            18918_3178_10_constraint_01 phys_genericconstraint 18918_3178_10_wooden_board - LLLFLL
            18918_3178_10_constraint_nail_01 phys_genericconstraint 18918_3178_10_nail_01 18918_3178_10_wooden_board LLLLLL
            18918_3178_10_constraint_nail_02 phys_genericconstraint 18918_3178_10_nail_02 18918_3178_10_wooden_board LLLLLL
            18918_3178_11_board_constraint_01 phys_genericconstraint 18918_3178_11_wooden_board - LLLFLL
            18918_3178_11_board_constraint_02 phys_genericconstraint 18918_3178_11_wooden_board - LLLFLL
            18918_3178_11_constraint_01 phys_genericconstraint 18918_3178_11_wooden_board - LLLFLL
            18918_3178_11_constraint_nail_01 phys_genericconstraint 18918_3178_11_nail_01 18918_3178_11_wooden_board LLLLLL
            18918_3178_11_constraint_nail_02 phys_genericconstraint 18918_3178_11_nail_02 18918_3178_11_wooden_board LLLLLL
            18918_3178_5_board_constraint_01 phys_genericconstraint 18918_3178_5_wooden_board - LLLFLL
            18918_3178_5_board_constraint_02 phys_genericconstraint 18918_3178_5_wooden_board - LLLFLL
            18918_3178_5_constraint_01 phys_genericconstraint 18918_3178_5_wooden_board - LLLFLL
            18918_3178_5_constraint_nail_01 phys_genericconstraint 18918_3178_5_nail_01 18918_3178_5_wooden_board LLLLLL
            18918_3178_5_constraint_nail_02 phys_genericconstraint 18918_3178_5_nail_02 18918_3178_5_wooden_board LLLLLL
            18918_3178_6_board_constraint_01 phys_genericconstraint 18918_3178_6_wooden_board - LLLFLL
            18918_3178_6_board_constraint_02 phys_genericconstraint 18918_3178_6_wooden_board - LLLFLL
            18918_3178_6_constraint_01 phys_genericconstraint 18918_3178_6_wooden_board - LLLFLL
            18918_3178_6_constraint_nail_01 phys_genericconstraint 18918_3178_6_nail_01 18918_3178_6_wooden_board LLLLLL
            18918_3178_6_constraint_nail_02 phys_genericconstraint 18918_3178_6_nail_02 18918_3178_6_wooden_board LLLLLL
            18918_3178_8_board_constraint_01 phys_genericconstraint 18918_3178_8_wooden_board - LLLFLL
            18918_3178_8_board_constraint_02 phys_genericconstraint 18918_3178_8_wooden_board - LLLFLL
            18918_3178_8_constraint_01 phys_genericconstraint 18918_3178_8_wooden_board - LLLFLL
            18918_3178_8_constraint_nail_01 phys_genericconstraint 18918_3178_8_nail_01 18918_3178_8_wooden_board LLLLLL
            18918_3178_8_constraint_nail_02 phys_genericconstraint 18918_3178_8_nail_02 18918_3178_8_wooden_board LLLLLL
            18918_3178_9_board_constraint_01 phys_genericconstraint 18918_3178_9_wooden_board - LLLFLL
            18918_3178_9_board_constraint_02 phys_genericconstraint 18918_3178_9_wooden_board - LLLFLL
            18918_3178_9_constraint_01 phys_genericconstraint 18918_3178_9_wooden_board - LLLFLL
            18918_3178_9_constraint_nail_01 phys_genericconstraint 18918_3178_9_nail_01 18918_3178_9_wooden_board LLLLLL
            18918_3178_9_constraint_nail_02 phys_genericconstraint 18918_3178_9_nail_02 18918_3178_9_wooden_board LLLLLL
        ]],
    a4_c17_tanker_yard = [[
            19_7533_board_constraint_01 phys_genericconstraint 19_7533_wooden_board - LLLFLL
            19_7533_board_constraint_02 phys_genericconstraint 19_7533_wooden_board - LLLFLL
            19_7533_constraint_01 phys_genericconstraint 19_7533_wooden_board - LLLFLL
            19_7533_constraint_nail_01 phys_genericconstraint 19_7533_nail_01 19_7533_wooden_board LLLLLL
            19_7533_constraint_nail_02 phys_genericconstraint 19_7533_nail_02 19_7533_wooden_board LLLLLL
            19_7534_board_constraint_01 phys_genericconstraint 19_7534_wooden_board - LLLFLL
            19_7534_board_constraint_02 phys_genericconstraint 19_7534_wooden_board - LLLFLL
            19_7534_constraint_01 phys_genericconstraint 19_7534_wooden_board - LLLFLL
            19_7534_constraint_nail_01 phys_genericconstraint 19_7534_nail_01 19_7534_wooden_board LLLLLL
            19_7534_constraint_nail_02 phys_genericconstraint 19_7534_nail_02 19_7534_wooden_board LLLLLL
            19_7535_board_constraint_01 phys_genericconstraint 19_7535_wooden_board - LLLFLL
            19_7535_board_constraint_02 phys_genericconstraint 19_7535_wooden_board - LLLFLL
            19_7535_constraint_01 phys_genericconstraint 19_7535_wooden_board - LLLFLL
            19_7535_constraint_nail_01 phys_genericconstraint 19_7535_nail_01 19_7535_wooden_board LLLLLL
            19_7535_constraint_nail_02 phys_genericconstraint 19_7535_nail_02 19_7535_wooden_board LLLLLL
            19_7536_board_constraint_01 phys_genericconstraint 19_7536_wooden_board - LLLFLL
            19_7536_board_constraint_02 phys_genericconstraint 19_7536_wooden_board - LLLFLL
            19_7536_constraint_01 phys_genericconstraint 19_7536_wooden_board - LLLFLL
            19_7536_constraint_nail_01 phys_genericconstraint 19_7536_nail_01 19_7536_wooden_board LLLLLL
            19_7536_constraint_nail_02 phys_genericconstraint 19_7536_nail_02 19_7536_wooden_board LLLLLL
            19_7557_board_constraint_01 phys_genericconstraint 19_7557_wooden_board - LLLFLL
            19_7557_board_constraint_02 phys_genericconstraint 19_7557_wooden_board - LLLFLL
            19_7557_constraint_01 phys_genericconstraint 19_7557_wooden_board - LLLFLL
            19_7557_constraint_nail_01 phys_genericconstraint 19_7557_nail_01 19_7557_wooden_board LLLLLL
            19_7557_constraint_nail_02 phys_genericconstraint 19_7557_nail_02 19_7557_wooden_board LLLLLL
            3_8731_514_board_constraint_01 phys_genericconstraint 3_8731_514_wooden_board - LLLFLL
            3_8731_514_board_constraint_02 phys_genericconstraint 3_8731_514_wooden_board - LLLFLL
            3_8731_514_constraint_01 phys_genericconstraint 3_8731_514_wooden_board - LLLFLL
            3_8731_514_constraint_nail_01 phys_genericconstraint 3_8731_514_nail_01 3_8731_514_wooden_board LLLLLL
            3_8731_514_constraint_nail_02 phys_genericconstraint 3_8731_514_nail_02 3_8731_514_wooden_board LLLLLL
            3_8731_515_board_constraint_01 phys_genericconstraint 3_8731_515_wooden_board - LLLFLL
            3_8731_515_board_constraint_02 phys_genericconstraint 3_8731_515_wooden_board - LLLFLL
            3_8731_515_constraint_01 phys_genericconstraint 3_8731_515_wooden_board - LLLFLL
            3_8731_515_constraint_nail_01 phys_genericconstraint 3_8731_515_nail_01 3_8731_515_wooden_board LLLLLL
            3_8731_515_constraint_nail_02 phys_genericconstraint 3_8731_515_nail_02 3_8731_515_wooden_board LLLLLL
            3_8731_516_board_constraint_01 phys_genericconstraint 3_8731_516_wooden_board - LLLFLL
            3_8731_516_board_constraint_02 phys_genericconstraint 3_8731_516_wooden_board - LLLFLL
            3_8731_516_constraint_01 phys_genericconstraint 3_8731_516_wooden_board - LLLFLL
            3_8731_516_constraint_nail_01 phys_genericconstraint 3_8731_516_nail_01 3_8731_516_wooden_board LLLLLL
            3_8731_516_constraint_nail_02 phys_genericconstraint 3_8731_516_nail_02 3_8731_516_wooden_board LLLLLL
            3_8731_517_board_constraint_01 phys_genericconstraint 3_8731_517_wooden_board - LLLFLL
            3_8731_517_board_constraint_02 phys_genericconstraint 3_8731_517_wooden_board - LLLFLL
            3_8731_517_constraint_01 phys_genericconstraint 3_8731_517_wooden_board - LLLFLL
            3_8731_517_constraint_nail_01 phys_genericconstraint 3_8731_517_nail_01 3_8731_517_wooden_board LLLLLL
            3_8731_517_constraint_nail_02 phys_genericconstraint 3_8731_517_nail_02 3_8731_517_wooden_board LLLLLL
            3_8731_616_board_constraint_01 phys_genericconstraint 3_8731_616_wooden_board - LLLFLL
            3_8731_616_board_constraint_02 phys_genericconstraint 3_8731_616_wooden_board - LLLFLL
            3_8731_616_constraint_01 phys_genericconstraint 3_8731_616_wooden_board - LLLFLL
            3_8731_616_constraint_nail_01 phys_genericconstraint 3_8731_616_nail_01 3_8731_616_wooden_board LLLLLL
            3_8731_616_constraint_nail_02 phys_genericconstraint 3_8731_616_nail_02 3_8731_616_wooden_board LLLLLL
            3_8731_617_board_constraint_01 phys_genericconstraint 3_8731_617_wooden_board - LLLFLL
            3_8731_617_board_constraint_02 phys_genericconstraint 3_8731_617_wooden_board - LLLFLL
            3_8731_617_constraint_01 phys_genericconstraint 3_8731_617_wooden_board - LLLFLL
            3_8731_617_constraint_nail_01 phys_genericconstraint 3_8731_617_nail_01 3_8731_617_wooden_board LLLLLL
            3_8731_617_constraint_nail_02 phys_genericconstraint 3_8731_617_nail_02 3_8731_617_wooden_board LLLLLL
            3_8731_6192_board_constraint_01 phys_genericconstraint 3_8731_6192_wooden_board - LLLFLL
            3_8731_6192_board_constraint_02 phys_genericconstraint 3_8731_6192_wooden_board - LLLFLL
            3_8731_6192_constraint_01 phys_genericconstraint 3_8731_6192_wooden_board - LLLFLL
            3_8731_6192_constraint_nail_01 phys_genericconstraint 3_8731_6192_nail_01 3_8731_6192_wooden_board LLLLLL
            3_8731_6192_constraint_nail_02 phys_genericconstraint 3_8731_6192_nail_02 3_8731_6192_wooden_board LLLLLL
            3_8731_6193_board_constraint_01 phys_genericconstraint 3_8731_6193_wooden_board - LLLFLL
            3_8731_6193_board_constraint_02 phys_genericconstraint 3_8731_6193_wooden_board - LLLFLL
            3_8731_6193_constraint_01 phys_genericconstraint 3_8731_6193_wooden_board - LLLFLL
            3_8731_6193_constraint_nail_01 phys_genericconstraint 3_8731_6193_nail_01 3_8731_6193_wooden_board LLLLLL
            3_8731_6193_constraint_nail_02 phys_genericconstraint 3_8731_6193_nail_02 3_8731_6193_wooden_board LLLLLL
            3_8731_6194_board_constraint_01 phys_genericconstraint 3_8731_6194_wooden_board - LLLFLL
            3_8731_6194_board_constraint_02 phys_genericconstraint 3_8731_6194_wooden_board - LLLFLL
            3_8731_6194_constraint_01 phys_genericconstraint 3_8731_6194_wooden_board - LLLFLL
            3_8731_6194_constraint_nail_01 phys_genericconstraint 3_8731_6194_nail_01 3_8731_6194_wooden_board LLLLLL
            3_8731_6194_constraint_nail_02 phys_genericconstraint 3_8731_6194_nail_02 3_8731_6194_wooden_board LLLLLL
            3_8731_6195_board_constraint_01 phys_genericconstraint 3_8731_6195_wooden_board - LLLFLL
            3_8731_6195_board_constraint_02 phys_genericconstraint 3_8731_6195_wooden_board - LLLFLL
            3_8731_6195_constraint_01 phys_genericconstraint 3_8731_6195_wooden_board - LLLFLL
            3_8731_6195_constraint_nail_01 phys_genericconstraint 3_8731_6195_nail_01 3_8731_6195_wooden_board LLLLLL
            3_8731_6195_constraint_nail_02 phys_genericconstraint 3_8731_6195_nail_02 3_8731_6195_wooden_board LLLLLL
            3_8731_6196_board_constraint_01 phys_genericconstraint 3_8731_6196_wooden_board - LLLFLL
            3_8731_6196_board_constraint_02 phys_genericconstraint 3_8731_6196_wooden_board - LLLFLL
            3_8731_6196_constraint_01 phys_genericconstraint 3_8731_6196_wooden_board - LLLFLL
            3_8731_6196_constraint_nail_01 phys_genericconstraint 3_8731_6196_nail_01 3_8731_6196_wooden_board LLLLLL
            3_8731_6196_constraint_nail_02 phys_genericconstraint 3_8731_6196_nail_02 3_8731_6196_wooden_board LLLLLL
            3_8731_6197_board_constraint_01 phys_genericconstraint 3_8731_6197_wooden_board - LLLFLL
            3_8731_6197_board_constraint_02 phys_genericconstraint 3_8731_6197_wooden_board - LLLFLL
            3_8731_6197_constraint_01 phys_genericconstraint 3_8731_6197_wooden_board - LLLFLL
            3_8731_6197_constraint_nail_01 phys_genericconstraint 3_8731_6197_nail_01 3_8731_6197_wooden_board LLLLLL
            3_8731_6197_constraint_nail_02 phys_genericconstraint 3_8731_6197_nail_02 3_8731_6197_wooden_board LLLLLL
            3_8731_6198_board_constraint_01 phys_genericconstraint 3_8731_6198_wooden_board - LLLFLL
            3_8731_6198_board_constraint_02 phys_genericconstraint 3_8731_6198_wooden_board - LLLFLL
            3_8731_6198_constraint_01 phys_genericconstraint 3_8731_6198_wooden_board - LLLFLL
            3_8731_6198_constraint_nail_01 phys_genericconstraint 3_8731_6198_nail_01 3_8731_6198_wooden_board LLLLLL
            3_8731_6198_constraint_nail_02 phys_genericconstraint 3_8731_6198_nail_02 3_8731_6198_wooden_board LLLLLL
            3_8731_6199_board_constraint_01 phys_genericconstraint 3_8731_6199_wooden_board - LLLFLL
            3_8731_6199_board_constraint_02 phys_genericconstraint 3_8731_6199_wooden_board - LLLFLL
            3_8731_6199_constraint_01 phys_genericconstraint 3_8731_6199_wooden_board - LLLFLL
            3_8731_6199_constraint_nail_01 phys_genericconstraint 3_8731_6199_nail_01 3_8731_6199_wooden_board LLLLLL
            3_8731_6199_constraint_nail_02 phys_genericconstraint 3_8731_6199_nail_02 3_8731_6199_wooden_board LLLLLL
            portaloo_hc_constraint phys_constraint portaloo_hc @portaloo_body -
        ]],
    a4_c17_water_tower = [[
            11570_1361_10_board_constraint_01 phys_genericconstraint 11570_1361_10_wooden_board - LLLFLL
            11570_1361_10_board_constraint_02 phys_genericconstraint 11570_1361_10_wooden_board - LLLFLL
            11570_1361_10_constraint_01 phys_genericconstraint 11570_1361_10_wooden_board - LLLFLL
            11570_1361_10_constraint_nail_01 phys_genericconstraint 11570_1361_10_nail_01 11570_1361_10_wooden_board LLLLLL
            11570_1361_10_constraint_nail_02 phys_genericconstraint 11570_1361_10_nail_02 11570_1361_10_wooden_board LLLLLL
            11570_1361_11_board_constraint_01 phys_genericconstraint 11570_1361_11_wooden_board - LLLFLL
            11570_1361_11_board_constraint_02 phys_genericconstraint 11570_1361_11_wooden_board - LLLFLL
            11570_1361_11_constraint_01 phys_genericconstraint 11570_1361_11_wooden_board - LLLFLL
            11570_1361_11_constraint_nail_01 phys_genericconstraint 11570_1361_11_nail_01 11570_1361_11_wooden_board LLLLLL
            11570_1361_11_constraint_nail_02 phys_genericconstraint 11570_1361_11_nail_02 11570_1361_11_wooden_board LLLLLL
            11570_1361_5_board_constraint_01 phys_genericconstraint 11570_1361_5_wooden_board - LLLFLL
            11570_1361_5_board_constraint_02 phys_genericconstraint 11570_1361_5_wooden_board - LLLFLL
            11570_1361_5_constraint_01 phys_genericconstraint 11570_1361_5_wooden_board - LLLFLL
            11570_1361_5_constraint_nail_01 phys_genericconstraint 11570_1361_5_nail_01 11570_1361_5_wooden_board LLLLLL
            11570_1361_5_constraint_nail_02 phys_genericconstraint 11570_1361_5_nail_02 11570_1361_5_wooden_board LLLLLL
            11570_1361_6_board_constraint_01 phys_genericconstraint 11570_1361_6_wooden_board - LLLFLL
            11570_1361_6_board_constraint_02 phys_genericconstraint 11570_1361_6_wooden_board - LLLFLL
            11570_1361_6_constraint_01 phys_genericconstraint 11570_1361_6_wooden_board - LLLFLL
            11570_1361_6_constraint_nail_01 phys_genericconstraint 11570_1361_6_nail_01 11570_1361_6_wooden_board LLLLLL
            11570_1361_6_constraint_nail_02 phys_genericconstraint 11570_1361_6_nail_02 11570_1361_6_wooden_board LLLLLL
            11570_1361_8_board_constraint_01 phys_genericconstraint 11570_1361_8_wooden_board - LLLFLL
            11570_1361_8_board_constraint_02 phys_genericconstraint 11570_1361_8_wooden_board - LLLFLL
            11570_1361_8_constraint_01 phys_genericconstraint 11570_1361_8_wooden_board - LLLFLL
            11570_1361_8_constraint_nail_01 phys_genericconstraint 11570_1361_8_nail_01 11570_1361_8_wooden_board LLLLLL
            11570_1361_8_constraint_nail_02 phys_genericconstraint 11570_1361_8_nail_02 11570_1361_8_wooden_board LLLLLL
            11570_1361_9_board_constraint_01 phys_genericconstraint 11570_1361_9_wooden_board - LLLFLL
            11570_1361_9_board_constraint_02 phys_genericconstraint 11570_1361_9_wooden_board - LLLFLL
            11570_1361_9_constraint_01 phys_genericconstraint 11570_1361_9_wooden_board - LLLFLL
            11570_1361_9_constraint_nail_01 phys_genericconstraint 11570_1361_9_nail_01 11570_1361_9_wooden_board LLLLLL
            11570_1361_9_constraint_nail_02 phys_genericconstraint 11570_1361_9_nail_02 11570_1361_9_wooden_board LLLLLL
            11570_1570_10_board_constraint_01 phys_genericconstraint 11570_1570_10_wooden_board - LLLFLL
            11570_1570_10_board_constraint_02 phys_genericconstraint 11570_1570_10_wooden_board - LLLFLL
            11570_1570_10_constraint_01 phys_genericconstraint 11570_1570_10_wooden_board - LLLFLL
            11570_1570_10_constraint_nail_01 phys_genericconstraint 11570_1570_10_nail_01 11570_1570_10_wooden_board LLLLLL
            11570_1570_10_constraint_nail_02 phys_genericconstraint 11570_1570_10_nail_02 11570_1570_10_wooden_board LLLLLL
            11570_1570_11_board_constraint_01 phys_genericconstraint 11570_1570_11_wooden_board - LLLFLL
            11570_1570_11_board_constraint_02 phys_genericconstraint 11570_1570_11_wooden_board - LLLFLL
            11570_1570_11_constraint_01 phys_genericconstraint 11570_1570_11_wooden_board - LLLFLL
            11570_1570_11_constraint_nail_01 phys_genericconstraint 11570_1570_11_nail_01 11570_1570_11_wooden_board LLLLLL
            11570_1570_11_constraint_nail_02 phys_genericconstraint 11570_1570_11_nail_02 11570_1570_11_wooden_board LLLLLL
            11570_1570_5_board_constraint_01 phys_genericconstraint 11570_1570_5_wooden_board - LLLFLL
            11570_1570_5_board_constraint_02 phys_genericconstraint 11570_1570_5_wooden_board - LLLFLL
            11570_1570_5_constraint_01 phys_genericconstraint 11570_1570_5_wooden_board - LLLFLL
            11570_1570_5_constraint_nail_01 phys_genericconstraint 11570_1570_5_nail_01 11570_1570_5_wooden_board LLLLLL
            11570_1570_5_constraint_nail_02 phys_genericconstraint 11570_1570_5_nail_02 11570_1570_5_wooden_board LLLLLL
            11570_1570_6_board_constraint_01 phys_genericconstraint 11570_1570_6_wooden_board - LLLFLL
            11570_1570_6_board_constraint_02 phys_genericconstraint 11570_1570_6_wooden_board - LLLFLL
            11570_1570_6_constraint_01 phys_genericconstraint 11570_1570_6_wooden_board - LLLFLL
            11570_1570_6_constraint_nail_01 phys_genericconstraint 11570_1570_6_nail_01 11570_1570_6_wooden_board LLLLLL
            11570_1570_6_constraint_nail_02 phys_genericconstraint 11570_1570_6_nail_02 11570_1570_6_wooden_board LLLLLL
            11570_1570_8_board_constraint_01 phys_genericconstraint 11570_1570_8_wooden_board - LLLFLL
            11570_1570_8_board_constraint_02 phys_genericconstraint 11570_1570_8_wooden_board - LLLFLL
            11570_1570_8_constraint_01 phys_genericconstraint 11570_1570_8_wooden_board - LLLFLL
            11570_1570_8_constraint_nail_01 phys_genericconstraint 11570_1570_8_nail_01 11570_1570_8_wooden_board LLLLLL
            11570_1570_8_constraint_nail_02 phys_genericconstraint 11570_1570_8_nail_02 11570_1570_8_wooden_board LLLLLL
            11570_1570_9_board_constraint_01 phys_genericconstraint 11570_1570_9_wooden_board - LLLFLL
            11570_1570_9_board_constraint_02 phys_genericconstraint 11570_1570_9_wooden_board - LLLFLL
            11570_1570_9_constraint_01 phys_genericconstraint 11570_1570_9_wooden_board - LLLFLL
            11570_1570_9_constraint_nail_01 phys_genericconstraint 11570_1570_9_nail_01 11570_1570_9_wooden_board LLLLLL
            11570_1570_9_constraint_nail_02 phys_genericconstraint 11570_1570_9_nail_02 11570_1570_9_wooden_board LLLLLL
            11571_2190_10_board_constraint_01 phys_genericconstraint 11571_2190_10_wooden_board - LLLFLL
            11571_2190_10_board_constraint_02 phys_genericconstraint 11571_2190_10_wooden_board - LLLFLL
            11571_2190_10_constraint_01 phys_genericconstraint 11571_2190_10_wooden_board - LLLFLL
            11571_2190_10_constraint_nail_01 phys_genericconstraint 11571_2190_10_nail_01 11571_2190_10_wooden_board LLLLLL
            11571_2190_10_constraint_nail_02 phys_genericconstraint 11571_2190_10_nail_02 11571_2190_10_wooden_board LLLLLL
            11571_2190_11_board_constraint_01 phys_genericconstraint 11571_2190_11_wooden_board - LLLFLL
            11571_2190_11_board_constraint_02 phys_genericconstraint 11571_2190_11_wooden_board - LLLFLL
            11571_2190_11_constraint_01 phys_genericconstraint 11571_2190_11_wooden_board - LLLFLL
            11571_2190_11_constraint_nail_01 phys_genericconstraint 11571_2190_11_nail_01 11571_2190_11_wooden_board LLLLLL
            11571_2190_11_constraint_nail_02 phys_genericconstraint 11571_2190_11_nail_02 11571_2190_11_wooden_board LLLLLL
            11571_2190_5_board_constraint_01 phys_genericconstraint 11571_2190_5_wooden_board - LLLFLL
            11571_2190_5_board_constraint_02 phys_genericconstraint 11571_2190_5_wooden_board - LLLFLL
            11571_2190_5_constraint_01 phys_genericconstraint 11571_2190_5_wooden_board - LLLFLL
            11571_2190_5_constraint_nail_01 phys_genericconstraint 11571_2190_5_nail_01 11571_2190_5_wooden_board LLLLLL
            11571_2190_5_constraint_nail_02 phys_genericconstraint 11571_2190_5_nail_02 11571_2190_5_wooden_board LLLLLL
            11571_2190_6_board_constraint_01 phys_genericconstraint 11571_2190_6_wooden_board - LLLFLL
            11571_2190_6_board_constraint_02 phys_genericconstraint 11571_2190_6_wooden_board - LLLFLL
            11571_2190_6_constraint_01 phys_genericconstraint 11571_2190_6_wooden_board - LLLFLL
            11571_2190_6_constraint_nail_01 phys_genericconstraint 11571_2190_6_nail_01 11571_2190_6_wooden_board LLLLLL
            11571_2190_6_constraint_nail_02 phys_genericconstraint 11571_2190_6_nail_02 11571_2190_6_wooden_board LLLLLL
            11571_2190_8_board_constraint_01 phys_genericconstraint 11571_2190_8_wooden_board - LLLFLL
            11571_2190_8_board_constraint_02 phys_genericconstraint 11571_2190_8_wooden_board - LLLFLL
            11571_2190_8_constraint_01 phys_genericconstraint 11571_2190_8_wooden_board - LLLFLL
            11571_2190_8_constraint_nail_01 phys_genericconstraint 11571_2190_8_nail_01 11571_2190_8_wooden_board LLLLLL
            11571_2190_8_constraint_nail_02 phys_genericconstraint 11571_2190_8_nail_02 11571_2190_8_wooden_board LLLLLL
            11571_2190_9_board_constraint_01 phys_genericconstraint 11571_2190_9_wooden_board - LLLFLL
            11571_2190_9_board_constraint_02 phys_genericconstraint 11571_2190_9_wooden_board - LLLFLL
            11571_2190_9_constraint_01 phys_genericconstraint 11571_2190_9_wooden_board - LLLFLL
            11571_2190_9_constraint_nail_01 phys_genericconstraint 11571_2190_9_nail_01 11571_2190_9_wooden_board LLLLLL
            11571_2190_9_constraint_nail_02 phys_genericconstraint 11571_2190_9_nail_02 11571_2190_9_wooden_board LLLLLL
            11571_2294_10_board_constraint_01 phys_genericconstraint 11571_2294_10_wooden_board - LLLFLL
            11571_2294_10_board_constraint_02 phys_genericconstraint 11571_2294_10_wooden_board - LLLFLL
            11571_2294_10_constraint_01 phys_genericconstraint 11571_2294_10_wooden_board - LLLFLL
            11571_2294_10_constraint_nail_01 phys_genericconstraint 11571_2294_10_nail_01 11571_2294_10_wooden_board LLLLLL
            11571_2294_10_constraint_nail_02 phys_genericconstraint 11571_2294_10_nail_02 11571_2294_10_wooden_board LLLLLL
            11571_2294_11_board_constraint_01 phys_genericconstraint 11571_2294_11_wooden_board - LLLFLL
            11571_2294_11_board_constraint_02 phys_genericconstraint 11571_2294_11_wooden_board - LLLFLL
            11571_2294_11_constraint_01 phys_genericconstraint 11571_2294_11_wooden_board - LLLFLL
            11571_2294_11_constraint_nail_01 phys_genericconstraint 11571_2294_11_nail_01 11571_2294_11_wooden_board LLLLLL
            11571_2294_11_constraint_nail_02 phys_genericconstraint 11571_2294_11_nail_02 11571_2294_11_wooden_board LLLLLL
            11571_2294_5_board_constraint_01 phys_genericconstraint 11571_2294_5_wooden_board - LLLFLL
            11571_2294_5_board_constraint_02 phys_genericconstraint 11571_2294_5_wooden_board - LLLFLL
            11571_2294_5_constraint_01 phys_genericconstraint 11571_2294_5_wooden_board - LLLFLL
            11571_2294_5_constraint_nail_01 phys_genericconstraint 11571_2294_5_nail_01 11571_2294_5_wooden_board LLLLLL
            11571_2294_5_constraint_nail_02 phys_genericconstraint 11571_2294_5_nail_02 11571_2294_5_wooden_board LLLLLL
            11571_2294_6_board_constraint_01 phys_genericconstraint 11571_2294_6_wooden_board - LLLFLL
            11571_2294_6_board_constraint_02 phys_genericconstraint 11571_2294_6_wooden_board - LLLFLL
            11571_2294_6_constraint_01 phys_genericconstraint 11571_2294_6_wooden_board - LLLFLL
            11571_2294_6_constraint_nail_01 phys_genericconstraint 11571_2294_6_nail_01 11571_2294_6_wooden_board LLLLLL
            11571_2294_6_constraint_nail_02 phys_genericconstraint 11571_2294_6_nail_02 11571_2294_6_wooden_board LLLLLL
            11571_2294_8_board_constraint_01 phys_genericconstraint 11571_2294_8_wooden_board - LLLFLL
            11571_2294_8_board_constraint_02 phys_genericconstraint 11571_2294_8_wooden_board - LLLFLL
            11571_2294_8_constraint_01 phys_genericconstraint 11571_2294_8_wooden_board - LLLFLL
            11571_2294_8_constraint_nail_01 phys_genericconstraint 11571_2294_8_nail_01 11571_2294_8_wooden_board LLLLLL
            11571_2294_8_constraint_nail_02 phys_genericconstraint 11571_2294_8_nail_02 11571_2294_8_wooden_board LLLLLL
            11571_2294_9_board_constraint_01 phys_genericconstraint 11571_2294_9_wooden_board - LLLFLL
            11571_2294_9_board_constraint_02 phys_genericconstraint 11571_2294_9_wooden_board - LLLFLL
            11571_2294_9_constraint_01 phys_genericconstraint 11571_2294_9_wooden_board - LLLFLL
            11571_2294_9_constraint_nail_01 phys_genericconstraint 11571_2294_9_nail_01 11571_2294_9_wooden_board LLLLLL
            11571_2294_9_constraint_nail_02 phys_genericconstraint 11571_2294_9_nail_02 11571_2294_9_wooden_board LLLLLL
            2679_3129_10_board_constraint_01 phys_genericconstraint 2679_3129_10_wooden_board - LLLFLL
            2679_3129_10_board_constraint_02 phys_genericconstraint 2679_3129_10_wooden_board - LLLFLL
            2679_3129_10_constraint_01 phys_genericconstraint 2679_3129_10_wooden_board - LLLFLL
            2679_3129_10_constraint_nail_01 phys_genericconstraint 2679_3129_10_nail_01 2679_3129_10_wooden_board LLLLLL
            2679_3129_10_constraint_nail_02 phys_genericconstraint 2679_3129_10_nail_02 2679_3129_10_wooden_board LLLLLL
            2679_3129_11_board_constraint_01 phys_genericconstraint 2679_3129_11_wooden_board - LLLFLL
            2679_3129_11_board_constraint_02 phys_genericconstraint 2679_3129_11_wooden_board - LLLFLL
            2679_3129_11_constraint_01 phys_genericconstraint 2679_3129_11_wooden_board - LLLFLL
            2679_3129_11_constraint_nail_01 phys_genericconstraint 2679_3129_11_nail_01 2679_3129_11_wooden_board LLLLLL
            2679_3129_11_constraint_nail_02 phys_genericconstraint 2679_3129_11_nail_02 2679_3129_11_wooden_board LLLLLL
            2679_3129_5_board_constraint_01 phys_genericconstraint 2679_3129_5_wooden_board - LLLFLL
            2679_3129_5_board_constraint_02 phys_genericconstraint 2679_3129_5_wooden_board - LLLFLL
            2679_3129_5_constraint_01 phys_genericconstraint 2679_3129_5_wooden_board - LLLFLL
            2679_3129_5_constraint_nail_01 phys_genericconstraint 2679_3129_5_nail_01 2679_3129_5_wooden_board LLLLLL
            2679_3129_5_constraint_nail_02 phys_genericconstraint 2679_3129_5_nail_02 2679_3129_5_wooden_board LLLLLL
            2679_3129_6_board_constraint_01 phys_genericconstraint 2679_3129_6_wooden_board - LLLFLL
            2679_3129_6_board_constraint_02 phys_genericconstraint 2679_3129_6_wooden_board - LLLFLL
            2679_3129_6_constraint_01 phys_genericconstraint 2679_3129_6_wooden_board - LLLFLL
            2679_3129_6_constraint_nail_01 phys_genericconstraint 2679_3129_6_nail_01 2679_3129_6_wooden_board LLLLLL
            2679_3129_6_constraint_nail_02 phys_genericconstraint 2679_3129_6_nail_02 2679_3129_6_wooden_board LLLLLL
            2679_3129_8_board_constraint_01 phys_genericconstraint 2679_3129_8_wooden_board - LLLFLL
            2679_3129_8_board_constraint_02 phys_genericconstraint 2679_3129_8_wooden_board - LLLFLL
            2679_3129_8_constraint_01 phys_genericconstraint 2679_3129_8_wooden_board - LLLFLL
            2679_3129_8_constraint_nail_01 phys_genericconstraint 2679_3129_8_nail_01 2679_3129_8_wooden_board LLLLLL
            2679_3129_8_constraint_nail_02 phys_genericconstraint 2679_3129_8_nail_02 2679_3129_8_wooden_board LLLLLL
            2679_3129_9_board_constraint_01 phys_genericconstraint 2679_3129_9_wooden_board - LLLFLL
            2679_3129_9_board_constraint_02 phys_genericconstraint 2679_3129_9_wooden_board - LLLFLL
            2679_3129_9_constraint_01 phys_genericconstraint 2679_3129_9_wooden_board - LLLFLL
            2679_3129_9_constraint_nail_01 phys_genericconstraint 2679_3129_9_nail_01 2679_3129_9_wooden_board LLLLLL
            2679_3129_9_constraint_nail_02 phys_genericconstraint 2679_3129_9_nail_02 2679_3129_9_wooden_board LLLLLL
            2679_3280_10_board_constraint_01 phys_genericconstraint 2679_3280_10_wooden_board - LLLFLL
            2679_3280_10_board_constraint_02 phys_genericconstraint 2679_3280_10_wooden_board - LLLFLL
            2679_3280_10_constraint_01 phys_genericconstraint 2679_3280_10_wooden_board - LLLFLL
            2679_3280_10_constraint_nail_01 phys_genericconstraint 2679_3280_10_nail_01 2679_3280_10_wooden_board LLLLLL
            2679_3280_10_constraint_nail_02 phys_genericconstraint 2679_3280_10_nail_02 2679_3280_10_wooden_board LLLLLL
            2679_3280_11_board_constraint_01 phys_genericconstraint 2679_3280_11_wooden_board - LLLFLL
            2679_3280_11_board_constraint_02 phys_genericconstraint 2679_3280_11_wooden_board - LLLFLL
            2679_3280_11_constraint_01 phys_genericconstraint 2679_3280_11_wooden_board - LLLFLL
            2679_3280_11_constraint_nail_01 phys_genericconstraint 2679_3280_11_nail_01 2679_3280_11_wooden_board LLLLLL
            2679_3280_11_constraint_nail_02 phys_genericconstraint 2679_3280_11_nail_02 2679_3280_11_wooden_board LLLLLL
            2679_3280_5_board_constraint_01 phys_genericconstraint 2679_3280_5_wooden_board - LLLFLL
            2679_3280_5_board_constraint_02 phys_genericconstraint 2679_3280_5_wooden_board - LLLFLL
            2679_3280_5_constraint_01 phys_genericconstraint 2679_3280_5_wooden_board - LLLFLL
            2679_3280_5_constraint_nail_01 phys_genericconstraint 2679_3280_5_nail_01 2679_3280_5_wooden_board LLLLLL
            2679_3280_5_constraint_nail_02 phys_genericconstraint 2679_3280_5_nail_02 2679_3280_5_wooden_board LLLLLL
            2679_3280_6_board_constraint_01 phys_genericconstraint 2679_3280_6_wooden_board - LLLFLL
            2679_3280_6_board_constraint_02 phys_genericconstraint 2679_3280_6_wooden_board - LLLFLL
            2679_3280_6_constraint_01 phys_genericconstraint 2679_3280_6_wooden_board - LLLFLL
            2679_3280_6_constraint_nail_01 phys_genericconstraint 2679_3280_6_nail_01 2679_3280_6_wooden_board LLLLLL
            2679_3280_6_constraint_nail_02 phys_genericconstraint 2679_3280_6_nail_02 2679_3280_6_wooden_board LLLLLL
            2679_3280_8_board_constraint_01 phys_genericconstraint 2679_3280_8_wooden_board - LLLFLL
            2679_3280_8_board_constraint_02 phys_genericconstraint 2679_3280_8_wooden_board - LLLFLL
            2679_3280_8_constraint_01 phys_genericconstraint 2679_3280_8_wooden_board - LLLFLL
            2679_3280_8_constraint_nail_01 phys_genericconstraint 2679_3280_8_nail_01 2679_3280_8_wooden_board LLLLLL
            2679_3280_8_constraint_nail_02 phys_genericconstraint 2679_3280_8_nail_02 2679_3280_8_wooden_board LLLLLL
            2679_3280_9_board_constraint_01 phys_genericconstraint 2679_3280_9_wooden_board - LLLFLL
            2679_3280_9_board_constraint_02 phys_genericconstraint 2679_3280_9_wooden_board - LLLFLL
            2679_3280_9_constraint_01 phys_genericconstraint 2679_3280_9_wooden_board - LLLFLL
            2679_3280_9_constraint_nail_01 phys_genericconstraint 2679_3280_9_nail_01 2679_3280_9_wooden_board LLLLLL
            2679_3280_9_constraint_nail_02 phys_genericconstraint 2679_3280_9_nail_02 2679_3280_9_wooden_board LLLLLL
            2679_3283_10_board_constraint_01 phys_genericconstraint 2679_3283_10_wooden_board - LLLFLL
            2679_3283_10_board_constraint_02 phys_genericconstraint 2679_3283_10_wooden_board - LLLFLL
            2679_3283_10_constraint_01 phys_genericconstraint 2679_3283_10_wooden_board - LLLFLL
            2679_3283_10_constraint_nail_01 phys_genericconstraint 2679_3283_10_nail_01 2679_3283_10_wooden_board LLLLLL
            2679_3283_10_constraint_nail_02 phys_genericconstraint 2679_3283_10_nail_02 2679_3283_10_wooden_board LLLLLL
            2679_3283_11_board_constraint_01 phys_genericconstraint 2679_3283_11_wooden_board - LLLFLL
            2679_3283_11_board_constraint_02 phys_genericconstraint 2679_3283_11_wooden_board - LLLFLL
            2679_3283_11_constraint_01 phys_genericconstraint 2679_3283_11_wooden_board - LLLFLL
            2679_3283_11_constraint_nail_01 phys_genericconstraint 2679_3283_11_nail_01 2679_3283_11_wooden_board LLLLLL
            2679_3283_11_constraint_nail_02 phys_genericconstraint 2679_3283_11_nail_02 2679_3283_11_wooden_board LLLLLL
            2679_3283_5_board_constraint_01 phys_genericconstraint 2679_3283_5_wooden_board - LLLFLL
            2679_3283_5_board_constraint_02 phys_genericconstraint 2679_3283_5_wooden_board - LLLFLL
            2679_3283_5_constraint_01 phys_genericconstraint 2679_3283_5_wooden_board - LLLFLL
            2679_3283_5_constraint_nail_01 phys_genericconstraint 2679_3283_5_nail_01 2679_3283_5_wooden_board LLLLLL
            2679_3283_5_constraint_nail_02 phys_genericconstraint 2679_3283_5_nail_02 2679_3283_5_wooden_board LLLLLL
            2679_3283_6_board_constraint_01 phys_genericconstraint 2679_3283_6_wooden_board - LLLFLL
            2679_3283_6_board_constraint_02 phys_genericconstraint 2679_3283_6_wooden_board - LLLFLL
            2679_3283_6_constraint_01 phys_genericconstraint 2679_3283_6_wooden_board - LLLFLL
            2679_3283_6_constraint_nail_01 phys_genericconstraint 2679_3283_6_nail_01 2679_3283_6_wooden_board LLLLLL
            2679_3283_6_constraint_nail_02 phys_genericconstraint 2679_3283_6_nail_02 2679_3283_6_wooden_board LLLLLL
            2679_3283_8_board_constraint_01 phys_genericconstraint 2679_3283_8_wooden_board - LLLFLL
            2679_3283_8_board_constraint_02 phys_genericconstraint 2679_3283_8_wooden_board - LLLFLL
            2679_3283_8_constraint_01 phys_genericconstraint 2679_3283_8_wooden_board - LLLFLL
            2679_3283_8_constraint_nail_01 phys_genericconstraint 2679_3283_8_nail_01 2679_3283_8_wooden_board LLLLLL
            2679_3283_8_constraint_nail_02 phys_genericconstraint 2679_3283_8_nail_02 2679_3283_8_wooden_board LLLLLL
            2679_3283_9_board_constraint_01 phys_genericconstraint 2679_3283_9_wooden_board - LLLFLL
            2679_3283_9_board_constraint_02 phys_genericconstraint 2679_3283_9_wooden_board - LLLFLL
            2679_3283_9_constraint_01 phys_genericconstraint 2679_3283_9_wooden_board - LLLFLL
            2679_3283_9_constraint_nail_01 phys_genericconstraint 2679_3283_9_nail_01 2679_3283_9_wooden_board LLLLLL
            2679_3283_9_constraint_nail_02 phys_genericconstraint 2679_3283_9_nail_02 2679_3283_9_wooden_board LLLLLL
            2679_3690_10_board_constraint_01 phys_genericconstraint 2679_3690_10_wooden_board - LLLFLL
            2679_3690_10_board_constraint_02 phys_genericconstraint 2679_3690_10_wooden_board - LLLFLL
            2679_3690_10_constraint_01 phys_genericconstraint 2679_3690_10_wooden_board - LLLFLL
            2679_3690_10_constraint_nail_01 phys_genericconstraint 2679_3690_10_nail_01 2679_3690_10_wooden_board LLLLLL
            2679_3690_10_constraint_nail_02 phys_genericconstraint 2679_3690_10_nail_02 2679_3690_10_wooden_board LLLLLL
            2679_3690_11_board_constraint_01 phys_genericconstraint 2679_3690_11_wooden_board - LLLFLL
            2679_3690_11_board_constraint_02 phys_genericconstraint 2679_3690_11_wooden_board - LLLFLL
            2679_3690_11_constraint_01 phys_genericconstraint 2679_3690_11_wooden_board - LLLFLL
            2679_3690_11_constraint_nail_01 phys_genericconstraint 2679_3690_11_nail_01 2679_3690_11_wooden_board LLLLLL
            2679_3690_11_constraint_nail_02 phys_genericconstraint 2679_3690_11_nail_02 2679_3690_11_wooden_board LLLLLL
            2679_3690_5_board_constraint_01 phys_genericconstraint 2679_3690_5_wooden_board - LLLFLL
            2679_3690_5_board_constraint_02 phys_genericconstraint 2679_3690_5_wooden_board - LLLFLL
            2679_3690_5_constraint_01 phys_genericconstraint 2679_3690_5_wooden_board - LLLFLL
            2679_3690_5_constraint_nail_01 phys_genericconstraint 2679_3690_5_nail_01 2679_3690_5_wooden_board LLLLLL
            2679_3690_5_constraint_nail_02 phys_genericconstraint 2679_3690_5_nail_02 2679_3690_5_wooden_board LLLLLL
            2679_3690_6_board_constraint_01 phys_genericconstraint 2679_3690_6_wooden_board - LLLFLL
            2679_3690_6_board_constraint_02 phys_genericconstraint 2679_3690_6_wooden_board - LLLFLL
            2679_3690_6_constraint_01 phys_genericconstraint 2679_3690_6_wooden_board - LLLFLL
            2679_3690_6_constraint_nail_01 phys_genericconstraint 2679_3690_6_nail_01 2679_3690_6_wooden_board LLLLLL
            2679_3690_6_constraint_nail_02 phys_genericconstraint 2679_3690_6_nail_02 2679_3690_6_wooden_board LLLLLL
            2679_3690_8_board_constraint_01 phys_genericconstraint 2679_3690_8_wooden_board - LLLFLL
            2679_3690_8_board_constraint_02 phys_genericconstraint 2679_3690_8_wooden_board - LLLFLL
            2679_3690_8_constraint_01 phys_genericconstraint 2679_3690_8_wooden_board - LLLFLL
            2679_3690_8_constraint_nail_01 phys_genericconstraint 2679_3690_8_nail_01 2679_3690_8_wooden_board LLLLLL
            2679_3690_8_constraint_nail_02 phys_genericconstraint 2679_3690_8_nail_02 2679_3690_8_wooden_board LLLLLL
            2679_3690_9_board_constraint_01 phys_genericconstraint 2679_3690_9_wooden_board - LLLFLL
            2679_3690_9_board_constraint_02 phys_genericconstraint 2679_3690_9_wooden_board - LLLFLL
            2679_3690_9_constraint_01 phys_genericconstraint 2679_3690_9_wooden_board - LLLFLL
            2679_3690_9_constraint_nail_01 phys_genericconstraint 2679_3690_9_nail_01 2679_3690_9_wooden_board LLLLLL
            2679_3690_9_constraint_nail_02 phys_genericconstraint 2679_3690_9_nail_02 2679_3690_9_wooden_board LLLLLL
            2679_6516_10_board_constraint_01 phys_genericconstraint 2679_6516_10_wooden_board - LLLFLL
            2679_6516_10_board_constraint_02 phys_genericconstraint 2679_6516_10_wooden_board - LLLFLL
            2679_6516_10_constraint_01 phys_genericconstraint 2679_6516_10_wooden_board - LLLFLL
            2679_6516_10_constraint_nail_01 phys_genericconstraint 2679_6516_10_nail_01 2679_6516_10_wooden_board LLLLLL
            2679_6516_10_constraint_nail_02 phys_genericconstraint 2679_6516_10_nail_02 2679_6516_10_wooden_board LLLLLL
            2679_6516_11_board_constraint_01 phys_genericconstraint 2679_6516_11_wooden_board - LLLFLL
            2679_6516_11_board_constraint_02 phys_genericconstraint 2679_6516_11_wooden_board - LLLFLL
            2679_6516_11_constraint_01 phys_genericconstraint 2679_6516_11_wooden_board - LLLFLL
            2679_6516_11_constraint_nail_01 phys_genericconstraint 2679_6516_11_nail_01 2679_6516_11_wooden_board LLLLLL
            2679_6516_11_constraint_nail_02 phys_genericconstraint 2679_6516_11_nail_02 2679_6516_11_wooden_board LLLLLL
            2679_6516_5_board_constraint_01 phys_genericconstraint 2679_6516_5_wooden_board - LLLFLL
            2679_6516_5_board_constraint_02 phys_genericconstraint 2679_6516_5_wooden_board - LLLFLL
            2679_6516_5_constraint_01 phys_genericconstraint 2679_6516_5_wooden_board - LLLFLL
            2679_6516_5_constraint_nail_01 phys_genericconstraint 2679_6516_5_nail_01 2679_6516_5_wooden_board LLLLLL
            2679_6516_5_constraint_nail_02 phys_genericconstraint 2679_6516_5_nail_02 2679_6516_5_wooden_board LLLLLL
            2679_6516_6_board_constraint_01 phys_genericconstraint 2679_6516_6_wooden_board - LLLFLL
            2679_6516_6_board_constraint_02 phys_genericconstraint 2679_6516_6_wooden_board - LLLFLL
            2679_6516_6_constraint_01 phys_genericconstraint 2679_6516_6_wooden_board - LLLFLL
            2679_6516_6_constraint_nail_01 phys_genericconstraint 2679_6516_6_nail_01 2679_6516_6_wooden_board LLLLLL
            2679_6516_6_constraint_nail_02 phys_genericconstraint 2679_6516_6_nail_02 2679_6516_6_wooden_board LLLLLL
            2679_6516_8_board_constraint_01 phys_genericconstraint 2679_6516_8_wooden_board - LLLFLL
            2679_6516_8_board_constraint_02 phys_genericconstraint 2679_6516_8_wooden_board - LLLFLL
            2679_6516_8_constraint_01 phys_genericconstraint 2679_6516_8_wooden_board - LLLFLL
            2679_6516_8_constraint_nail_01 phys_genericconstraint 2679_6516_8_nail_01 2679_6516_8_wooden_board LLLLLL
            2679_6516_8_constraint_nail_02 phys_genericconstraint 2679_6516_8_nail_02 2679_6516_8_wooden_board LLLLLL
            2679_6516_9_board_constraint_01 phys_genericconstraint 2679_6516_9_wooden_board - LLLFLL
            2679_6516_9_board_constraint_02 phys_genericconstraint 2679_6516_9_wooden_board - LLLFLL
            2679_6516_9_constraint_01 phys_genericconstraint 2679_6516_9_wooden_board - LLLFLL
            2679_6516_9_constraint_nail_01 phys_genericconstraint 2679_6516_9_nail_01 2679_6516_9_wooden_board LLLLLL
            2679_6516_9_constraint_nail_02 phys_genericconstraint 2679_6516_9_nail_02 2679_6516_9_wooden_board LLLLLL
            2679_6790_board_constraint_01 phys_genericconstraint 2679_6790_wooden_board - LLLFLL
            2679_6790_board_constraint_02 phys_genericconstraint 2679_6790_wooden_board - LLLFLL
            2679_6790_constraint_01 phys_genericconstraint 2679_6790_wooden_board - LLLFLL
            2679_6790_constraint_nail_01 phys_genericconstraint 2679_6790_nail_01 2679_6790_wooden_board LLLLLL
            2679_6790_constraint_nail_02 phys_genericconstraint 2679_6790_nail_02 2679_6790_wooden_board LLLLLL
            2679_6791_board_constraint_01 phys_genericconstraint 2679_6791_wooden_board - LLLFLL
            2679_6791_board_constraint_02 phys_genericconstraint 2679_6791_wooden_board - LLLFLL
            2679_6791_constraint_01 phys_genericconstraint 2679_6791_wooden_board - LLLFLL
            2679_6791_constraint_nail_01 phys_genericconstraint 2679_6791_nail_01 2679_6791_wooden_board LLLLLL
            2679_6791_constraint_nail_02 phys_genericconstraint 2679_6791_nail_02 2679_6791_wooden_board LLLLLL
            2679_6792_board_constraint_01 phys_genericconstraint 2679_6792_wooden_board - LLLFLL
            2679_6792_board_constraint_02 phys_genericconstraint 2679_6792_wooden_board - LLLFLL
            2679_6792_constraint_01 phys_genericconstraint 2679_6792_wooden_board - LLLFLL
            2679_6792_constraint_nail_01 phys_genericconstraint 2679_6792_nail_01 2679_6792_wooden_board LLLLLL
            2679_6792_constraint_nail_02 phys_genericconstraint 2679_6792_nail_02 2679_6792_wooden_board LLLLLL
            2679_6793_board_constraint_01 phys_genericconstraint 2679_6793_wooden_board - LLLFLL
            2679_6793_board_constraint_02 phys_genericconstraint 2679_6793_wooden_board - LLLFLL
            2679_6793_constraint_01 phys_genericconstraint 2679_6793_wooden_board - LLLFLL
            2679_6793_constraint_nail_01 phys_genericconstraint 2679_6793_nail_01 2679_6793_wooden_board LLLLLL
            2679_6793_constraint_nail_02 phys_genericconstraint 2679_6793_nail_02 2679_6793_wooden_board LLLLLL
            2679_6794_board_constraint_01 phys_genericconstraint 2679_6794_wooden_board - LLLFLL
            2679_6794_board_constraint_02 phys_genericconstraint 2679_6794_wooden_board - LLLFLL
            2679_6794_constraint_01 phys_genericconstraint 2679_6794_wooden_board - LLLFLL
            2679_6794_constraint_nail_01 phys_genericconstraint 2679_6794_nail_01 2679_6794_wooden_board LLLLLL
            2679_6794_constraint_nail_02 phys_genericconstraint 2679_6794_nail_02 2679_6794_wooden_board LLLLLL
            2679_6795_board_constraint_01 phys_genericconstraint 2679_6795_wooden_board - LLLFLL
            2679_6795_board_constraint_02 phys_genericconstraint 2679_6795_wooden_board - LLLFLL
            2679_6795_constraint_01 phys_genericconstraint 2679_6795_wooden_board - LLLFLL
            2679_6795_constraint_nail_01 phys_genericconstraint 2679_6795_nail_01 2679_6795_wooden_board LLLLLL
            2679_6795_constraint_nail_02 phys_genericconstraint 2679_6795_nail_02 2679_6795_wooden_board LLLLLL
            constraint_zombie_syringe_01 phys_ballsocket hanging_zombie_syringe_anchor zombie_syringe_01 -
        ]],
},
triggers = {
    a1_intro_world = [[
            205_2653_elevator_physics_door2_trigger_205_2653_78 no
            205_2653_elevator_physics_door_trigger_205_2653_76 no
            273_3358_elevator_physics_door2_trigger_273_3358_78 no
            273_3358_elevator_physics_door_trigger_273_3358_76 no
            273_3620_trigger_pigeon_beer_garden_c_phys_273_3620_33 no
            51_trigger_kill_pigeons_3_51_5324 act OnTrigger,Kill,-,0
            563_vent_door_trigger_563_1079 no
            citizen_trigger_273_4072_764 no
            metrocop_trigger_273_4072_759 no
            trigger_cantouch_205_4012_95 no
            unnamed_205_2605 no
            unnamed_205_8072 no
            unnamed_273_3632 act OnTrigger,kill,-,0
        ]],
    a1_intro_world_2 = [[
            10550_slide_bottom_trigger_10550_4 no
            10550_slide_middle_trigger_10550_5 no
            10550_slide_top_trigger_10550_7 no
            ammo_clip_trigger_621_2249_545 no
            ammo_clip_trigger_621_2249_722 no
            car_clip_trigger_621_2249_610 no
            clip_detection_trigger_3482 no
            figure_trigger_621_2249_528 no
            garage_car_clip_trigger_13875 no
            locker_prop_trigger_621_6515 no
            pistol_clip_backup_trigger_621_2249_733 no
            trigger_carousel_stop_3616_470 no
            trigger_map_achievement_621_2249_539 no
            trigger_map_figure_621_2249_226 no
            trigger_open_gate_3616_263 no
            trigger_open_gate_a_3616_267 no
            trigger_russell_geiger_621_2249_581 no
            trigger_russell_physics_621_2249_488 no
            unnamed_13948_111 no
            unnamed_621_2249_505 no
            van_street_trigger_11228_273 no
        ]],
    a2_drainage = [[
            2678_5019_teleport_clip_in_front_of_zombies_2678_5019_12 act OnTrigger,HLAMP_Teleport,2678_5019_teleport_player_away_from_zombie,0.1
            trigger_socket_3338_2774_4 no
            trigger_socket_wheel2_2678_6013 no
            tutorial_wheel2_side_trigger_a_2678_6021 no
            tutorial_wheel2_side_trigger_b_2678_6018 no
            tutorial_wheel2_side_trigger_c_2678_6023 no
            tutorial_wheel2_side_trigger_d_2678_6025 no
            tutorial_wheel_side_trigger_a_3338_2774_22 no
            tutorial_wheel_side_trigger_b_3338_2774_11 no
            tutorial_wheel_side_trigger_c_3338_2774_24 no
            tutorial_wheel_side_trigger_d_3338_2774_26 no
            unnamed_2678_5038 no
            unnamed_2678_5409 no
            unnamed_2678_5976 no
            unnamed_2678_5977 no
            unnamed_2678_5978 no
        ]],
    a2_headcrabs_tunnel = [[
            12712_trigger_vort_wheel_inserted_12712_1431 no
            12712_trigger_vort_wheel_removed_12712_1428 no
            12712_upper_shotgun_ammo_trigger_12712_1728 no
            8999_2020_teleport_clip_in_front_of_zombies_8999_2020_12 act OnTrigger,HLAMP_Teleport,8999_2020_teleport_player_away_from_zombie,0.1
            9658_118_powerunit_trigger_reviver_9658_118_63 no
            unnamed_12712_1711 no
            unnamed_12712_1712 no
            unnamed_12712_1714 no
            unnamed_12712_1726 no
            unnamed_12712_1730 no
            unnamed_12712_293_34 no
            unnamed_12712_301_34 no
            unnamed_12712_330_34 no
            unnamed_15210 no
            unnamed_9658_925 no
        ]],
    a2_hideout = [[
            2861_1542_938_trigger_eat_gland_2861_1542_938_4 no
            2861_1542_945_trigger_eat_gland_2861_1542_945_4 no
            2861_1542_946_trigger_eat_gland_2861_1542_946_4 no
            2861_1542_947_trigger_eat_gland_2861_1542_947_4 no
            2861_1542_948_trigger_eat_gland_2861_1542_948_4 no
            trigger_coop_door_10731 no
            trigger_eat_gland_2861_3819 no
            trigger_phys_flinch_2861_1542_885 no
            unnamed_2861_1542_974 no
        ]],
    a2_pistol = [[
            5432_teleport_clip_in_front_of_zombies_5432_37 act OnTrigger,HLAMP_Teleport,5432_teleport_player_away_from_zombie,0.1
            5434_teleport_clip_in_front_of_zombies_5434_37 act OnTrigger,HLAMP_Teleport,5434_teleport_player_away_from_zombie,0.1
            5435_teleport_clip_in_front_of_zombies_5435_37 act OnTrigger,HLAMP_Teleport,5435_teleport_player_away_from_zombie,0.1
            7836_teleport_clip_in_front_of_zombies_7836_37 act OnTrigger,HLAMP_Teleport,7836_teleport_player_away_from_zombie,0.1
            bsp_stair_animgraph_trigger_7604 no
            unnamed_5751_220 no
        ]],
    a2_quarantine_entrance = [[
            unnamed_18828 no
            unnamed_19417 no
            unnamed_27950 no
            unnamed_28452 no
            unnamed_28454 no
            unnamed_28456 no
            unnamed_28458 no
            unnamed_28486 no
            unnamed_3744 no
        ]],
    a2_train_yard = [[
            console_battery_respawn_trigger_5325_6475 no
            console_open_battery_trigger_5325_6122 no
            console_tank_respawn_trigger_5325_6473 no
            console_tank_trigger_5325_6016 no
            headcrab_kill_trigger_5325_5999 no
            train_track_physics_trigger_16073 no
            unnamed_2350 no
            unnamed_2353 no
            unnamed_2355 no
            unnamed_7414 no
        ]],
    a3_c17_processing_plant = [[
            1517_197_supp_intro_trigger_combine_arrived_1517_197_99 no
            1517_197_supp_intro_trigger_combine_remove_1517_197_101 no
            1517_3301_lift_logic_height_trigger_extended_1517_3301_34 no
            1517_3301_lift_logic_height_trigger_retracted_1517_3301_32 no
            1517_3301_lift_trigger_player_inside_1517_3301_11 act OnStartTouch,SetAnchorParent,1517_3301_lift_trigger_player_inside,0 OnEndTouch,ClearAnchorParent,-,0
            254_2183_1621_powerunit_trigger_reviver_254_2183_1621_63 no
            bsp_stair_animgraph_trigger_600_4682 no
            lift_button_box_trigger_release_1517_7681 no
            officer_intro_trigger_phys_1517_5440_20 no
            officer_intro_trigger_remove_npc_1517_5440_24 no
            pallet_trigger_extended_254_2183_2472 no
            pallet_trigger_retracted_254_2183_2229 no
            ragdoll_dangler_zombie_trigger_1519_2730 no
            resupply_battery_trigger_invalid_254_16839 no
            resupply_battery_trigger_invalid_vertical_254_16864 no
            scanner_return_door_clear_trigger_254_2183_3268 no
            scanner_return_door_clear_trigger_254_2183_3270 no
            unnamed_254_16963_103 no
            unnamed_600_2293 no
            unnamed_600_2755 no
            unnamed_600_4583 no
            vent_door_trigger_traversal_isOpen_1517_7591 no
        ]],
    a3_distillery = [[
            11478_6233_tutorial_wheel_side_trigger_a_11478_6233_445 no
            11478_6233_tutorial_wheel_side_trigger_a_11478_6233_446 no
            11479_trigger_bz_approaching_elevator_11479_1975 no
            11479_trigger_elevator_door_corpse_11479_2204 no
            11578_2131_powerunit_trigger_reviver_11578_2131_63 no
            11578_2132_powerunit_trigger_reviver_11578_2132_63 no
            11578_2133_powerunit_trigger_reviver_11578_2133_63 no
            11578_2547_barricade_bz_inside_trigger_11578_2547_166 no
            11578_2547_trigger_bz_door_fling_11578_2547_326 no
            11950_trigger_bz_approaching_elevator_11950_1975 no
            11950_trigger_elevator_door_corpse_11950_2204 no
            5628_2901_barricade_bz_inside_trigger_5628_2901_166 no
            5628_2901_trigger_bz_door_fling_5628_2901_326 no
            @trigger_barnacle_battery_respawn_11478_9664_149 no
            @trigger_barnacle_battery_respawn_11478_9664_221 no
            @trigger_barnacle_battery_respawn_11478_9664_461 no
            @trigger_barnacle_battery_respawn_11478_9664_469 no
            @trigger_barnacle_battery_respawn_11478_9664_477 no
            @trigger_barnacle_battery_respawn_11478_9664_485 no
            @trigger_barnacle_battery_respawn_11478_9664_493 no
            @trigger_clam_battery_respawn_11478_9664_101 no
            @trigger_clam_battery_respawn_11478_9664_217 no
            @trigger_clam_battery_respawn_11478_9664_457 no
            @trigger_clam_battery_respawn_11478_9664_465 no
            @trigger_clam_battery_respawn_11478_9664_473 no
            @trigger_clam_battery_respawn_11478_9664_481 no
            @trigger_clam_battery_respawn_11478_9664_489 no
            @trigger_crank_battery_respawn_11478_9664_177 no
            @trigger_crank_battery_respawn_11478_9664_219 no
            @trigger_crank_battery_respawn_11478_9664_459 no
            @trigger_crank_battery_respawn_11478_9664_467 no
            @trigger_crank_battery_respawn_11478_9664_475 no
            @trigger_crank_battery_respawn_11478_9664_483 no
            @trigger_crank_battery_respawn_11478_9664_491 no
            @trigger_crank_respawn_11478_9664_215 no
            @trigger_crank_respawn_11478_9664_455 no
            @trigger_crank_respawn_11478_9664_463 no
            @trigger_crank_respawn_11478_9664_471 no
            @trigger_crank_respawn_11478_9664_479 no
            @trigger_crank_respawn_11478_9664_487 no
            barricade_bz_inside_trigger_11460_2962_166 no
            compactor_bz_inside_trigger_11578_2635_166 no
            glass_shard_collection_trigger_11554_345_36 no
            glass_shard_collection_trigger_11554_345_39 no
            intro_bz_cheat_trigger_5628_3327 no
            snd_music_bz_walkin_trigger_6606_167 no
            snd_music_pit_opvar_enable_6606_212 no
            trigger_bz_door_bz_blocking_11578_2635_326 no
            trigger_bz_door_fling_11460_2962_326 no
            trigger_bz_headed_to_console_11578_6928 no
            trigger_bz_jostles_elevator_corpse_11553_4843 no
            trigger_compactor_destroy_prop_physics_11578_2635_584 no
            trigger_hazmat_crate_lid_11578_6683 no
            unnamed_11460_5078 no
            unnamed_11478_6233_208 no
            unnamed_11478_6233_265 no
            unnamed_11553_2944 no
            unnamed_11553_2946 no
            unnamed_11553_3060 no
            unnamed_11553_3079 no
            unnamed_11553_3146 no
            unnamed_11553_3356 no
            unnamed_11553_4170 no
            unnamed_11553_4867 no
        ]],
    a3_hotel_interior_rooftop = [[
            2_5851_powerunit_trigger_reviver_2_5851_63 no
            2_5859_powerunit_trigger_reviver_2_5859_63 no
            2_5861_powerunit_trigger_reviver_2_5861_63 no
            2_590_rev_arena_remove_npc_1_trigger_2_590_143 no
            2_590_rev_arena_remove_npc_2_trigger_2_590_140 no
            blackcrabarea_crabinbasement_trigger_351_683 no
            blackcrabarea_killall_trigger_351_16729 no
            blackcrabarea_killall_trigger_351_16731 no
            blackcrabarea_killall_trigger_351_16733 no
            blackcrabarea_killall_trigger_351_16735 no
            hcr_heart_invalid_pos_trigger_2_12872 no
            hcr_heart_invalid_pos_trigger_prevent_2_13050 no
            rapidfire_crate_ammogone_trigger_351_16813 no
            unnamed_1308_242 no
            unnamed_2_11745_35 no
            unnamed_2_11745_44 no
            unnamed_2_11745_52 no
            unnamed_2_11745_68 no
            unnamed_2_11745_70 no
            unnamed_2_11745_72 no
            unnamed_2_11745_74 no
            unnamed_2_11745_76 no
            unnamed_2_11745_78 no
            unnamed_2_11745_80 no
            unnamed_351_12 no
            unnamed_351_2741 no
            unnamed_351_2746 no
            unnamed_351_3927 no
            zombieparty_window_state_trigger_1308_3180 no
        ]],
    a3_hotel_lobby_basement = [[
            12_3451_powerunit_trigger_reviver_12_3451_63 no
            417_149_powerunit_trigger_reviver_417_149_63 no
            hcr_heart_invalid_pos_trigger_12_8102 no
            hcr_heart_invalid_pos_trigger_exit_12_8368 no
            hcr_heart_invalid_pos_trigger_exit_12_8370 no
            lobby_bar_combine_battery_replace_trigger_417_1768 no
            unnamed_12_4223 no
            unnamed_12_4227 no
            unnamed_12_7047 no
            unnamed_12_7656 no
            unnamed_12_7659 no
            unnamed_12_8193 no
            unnamed_12_8195 no
        ]],
    a3_hotel_street = [[
            167_18945_bridge_squad_trigger_remove_npcs_167_18945_2032 no
            2_7473_bsp_stair_animgraph_trigger_a_2_7473_555 no
            2_7473_bsp_stair_animgraph_trigger_b_2_7473_553 no
            bsp_stair_animgraph_trigger_c_2_12418 no
            console_selector_indicator_trigger_1_3315_16 no
            console_selector_indicator_trigger_2_3315_22 no
            console_selector_indicator_trigger_3_3315_24 no
            console_selector_indicator_trigger_4_3315_26 no
            console_selector_indicator_trigger_5_3315_28 no
            trap_phys_trigger_418_373 no
            trigger_player_on_elev_2_827_55 act OnStartTouch,SetAnchorParent,elev_base_ent,0 OnEndTouch,ClearAnchorParent,-,0
        ]],
    a3_hotel_underground_pit = [[
            1530_7473_bsp_stair_animgraph_trigger_a_1530_7473_555 no
            1530_7473_bsp_stair_animgraph_trigger_b_1530_7473_553 no
            2_203_elev_trigger_player_inside_2_203_66 act OnStartTouch,SetAnchorParent,2_203_elev_base_ent,0 OnEndTouch,ClearAnchorParent,-,0
            2_518_powerunit_trigger_reviver_2_518_63 no
            basement_trigger_cleanup_2_299 no
            bsp_stair_animgraph_trigger_2_8291 no
            bsp_stair_animgraph_trigger_c_1530_12418 no
            hcr_heart_invalid_pos_trigger_2_8674 no
        ]],
    a3_station_street = [[
            12_7473_bsp_stair_animgraph_trigger_a_12_7473_555 no
            12_7473_bsp_stair_animgraph_trigger_b_12_7473_553 no
            2860_window_sliding_trigger_2860_12 no
            2_8127_elev_trigger_player_inside_2_8127_58 act OnStartTouch,SetAnchorParent,2_8127_elev_base_ent,0 OnEndTouch,ClearAnchorParent,-,0
            bsp_stair_animgraph_trigger_c_12_12418 no
            control_door_1_key_trigger_illegal_pos_2_13068 no
            control_door_1_key_trigger_illegal_pos_2_13070 no
            control_door_1_key_trigger_illegal_pos_2_13072 no
            control_door_1_lock_trigger_2_8026 no
            control_door_1_lock_trigger_incorrect_2_8356 no
            control_door_2_lock_trigger_2_8033 no
            grenade_drop_trigger_vo_2_12370 no
            gvent_throw_trigger_miss_2_12371 no
            gvent_throw_trigger_miss_disable_2_12378 no
            gvent_throw_trigger_success_2_12536 no
            locker_grenade_trigger_2_7381 no
            monitor_remove_npcs_trigger_2_11294 no
            remove_zombies_2_14230 no
            unnamed_891_200 no
        ]],
    a4_c17_parking_garage = [[
            18918_1978_trigger_once_combine_in_runpath_18918_1978_94 no
            18918_1978_trigger_once_exit_b_18918_1978_106 no
            18918_1978_trigger_once_short_exit_b_18918_1978_105 no
            stairwell_objects_kill_triggers_14675_2432_64 no
            stairwell_objects_kill_triggers_14675_2432_66 no
            trigger_cabinet_hinge_friction_18918_6853 no
            trigger_cabinet_pipe_18918_6855 no
            trigger_detect_grenades_exam_combine_18918_1896_34 no
            trigger_parent_player_to_elevator_14675_2432_208 act OnStartTouch,SetAnchorParent,mover_ufo_beam,0 OnEndTouch,ClearAnchorParent,-,0
            trigger_parent_player_to_elevator_18918_1207 act OnStartTouch,SetAnchorParent,@elev_base_ent,0 OnEndTouch,ClearAnchorParent,-,0
            trigger_winch_collapse_18918_123 no
            unnamed_14675_2432_231 no
            unnamed_14675_2432_235 no
            unnamed_18918_1131_103 no
            unnamed_18918_871 no
            vault_pit_objects_kill_triggers_14675_2432_228 no
        ]],
    a4_c17_tanker_yard = [[
            19_6993_powerunit_trigger_reviver_19_6993_63 no
            combine_depot_01_enter_sched_trigger_1489_3758 no
            combine_depot_01_fallback_sched_trigger_1489_3803 no
            combine_depot_01_killtrigger_1489_3773 no
            combine_depot_02_enter_sched_trigger_1489_3759 no
            combine_depot_02_fallback_sched_trigger_1489_3813 no
            elev_trigger_player_inside_19_6248_37 act OnStartTouch,SetAnchorParent,@elevator_train,0
            elev_trigger_player_inside_outer_trigger_19_6248_240 act OnEndTouch,ClearAnchorParent,-,0
            elev_trigger_portaloo_door_19_6248_116 no
            trigger_barnacle_large_objects_19_7765 no
            trigger_burrow_3_6093 no
            trigger_debug_kill_antlions_3_8731_1520 no
            trigger_filter_blast_damage_19_6213 act OnStartTouch,SetDamageFilter,damage_filter_tripmine_room,0 OnEndTouch,SetDamageFilter,-,0
            trigger_filter_grenade_damage_3_8731_950_1183 act OnStartTouch,SetDamageFilter,damage_filter_grenade,0 OnEndTouch,SetDamageFilter,-,0
            trigger_patrol_end_3_8731_950_981 no
            trigger_patrol_middle_3_8731_950_1002 no
            trigger_patrol_starts_3_8731_950_996 no
            trigger_rat_crawl_3_8731_950_978 no
            trigger_scanner_spawn_3_8731_950_2352 no
            unnamed_19_7374 no
            unnamed_19_7379 no
            unnamed_3_8731_950_479 no
            unnamed_3_9146_103 no
        ]],
    a4_c17_water_tower = [[
            lift_button_box_trigger_release_2679_6944 no
            unnamed_11571_1324_103 no
            unnamed_11571_320_103 no
            unnamed_2679_6468 no
            unnamed_2679_6495 no
            unnamed_2679_6572 no
        ]],
    a4_c17_zoo = [[
            295_469_powerunit_trigger_reviver_295_469_63 no
            trigger_barnacle_tiles_1345_2726 no
            trigger_barnacle_tiles_1345_2728 no
            trigger_barnacle_tiles_1345_2730 no
            trigger_barnacle_tiles_1345_2732 no
            trigger_barnacle_tiles_1345_2734 no
            trigger_barnacle_tiles_1345_2736 no
            trigger_barnacle_tiles_1345_2738 no
            trigger_burrow_567_6033 no
            unnamed_14_8349 no
            unnamed_1564 no
            unnamed_295_2453 no
            unnamed_295_2455 no
            unnamed_295_2457 no
            unnamed_295_2459 no
            unnamed_295_2461 no
            unnamed_295_2463 no
            unnamed_589_13775 no
            unnamed_589_13782 no
            unnamed_589_13784 no
            unnamed_589_13786 no
            unnamed_589_13788 no
            unnamed_589_13790 no
        ]],
    a5_vault = [[
            apartment_killthings_trigger_3739_932 no
            closet_trigger_3739_581 no
            corridor2_killthings_trigger_3340_1658 no
            corridorfight_firstarea_killragdolls_trigger_5_3742 no
            corridorfight_killragdolls_trigger_5_6836 no
            corridorfight_soldiers_alldead_trigger_5_6954 no
            firstroom_killthings_trigger_7335 no
            grenade_magnet_volume_5_3141 no
            group3_4_soldiers_throughdoor_trigger_5_6948 no
            lobby_killthings_trigger_877_2734 no
            peeled_corridor_killphysobjects_trigger_3337_2116 no
            snd_music_sideways_room_trigger_3745_142 no
            soldier_suppressor_standaside_trigger_5_6966 no
            stairwell_objects_kill_triggers_3656_153 no
            stairwell_objects_kill_triggers_3656_164 no
            supplyroom_killthings_trigger_3432_580 no
            unnamed_1238 no
            unnamed_3405_1724 no
            unnamed_3405_4476 no
            unnamed_3432_544 no
            unnamed_4303 no
            unnamed_4332 no
            unnamed_4334 no
            unnamed_5132 no
            unnamed_5134 no
            unnamed_5136 no
            unnamed_5_2118 no
            unnamed_5_2124 no
            unnamed_5_2130 no
            unnamed_5_2140 no
            unnamed_877_2224 no
            unnamed_877_2234 no
            unnamed_877_2709 no
            updownapt_evac_break_trigger_3405_1768 no
            updownapt_evac_killtrigger1_3405_3881 no
            updownapt_evac_killtrigger2_3405_3732 no
            updownapt_exitdoor_bottom_killtriggers_3405_4461 no
            updownapt_exitdoor_bottom_killtriggers_3405_4463 no
        ]],
},
fences = {
    a1_intro_world = [[
            273_4332_cfence_barrier_brush off 273_4332_cfence_relay_disable,OnTrigger,off,0 273_4332_cfence_relay_enable,OnTrigger,on,0
            273_4333_cfence_barrier_brush off 273_4333_cfence_relay_disable,OnTrigger,off,0 273_4333_cfence_relay_enable,OnTrigger,on,0
            273_4334_cfence_barrier_brush off 273_4334_cfence_relay_disable,OnTrigger,off,0 273_4334_cfence_relay_enable,OnTrigger,on,0
            594_1065_cfence_barrier_brush on 594_1065_cfence_relay_disable,OnTrigger,off,0 594_1065_cfence_relay_enable,OnTrigger,on,0
        ]],
    a2_headcrabs_tunnel = [[
            8999_1355_cfence_barrier_brush on 8999_1355_cfence_relay_disable,OnTrigger,off,0 8999_1355_cfence_relay_enable,OnTrigger,on,0
            8999_1357_cfence_barrier_brush off 8999_1357_cfence_relay_disable,OnTrigger,off,0 8999_1357_cfence_relay_enable,OnTrigger,on,0
            8999_1359_cfence_barrier_brush off 8999_1359_cfence_relay_disable,OnTrigger,off,0 8999_1359_cfence_relay_enable,OnTrigger,on,0
        ]],
    a2_hideout = [[
            burn_fx on -
        ]],
    a2_train_yard = [[
            5325_4712_cfence_barrier_brush on 5325_4712_cfence_relay_disable,OnTrigger,off,0 5325_4712_cfence_relay_enable,OnTrigger,on,0
            7336_cfence_barrier_brush on 7336_cfence_relay_disable,OnTrigger,off,0 7336_cfence_relay_enable,OnTrigger,on,0
            @-808,218,60 on -
            @-808,4315,60 on -
            @1662,294,54 on -
        ]],
    a3_c17_processing_plant = [[
            254_8344_cfence_barrier_brush on 254_8344_cfence_relay_disable,OnTrigger,off,0 254_8344_cfence_relay_enable,OnTrigger,on,0
        ]],
    a3_distillery = [[
            11478_6596_brush_barrier on 11478_6596_fencefield_disable_relay,OnTrigger,off,0 11478_6596_fencefield_enable_combine_relay,OnTrigger,on,0 11478_6596_fencefield_enable_human_relay,OnTrigger,off,0
            11478_6596_brush_barrier_human off 11478_6596_fencefield_disable_relay,OnTrigger,off,0 11478_6596_fencefield_enable_combine_relay,OnTrigger,off,0 11478_6596_fencefield_enable_human_relay,OnTrigger,on,0
            11553_2513_brush_barrier on 11553_2513_fencefield_disable_relay,OnTrigger,off,0 11553_2513_fencefield_enable_combine_relay,OnTrigger,on,0 11553_2513_fencefield_enable_human_relay,OnTrigger,off,0
            11553_2513_brush_barrier_human off 11553_2513_fencefield_disable_relay,OnTrigger,off,0 11553_2513_fencefield_enable_combine_relay,OnTrigger,off,0 11553_2513_fencefield_enable_human_relay,OnTrigger,on,0
            11632_308_157_brush_barrier on 11632_308_157_fencefield_disable_relay,OnTrigger,off,0 11632_308_157_fencefield_enable_combine_relay,OnTrigger,on,0 11632_308_157_fencefield_enable_human_relay,OnTrigger,off,0
            11632_308_157_brush_barrier_human off 11632_308_157_fencefield_disable_relay,OnTrigger,off,0 11632_308_157_fencefield_enable_combine_relay,OnTrigger,off,0 11632_308_157_fencefield_enable_human_relay,OnTrigger,on,0
            12416_964_brush_barrier on 12416_964_fencefield_disable_relay,OnTrigger,off,0 12416_964_fencefield_enable_combine_relay,OnTrigger,on,0 12416_964_fencefield_enable_human_relay,OnTrigger,off,0
            12416_964_brush_barrier_human off 12416_964_fencefield_disable_relay,OnTrigger,off,0 12416_964_fencefield_enable_combine_relay,OnTrigger,off,0 12416_964_fencefield_enable_human_relay,OnTrigger,on,0
            5628_5816_brush_barrier on 5628_5816_fencefield_disable_relay,OnTrigger,off,0 5628_5816_fencefield_enable_combine_relay,OnTrigger,on,0 5628_5816_fencefield_enable_human_relay,OnTrigger,off,0
            5628_5816_brush_barrier_human off 5628_5816_fencefield_disable_relay,OnTrigger,off,0 5628_5816_fencefield_enable_combine_relay,OnTrigger,off,0 5628_5816_fencefield_enable_human_relay,OnTrigger,on,0
        ]],
    a3_hotel_interior_rooftop = [[
            351_14301_cfence_barrier_brush on 351_14301_cfence_relay_disable,OnTrigger,off,0 351_14301_cfence_relay_enable,OnTrigger,on,0
        ]],
    a3_hotel_street = [[
            167_22509_cfence_barrier_brush on 167_22509_cfence_relay_disable,OnTrigger,off,0 167_22509_cfence_relay_enable,OnTrigger,on,0
        ]],
    a3_station_street = [[
            2_11145_cfence_barrier_brush on 2_11145_cfence_relay_disable,OnTrigger,off,0 2_11145_cfence_relay_enable,OnTrigger,on,0
        ]],
    a4_c17_tanker_yard = [[
            3_8731_950_440_cfence_barrier_brush on 3_8731_950_440_cfence_relay_disable,OnTrigger,off,0 3_8731_950_440_cfence_relay_enable,OnTrigger,on,0
        ]],
    a4_c17_water_tower = [[
            11570_1076_cfence_barrier_brush on 11570_1076_cfence_relay_disable,OnTrigger,off,0 11570_1076_cfence_relay_enable,OnTrigger,on,0
            11570_1100_cfence_barrier_brush on 11570_1100_cfence_relay_disable,OnTrigger,off,0 11570_1100_cfence_relay_enable,OnTrigger,on,0
            11571_1331_cfence_barrier_brush on 11571_1331_cfence_relay_disable,OnTrigger,off,0 11571_1331_cfence_relay_enable,OnTrigger,on,0
        ]],
    a4_c17_zoo = [[
            589_6941_cfence_barrier_brush on 589_6941_cfence_relay_disable,OnTrigger,off,0 589_6941_cfence_relay_enable,OnTrigger,on,0
        ]],
},
wires = {
    a2_drainage = [[
            2678_4866_interactive_wheel OnCompletionA,2678_4866_relay_disable,Trigger,-,0 Position,2678_4876_verticaldoor_movelinear,SetPosition,-,0
            3338_2774_interactive_wheel OnCompletionA,3338_2774_relay_disable,Trigger,-,0 Position,3338_2787_verticaldoor_movelinear,SetPosition,-,0
            interactive_wheel OnCompletionA,relay_disable,Trigger,-,0 Position,3338_2787_verticaldoor_movelinear,SetPosition,-,0
            interactive_wheel2 OnCompletionA,relay_disable_wheel,Trigger,-,0 Position,2678_4876_verticaldoor_movelinear,SetPosition,-,0
        ]],
    a2_hideout = [[
            4910_135_interactive_wheel OnCompletionA,4910_135_relay_disable,Trigger,-,0 Position,4910_139_verticaldoor_movelinear,SetPosition,-,0 OnCompletionA,4910_139_snd_rollerdoor_opened,StartSound,-,0
        ]],
    a2_pistol = [[
            4464_135_interactive_wheel OnCompletionA,4464_135_relay_disable,Trigger,-,0 Position,4464_139_verticaldoor_movelinear,SetPosition,-,0 OnCompletionA,4464_139_snd_rollerdoor_opened,StartSound,-,0
        ]],
    a2_quarantine_entrance = [[
            17670_combine_console OnCompleted,17670_combine_console_fingers_right,SetAnimation,animated_idle,0 OnCompleted,17670_combine_console_fingers_left,SetAnimation,animated_idle,0 OnBatteryPlaced,@snd_music_battery_placed,StartSound,-,0 OnCompleted,relay_shut_off_shield,Trigger,-,1 OnCompleted,save_player_removed_battery,Save,-,0 OnCompleted,block_quarantine_tunnel,Kill,-,0 OnCompleted,@snd_music_gate_open,StartSound,-,1 OnCompleted,relay_deactivate_console_upper,Trigger,-,0
        ]],
    a2_train_yard = [[
            5325_3947_combine_console OnRackMissingTankOpen,train_switch_control_tank_trigger,Enable,-,0 OnRackMissingTankOpen,console_open_battery_trigger,Disable,-,0 OnTankAdded,combine_forcefield_brush,Enable,-,0 OnTankAdded,train_switch_control_override_4,Start,-,0 OnTankAdded,music_train_action_1,StartSound,-,0 OnOpened,train_switch_control_battery_relay,Trigger,-,1 OnOpened,console_open_battery_trigger,Enable,-,0 OnOpened,track_forcefield_enable_relay,Trigger,-,0 OnCompleted,console_hacked_relay,Trigger,-,0 OnTankAdded,5325_4913_combine_door_close_relay,Trigger,-,0
        ]],
    a3_c17_processing_plant = [[
            pallet_lever OnCompletionC,pallet_logic_extend,Trigger,-,0 OnCompletionB,pallet_logic_stop,Trigger,-,0 OnCompletionA,pallet_logic_retract,Trigger,-,0
            pallet_lever_vertical OnCompletionC,pallet_logic_phys_raise,Trigger,-,0 OnCompletionB,pallet_logic_phys_stop,Trigger,-,0 OnCompletionA,pallet_logic_phys_lower,Trigger,-,0
        ]],
    a3_distillery = [[
            11478_6233_tutorial_wheel PositionInitialLimitsRemap,11478_6233_verticaldoor_wheel_tutorial,SetPosition,-,0 PositionInitialLimitsRemap,11478_6233_b_crank_pegged,Test,-,0 \\Position,11478_6233_crankgate_wheel_remap,InValue,-,0 OnCompletionA_Forward,11478_6233_vending_push,SetPushSpeed,200,0 OnCompletionA_Backward,11478_6233_vending_push,SetPushSpeed,20,0 OnCompletionB_Forward,11478_6233_b_crank_pegged,SetValue,0,0 OnCompletionB_Backward,11478_6233_b_crank_pegged,SetValue,1,0 OnCompletionC_Forward,11478_6233_b_crank_pegged,SetValue,1,0 OnCompletionC_Backward,11478_6233_b_crank_pegged,SetValue,0,0
        ]],
},
made = {
    a1_intro_world = [[
            patio_chair_for_player prop_physics
        ]],
    a1_intro_world_2 = [[
            clip_crate prop_physics
            figure_player prop_physics
            lock_ladder_prop prop_physics_override
            scanner_explode prop_physics_override
        ]],
    a2_drainage = [[
            2678_4867_wheel_physics prop_physics
            3338_2778_wheel_physics prop_physics
            3338_rolling_tank prop_physics
        ]],
    a2_headcrabs_tunnel = [[
            12712_293_debris_broken_bricks prop_physics
            12712_301_debris_broken_bricks prop_physics
            12712_330_debris_broken_bricks prop_physics
            12712_shotgun_bar_for_wheel prop_physics
            12712_shotgun_bar_for_wheel_extra prop_physics
            bottle_sound prop_physics
        ]],
    a2_train_yard = [[
            train_wreck_debris prop_physics
            trainwreck_debris_piece_1 prop_physics_override
        ]],
    a3_c17_processing_plant = [[
            270_trip_barrel_1 prop_physics
            control_zombie_prop_1 prop_physics
            dumpster_bhc_debris_prop_1 prop_physics
            scanner_return_explode_npc prop_physics_override
            scanner_return_phys_fake_1 prop_physics_override
            scanner_return_phys_fake_2 prop_physics_override
        ]],
    a3_distillery = [[
            11479_phys_prop_elevator_ground prop_physics
            11479_rummage_prop_physics_a prop_physics
            11479_rummage_prop_physics_b prop_physics
            11479_rummage_prop_physics_c prop_physics
            11578_2547_phys_hook prop_physics
            11950_phys_prop_elevator_ground prop_physics
            11950_rummage_prop_physics_a prop_physics
            11950_rummage_prop_physics_b prop_physics
            11950_rummage_prop_physics_c prop_physics
            13389_accessibility_respirator prop_physics
            5628_2901_phys_hook prop_physics
            @tutorial_wheel_physics prop_physics
            falling_plank_piece1 prop_physics
            falling_plank_piece2 prop_physics
            falling_plank_piece3 prop_physics
            larry_bottle prop_physics
            phys_hook prop_physics
            rolling_bottle prop_physics
            squished_trash prop_physics
        ]],
    a3_hotel_lobby_basement = [[
            lift_powerdown_debris_prop_1 prop_physics
            lift_powerdown_debris_prop_2 prop_physics
            lift_powerdown_debris_prop_3 prop_physics
            lobby_zombie_sit_prop_suitcase prop_physics
        ]],
    a3_station_street = [[
            control_door_1_key_prop prop_physics
            control_door_2_key_prop prop_physics
        ]],
    a4_c17_parking_garage = [[
            debris_ufo_beam_prop_01 prop_physics_override
            debris_ufo_beam_prop_02 prop_physics_override
            debris_ufo_beam_prop_03 prop_physics_override
            debris_ufo_beam_prop_04 prop_physics_override
            debris_ufo_beam_prop_05 prop_physics_override
            debris_ufo_beam_prop_06 prop_physics_override
            debris_ufo_beam_prop_07 prop_physics_override
            debris_ufo_beam_prop_08 prop_physics_override
            debris_ufo_beam_prop_09 prop_physics_override
            debris_ufo_beam_prop_10 prop_physics_override
            debris_ufo_beam_prop_11 prop_physics_override
            debris_ufo_beam_prop_12 prop_physics_override
            debris_ufo_beam_prop_13 prop_physics_override
            debris_ufo_beam_prop_14 prop_physics_override
        ]],
    a4_c17_tanker_yard = [[
            19_6766_barrel prop_physics_override
            3_8731_950_487_debris_broken_bricks prop_physics
            prop_phys_zombie_cone prop_physics
            tripwire_room_gascan prop_physics
            tripwire_room_oildrums prop_physics
        ]],
    a4_c17_water_tower = [[
            platform_pit_items_2 prop_physics
            zombie_box prop_physics
        ]],
    a4_c17_zoo = [[
            zombie_can prop_physics
            zombie_tiger_skull prop_physics
        ]],
    a5_ending = [[
            briefcase prop_physics_override
            prop_crowbar prop_physics
            prop_crowbar_gman prop_physics
        ]],
    a5_vault = [[
            corridor2_debris prop_physics
            corridorfight_firstarea_objects_large prop_physics
            stairwell_object_prop_1 prop_physics
            stairwell_object_prop_10 prop_physics
            stairwell_object_prop_11 prop_physics
            stairwell_object_prop_12 prop_physics
            stairwell_object_prop_13 prop_physics
            stairwell_object_prop_2 prop_physics
            stairwell_object_prop_3 prop_physics
            stairwell_object_prop_4 prop_physics
            stairwell_object_prop_5 prop_physics
            stairwell_object_prop_6 prop_physics
            stairwell_object_prop_7 prop_physics
            stairwell_object_prop_8 prop_physics
            stairwell_object_prop_9 prop_physics
        ]],
},
}

-- The lines of an S.MAP_KEYS entry, by their first word.
S.keyLines = function(text)
    local out = {}
    for line in string.gmatch(text or "", "[^\n]+") do
        local words = {}
        for word in string.gmatch(line, "%S+") do
            table.insert(words, word)
        end
        if #words > 1 then
            out[words[1]] = words
        end
    end
    return out
end

-- Moving props the host reports with WMOVE, and how far one must move
-- (units, degrees) to be reported again.
-- HM-358: whiteboard markers are physics props too (KCOM moved them as
-- such), held, drawn with and dropped like any other.
local MOVING = { "prop_physics", "func_physbox", "item_", "prop_dry_erase_marker" }
local MOVE_STEP = 0.5
local TURN_STEP = 1.0
local POLL = 0.1        -- seconds between looks at the listed entities
local SCAN = 1.0        -- seconds between looks for new entities (host)
local MOVES_PER_LINE = 8
local SPAWN_N = 1000000 -- `n` of spawned entities starts here
local CAUSE_WINDOW = 5.0 -- seconds a player's hit, hold or throw still counts
local GRAB_RANGE = 80   -- units from a hand to the object it picked up
-- Physics props (HM-31; docs/systems/shared-world.md, "Physics props").
local PROP_FAST = 1 / 30 -- seconds between looks at the props (held and thrown ones are sent each look)
local PROP_SLOW = 0.1   -- a prop moving by itself is sent 10 a second
local SETTLE = 0.5      -- seconds without moving before a prop has settled
local SETTLE_MAX = 5.0  -- a thrown prop counts as settled at the latest this long after release
local STILL_STEP = 0.1  -- units a look may move (5x that in degrees) and still count as still
local REST_TOL = 0.1    -- units off its rest (REST_ANG degrees) before a prop is put back
local REST_ANG = 0.1
-- HM-376: how close (units, and degrees) a prop no constraint holds is kept
-- to its rest. Each game held one within REST_TOL, so the two could sit 0.2
-- apart: the late join's knocked prop was 0.11 apart, the host's 0.03 and
-- the client's 0.08 from the rest. Within this in both, they are within 0.1
-- of each other. Tied props keep REST_TOL (setting a tied one back more
-- often risks breaking its constraints, HM-44).
local REST_HOLD = 0.04
local REST_FIXES = 3    -- times a still prop is put back at one rest before we leave it
local DRIFT_TIME = 3    -- seconds after a rest is set when a small slide is only settling
local DRIFT_UNITS = 16  -- how far such a slide may go before it counts as a real move
local GRACE = 1.0       -- seconds a prop set at its rest may settle by itself
local FOLLOW_WAIT = 1.0 -- seconds a frozen copy waits for samples before it goes back to its rest
local BODY_REACH = 72   -- units: a prop this game owns and parked gets its motion back with our player this close (HM-101: never a cause)
local THROW_MAX = 2000  -- units a second: the fastest a prop is ever let go
-- Outputs that say who hurt or broke an entity (the activator is the
-- attacker); hooked on a client's entities that have health.
local DAMAGE_OUTPUTS = { "OnTakeDamage", "OnDamaged", "OnHealthChanged", "OnBreak" }

-- HM-30. Doors (by prefix), the press output of each kind of button, and
-- the triggers a player's touch fires (docs/research/chapter.md, "Doors,
-- buttons and triggers").
local DOORS = { "prop_door_rotating", "func_door" }
local PRESS = { { "func_physical_button", "OnIn" }, { "func_button", "OnPressed" } }
local TOUCH = { trigger_once = true, trigger_multiple = true, trigger_look = true }
local DOOR_OUTPUTS = { "OnOpen", "OnFullyOpen", "OnClose", "OnFullyClosed", "OnLockedUse" }
local DOOR_STEP = 0.5   -- degrees or units a door turns in one look to count as moving
local DOOR_AWAY = 3.0   -- degrees or units from closed that count as open
local DOOR_STILL = 2    -- looks without moving before a door has settled
local DOOR_GRACE = 3.0  -- seconds a replayed Open or Close moves the door (not reported)
local DOOR_NEAR = 128   -- a player this close to a door counts as the one who moved it
local DOOR_PLACE = 2.0  -- degrees or units off the host's resting place before it is placed
local DOOR_ANSWER = 2.5 -- seconds a client waits for the host to answer its door push
local PRESS_ECHO = 0.2  -- seconds after a replayed press in which its output is ours
local PRESS_MERGE = 0.3 -- seconds: a client's press this close to another press is the same one
local TOUCH_WAIT = 1.0  -- seconds the host waits for its trigger to answer TouchTest
local TOUCH_ROOM = 16   -- units around a trigger an avatar may be and still touch it
local MOVED_QUIET = 0.5 -- seconds after the game moved our player in which nothing is its doing

-- HM-59: a client's player moved by HLA-MP (a checkpoint, arriving near
-- the host, a respawn, following a level change) did not walk there: for
-- MOVED_QUIET seconds after, what it lands in or knocks only by being
-- there (a trigger it is inside, a prop it bumps, a puzzle it stands by)
-- is the game's doing (world), not a request. What it does on purpose (an
-- output with the player or its hand as activator, what it held, threw or
-- hit) still counts as its own.
S.movedAt = -100
S.justMoved = function()
    return S.world ~= nil and S.world.role == "client" and Time() - S.movedAt < MOVED_QUIET
end

local function has(flags, bit)
    return math.floor((flags or 0) / bit) % 2 == 1
end

local function prefixed(class, list)
    for _, p in ipairs(list) do
        if string.sub(class, 1, #p) == p then
            return true
        end
    end
    return false
end

local function listable(e)
    local ok, class = pcall(function() return e:GetClassname() end)
    if not ok or class == nil then
        return false
    end
    if not prefixed(class, SHARED) and not (S.isCue ~= nil and S.isCue(e)) then
        return false -- HM-51: a story cue is shared whatever its class
    end
    local okN, name = pcall(function() return e:GetName() end)
    if okN and name ~= nil and string.sub(name, 1, 5) == "hlamp" then
        return false -- our own avatars and scripts
    end
    if class == "prop_dynamic" and S.worn ~= nil and S.worn(e) then
        return false -- HM-114: clothing is part of whoever wears it
    end
    if class == "npc_barnacle_tongue_tip" then
        return false -- HM-353: part of its barnacle, gone with its death
    end
    if class == "npc_proxy" then
        -- HM-355: an engine helper each game makes for itself (after a save
        -- load the host's game made 9, which a client's had no partner for
        -- and reported stuck); nothing a player sees
        return false
    end
    return true
end

local function freshWorld(role)
    return {
        role = role, ready = false,
        byN = {},       -- n -> entity (listed, or spawned and waiting for an id)
        byId = {},      -- id -> entity
        idOf = {},      -- entity -> id
        classOf = {},   -- id -> class
        modelOf = {},   -- id -> model at load or spawn (HM-40: made again if lost)
        nameOf = {},    -- id -> name at load or spawn
        obsSent = {},   -- id -> the look last printed by hlamp_wobs (HM-40)
        known = {},     -- id -> {flags, hp}: the last state the host gave
        hp = {},        -- id -> last health seen
        pos = {},       -- id -> last transform reported or placed
        gone = {},      -- id -> true once reported or replayed gone
        stripped = {},  -- id or entity -> true: removed by rule 4, never reported
        seen = {},      -- entity -> true: already listed or reported as spawned
        hooks = 0,
        nextPoll = 0, nextScan = 0, nextN = SPAWN_N,
        replaying = false,
        cause = {},     -- id -> Time() the local player last hit, held or threw it
        held = {},      -- id -> true while the local player holds it
        -- HM-30
        door = {},      -- id -> door tracking (see doorLook)
        press = {},     -- id -> the output a press of this button fires
        count = {},     -- id -> the host's press count last applied
        pending = {},   -- id -> presses of ours the host hasn't counted yet (client)
        pressedAt = {}, -- id -> Time() a press was last replayed here
        lastPress = {}, -- id -> Time() the host's button was last pressed
        pressWait = {}, -- id -> {out, due, asked}: a client's press, held a moment (host)
        touch = {},     -- id -> {inside = bool}: a client's own triggers
        touchWait = {}, -- id -> {out, untilT}: the host waits for TouchTest
        outs = 0,       -- hooks made by hookOut
        -- HM-31
        prop = nil,     -- id -> prop tracking (see propsLook), once ready
        breakWait = {}, -- id -> Time() after which a prop told to Break is removed
        nextProps = 0,
        pushed = 0,     -- props that moved here by themselves and were frozen
        corrected = 0,  -- props put back at their rest while asleep
        lost = 0,       -- props our player took that another player had first
        -- HM-62 (client): props that started moving next to our player and
        -- were taken as its push, and of those that also had a puppet
        -- touching them (frozen instead: the puppet's shove, not ours).
        taken = 0,
        pupHeld = 0,
        pupSolid = "1", -- the puppets' collision: "1" solid, "0" off, "auto" (hlamp_wpupsolid)
        -- HM-32
        npc = {},       -- id -> enemy tracking (see newNpc)
        npcName = {},   -- id -> an enemy's name, kept after it died (its ragdoll has it)
        targets = {},   -- slot -> info_target an enemy chasing that avatar runs to (host)
        renames = {},   -- id -> {due, name}: a chased enemy's own name, given back (host)
        nextNpc = 0, nextChase = 0,
        slept = 0,      -- map-placed enemies replaced by sleeping copies (client)
        guarded = 0,    -- HM-48, HM-72: what takes damage only from our player (client)
        npcRagdolls = 0,
        hurts = 0,      -- hits by the host's enemies on our player (client)
        -- HM-52
        lookWant = {},  -- id -> the host's look for an enemy (client)
    }
end

S.world = S.world or freshWorld(nil)

local function W()
    return S.world
end

local function health(e)
    local ok, v = pcall(function() return e:GetHealth() end)
    if ok then
        return v
    end
    return nil
end

local function moved(a, b)
    if a == nil or b == nil then
        return true
    end
    for k = 1, 3 do
        if math.abs(a[k] - b[k]) > MOVE_STEP then
            return true
        end
    end
    for k = 4, 6 do
        if math.abs(wrap(a[k] - b[k])) > TURN_STEP then
            return true
        end
    end
    return false
end

local function fire(e, input, param)
    pcall(DoEntFireByInstanceHandle, e, input, param or "", 0, nil, nil)
end

-- HM-48, client: what takes damage only from our player (S.guard). A
-- crate breaks at the lightest knock, and in a client's game the host's
-- enemies are puppets moved by setting their place (a2_pistol's bench
-- zombie getting up broke the ammo crate beside it, in that game only); a
-- func_physbox (the maps give none any health) breaks from a hard enough
-- shove (a2_hideout's cardboard cage, when the chapter run's setpos pushed
-- a client's player out of it). Damage our player deals still breaks them
-- (and is sent to the host); anything else breaks them only as the host's
-- state (Break). No map crate or func_physbox has a damage filter of its
-- own, except the ones named here, left alone.
S.GUARDED = { item_item_crate = true, func_physbox = true }
S.OWN_FILTER = { brush_target = true } -- a5_ending: filter_energy_beam_only
S.guard = function(e)
    if S.OWN_FILTER[e:GetName()] then
        return
    end
    local name = "hlamp_damage_by_player"
    if Entities:FindByName(nil, name) == nil then
        pcall(SpawnEntityFromTableSynchronous, "filter_activator_class",
            { targetname = name, filterclass = "player" })
    end
    fire(e, "SetDamageFilter", name)
end

-- HM-72, client: the rule for everything whose damage or break drives map
-- logic (docs/research/chapter.md, "Damage and constraint breaks"). The
-- rebar on a2_pistol's train door (its OnTakeDamage breaks its constraint,
-- whose OnBreak removes a trigger and unlocks two doors) was the fourth
-- case after the nailed boards, the crates and the cardboard cage, so the
-- maps' own lists (S.MAP_KEYS.damage and .ties, tools/mapkeys.py) say
-- what is treated:
-- - a prop or breakable on S.MAP_KEYS.damage takes damage only from our
--   player (S.guard, unless the map gives it a filter of its own), and its
--   damage outputs our player causes are sent to the host, whose game
--   fires them (S.damageFeed, as HM-63's feeds). Its break by our player
--   is sent as before (WGONE by=player).
-- - a constraint on S.MAP_KEYS.ties is turned off and an unbreakable
--   stand-in of the same name holds what it held (S.holdTies). A shove or
--   a puppet can't break it then; a Break input (the map's own wiring that
--   our player's hit or pickup runs here, or S.untie when the host's prop
--   came loose) breaks both, and the turned-off one still fires its OnBreak
--   wiring. While our player holds what it holds, the map's own is on
--   instead (S.tieHand), so a pull can tear it loose as in a plain game.

-- The S.MAP_KEYS.damage rows of this map: by name, and the unnamed ones
-- by place.
S.damageRows = function()
    local map = mapName()
    if S.dmgRows ~= nil and S.dmgRows.map == map then
        return S.dmgRows
    end
    local rows = { map = map, named = {}, placed = {} }
    for line in string.gmatch(S.MAP_KEYS.damage[map] or "", "[^\n]+") do
        local key, outs, own, class = string.match(line, "^%s*(%S+)%s+(%S+)%s+(%d)%s+(%S+)")
        if key ~= nil then
            local row = { outs = {}, own = own == "1", class = class }
            for o in string.gmatch(outs, "[^,]+") do
                table.insert(row.outs, o)
            end
            local x, y, z = string.match(key, "^@(%-?%d+),(%-?%d+),(%-?%d+)$")
            if x ~= nil then
                row.at = Vector(tonumber(x), tonumber(y), tonumber(z))
                table.insert(rows.placed, row)
            else
                rows.named[key] = row
            end
        end
    end
    S.dmgRows = rows
    return rows
end

S.DAMAGE_PLACE = 16 -- units an unnamed listed prop may have settled from its map place

-- HM-92: the S.MAP_KEYS.fences rows of this map: by name, and the unnamed
-- ones by place. A row: on (how the fence starts), feeds ({ src, out,
-- mode = on|off|toggle, delay }).
S.fenceRows = function()
    local map = mapName()
    if S.fenRows ~= nil and S.fenRows.map == map then
        return S.fenRows
    end
    local rows = { map = map, named = {}, placed = {} }
    for line in string.gmatch(S.MAP_KEYS.fences[map] or "", "[^\n]+") do
        local key, start, rest = string.match(line, "^%s*(%S+)%s+(%S+)%s*(.*)$")
        if key ~= nil then
            local row = { on = start == "on", feeds = {} }
            for feed in string.gmatch(rest or "", "%S+") do
                local src, out, mode, delay = string.match(feed, "^([^,]+),([^,]+),([^,]+),([^,]+)$")
                if src ~= nil then
                    table.insert(row.feeds, { src = src, out = out, mode = mode, delay = tonumber(delay) or 0 })
                end
            end
            local x, y, z = string.match(key, "^@(%-?%d+),(%-?%d+),(%-?%d+)$")
            if x ~= nil then
                row.at = Vector(tonumber(x), tonumber(y), tonumber(z))
                table.insert(rows.placed, row)
            else
                rows.named[key] = row
            end
        end
    end
    S.fenRows = rows
    return rows
end

-- e's S.MAP_KEYS.fences row, or nil.
S.fenceRow = function(e)
    local rows = S.fenceRows()
    local name = S.cueBase(e:GetName()) -- HM-355: a client's cue has _hlampcue
    if name ~= nil and name ~= "" then
        return rows.named[name]
    end
    local at = e:GetAbsOrigin()
    local best, bestD = nil, S.DAMAGE_PLACE
    for _, row in ipairs(rows.placed) do
        local d = (row.at - at):Length()
        if d <= bestD then
            best, bestD = row, d
        end
    end
    return best
end

-- e's S.MAP_KEYS.damage row, or nil.
S.damageRow = function(e)
    if not valid(e) then
        return nil
    end
    local rows = S.damageRows()
    local name = S.cueBase(e:GetName()) -- HM-355: a client's cue has _hlampcue
    if name ~= nil and name ~= "" then
        return rows.named[name]
    end
    local class = e:GetClassname()
    local at = e:GetAbsOrigin()
    local best, bestD = nil, S.DAMAGE_PLACE
    for _, row in ipairs(rows.placed) do
        if row.class == class then
            local d = (row.at - at):Length()
            if d <= bestD then
                best, bestD = row, d
            end
        end
    end
    return best
end

-- The damage outputs of e a client reports when its player causes them
-- (not OnBreak: a break by our player is sent as WGONE).
S.damageFeed = function(e)
    local row = S.damageRow(e)
    local outs = {}
    for _, o in ipairs(row and row.outs or {}) do
        if o ~= "OnBreak" then
            table.insert(outs, o)
        end
    end
    return outs
end

-- Whether a client guards e (a player-only damage filter).
S.guarded = function(e)
    if S.GUARDED[e:GetClassname()] then
        return true
    end
    local row = S.damageRow(e)
    return row ~= nil and not row.own
end

S.TIE_AXES = { "linear_motion_x", "linear_motion_y", "linear_motion_z",
    "angular_motion_x", "angular_motion_y", "angular_motion_z" }

-- All entities named name of class class.
S.named = function(name, class)
    local out = {}
    local e = Entities:FindByName(nil, name)
    while e ~= nil do
        if e:GetClassname() == class then
            table.insert(out, e)
        end
        e = Entities:FindByName(e, name)
    end
    return out
end

-- Client, at map load: holds each S.MAP_KEYS.ties constraint with an
-- unbreakable stand-in and turns the map's own off. Once per map load (a
-- stand-in is marked in its script scope). Emits WTIES held=<n> missing=<n>.
S.holdTies = function()
    S.standins = S.standins or {}
    local held, missing = 0, 0
    for line in string.gmatch(S.MAP_KEYS.ties[mapName()] or "", "[^\n]+") do
        local name, class, a1, a2, axes = string.match(line,
            "^%s*(%S+)%s+(%S+)%s+(%S+)%s+(%S+)%s+(%S+)")
        if name ~= nil then
            local olds, done = {}, false
            for _, c in ipairs(S.named(name, class)) do
                local okS, scope = pcall(function() return c:GetPrivateScriptScope() end)
                if okS and scope ~= nil and scope.HLAMP_STANDIN then
                    done = true
                else
                    table.insert(olds, c)
                end
            end
            if #olds == 0 then
                missing = missing + 1
            elseif not done then
                local o = olds[1]:GetAbsOrigin()
                local a = olds[1]:GetAnglesAsVector()
                local kv = {
                    targetname = name, attach1 = a1, forcelimit = "0", torquelimit = "0",
                    origin = string.format("%f %f %f", o.x, o.y, o.z),
                    angles = string.format("%f %f %f", a.x, a.y, a.z),
                }
                if a2 ~= "-" then
                    kv.attach2 = a2
                end
                if axes ~= "-" then
                    for i, key in ipairs(S.TIE_AXES) do
                        kv[key] = string.sub(axes, i, i) == "F" and "JOINT_MOTION_FREE"
                            or "JOINT_MOTION_LOCKED"
                    end
                end
                local ok, stand = pcall(SpawnEntityFromTableSynchronous, class, kv)
                if ok and valid(stand) then
                    stand:GetOrCreatePrivateScriptScope().HLAMP_STANDIN = true
                    for _, c in ipairs(olds) do
                        fire(c, "TurnOff")
                    end
                    S.standins[stand] = olds
                    held = held + 1
                else
                    missing = missing + 1
                end
            end
        end
    end
    emit("WTIES", { { "held", held }, { "missing", missing } })
end

-- Client: while our player holds a prop, the map's own constraints of it
-- hold it (a pull breaks them, as in a plain game); let go, the stand-ins
-- again, or none when the pull broke the map's own.
S.tieHand = function(p, holding)
    if S.standins == nil or p == nil or p.ties == nil or (p.tieHeld == true) == holding then
        return
    end
    p.tieHeld = holding
    for _, c in ipairs(p.ties) do
        local olds = valid(c) and S.standins[c]
        if olds then
            local left = false
            for _, o in ipairs(olds) do
                if valid(o) then
                    left = true
                    fire(o, holding and "TurnOn" or "TurnOff")
                end
            end
            if holding then
                fire(c, "TurnOff")
            elseif left then
                fire(c, "TurnOn")
            else
                S.standins[c] = nil
                UTIL_Remove(c)
            end
        end
    end
end

-- Whether e has a move parent (it moves with that, not by physics).
S.parented = function(e)
    local ok, parent = pcall(function() return e:GetMoveParent() end)
    return ok and valid(parent)
end

-- HM-77: what an enemy may hold that is shared as a prop once it lets go
-- (a zombie's clips, item_*, are its own: HM-35).
S.CARRIED = { "prop_physics" }

-- HM-77: the enemy (or, in a client's game, the enemy's puppet or hidden
-- copy) that holds e, or nil.
S.carrier = function(e)
    local ok, parent = pcall(function() return e:GetMoveParent() end)
    if not ok or not valid(parent) then
        return nil
    end
    local okC, class = pcall(function() return parent:GetClassname() end)
    local k = okC and S.kindOf ~= nil and S.kindOf(class) or nil
    if k ~= nil and not k.scene then
        return parent
    end
    local okN, name = pcall(function() return parent:GetName() end)
    if okN and type(name) == "string" and string.sub(name, 1, 10) == "hlamp_pup_" then
        return parent
    end
    return nil
end

-- HM-108: whether e, a moving prop's class, was made riding something
-- that is neither an enemy (S.carrier) nor a player's (hands, weapons).
S.rides = function(e, class)
    return prefixed(class, MOVING) and S.parented(e) and S.carrier(e) == nil
        and not (S.byPlayer ~= nil and S.byPlayer(e))
end

-- Gives entity e the id; its present health and place are the baseline.
local function assign(w, e, id)
    w.byId[id] = e
    w.idOf[e] = id
    w.seen[e] = true
    w.classOf[id] = e:GetClassname()
    local okM, model = pcall(function() return e:GetModelName() end)
    w.modelOf[id] = (okM and model ~= nil and model ~= "") and model or nil
    local okN, name = pcall(function() return e:GetName() end)
    w.nameOf[id] = (okN and name ~= nil and name ~= "") and name or nil
    w.hp[id] = health(e)
    w.pos[id] = transformOf(e)
    -- A prop parented to something (a roller door's physbox) moves with
    -- its parent, never by physics: not a shared prop (HM-33).
    if w.prop ~= nil and S.newProp ~= nil and not S.parented(e) and prefixed(w.classOf[id] or "", MOVING) then
        S.newProp(w, id, e, w.role == "host" and "mine" or "host")
    end
    -- HM-77: a prop an enemy holds (a2_headcrabs_tunnel's leaning zombie's
    -- bottle) moves with the enemy's hand; once it lets go, it's a shared
    -- prop (S.carriedTick).
    if S.carrier ~= nil and prefixed(w.classOf[id] or "", S.CARRIED) and S.carrier(e) ~= nil then
        w.carried = w.carried or {}
        w.carried[id] = e
    elseif w.ready and w.role == "host" and S.rides ~= nil and S.rides(e, w.classOf[id] or "") then
        -- HM-108: a prop the host's game made riding something (a1_intro_world_2's
        -- van grenades and their handles, on the scanner's animation): each
        -- client made its copy standing alone, so the host sends its motion
        -- and its rests (S.riderSample), and once it is let go it is a shared
        -- prop (S.carriedTick).
        w.carried = w.carried or {}
        w.carried[id] = e
        w.riders = w.riders or {}
        w.riders[id] = true
    end
    if S.newNpc ~= nil and S.kindOf(w.classOf[id]) ~= nil then
        S.newNpc(w, id, e)
    end
    -- HM-113 (host): a grenade an enemy let go is watched by its id until
    -- it goes (S.nadeGone).
    local nd = w.nades and w.nades[e]
    if nd ~= nil then
        w.nadeId = w.nadeId or {}
        w.nadeId[id] = nd
        if nd.thrower ~= nil then
            nd.thrower.last = id
        end
    end
    if w.ready and S.setupLate ~= nil then
        local ok, err = pcall(S.setupLate, w, id, e)
        if not ok then
            emit("ERROR", { { "where", "late" }, { "what", err } })
        end
    end
end

local function ready(w)
    w.ready = true
    -- HM-47: what is listed now is set up below; what gets its id later
    -- is set up as it comes (setupLate).
    w.setUp = {}
    for _, e in pairs(w.byId) do
        w.setUp[e] = true
    end
    if S.setupKinds ~= nil then
        local ok, err = pcall(S.setupKinds, w)
        if not ok then
            emit("ERROR", { { "where", "kinds" }, { "what", err } })
        end
    end
    if S.setupPuzzles ~= nil then
        local ok, err = pcall(S.setupPuzzles, w)
        if not ok then
            emit("ERROR", { { "where", "puzzles" }, { "what", err } })
        end
    end
    if S.setupProps ~= nil then
        local ok, err = pcall(S.setupProps, w)
        if not ok then
            emit("ERROR", { { "where", "props" }, { "what", err } })
        end
    end
    if S.setupCues ~= nil then
        local ok, err = pcall(S.setupCues, w) -- HM-51
        if not ok then
            emit("ERROR", { { "where", "cues" }, { "what", err } })
        end
    end
    if w.role == "client" and S.watchCauses ~= nil then
        local ok, err = pcall(S.watchCauses, w)
        if not ok then
            emit("ERROR", { { "where", "watchCauses" }, { "what", err } })
        end
    end
    local count = 0
    for _ in pairs(w.byId) do
        count = count + 1
    end
    emit("WREADY", { { "ids", count }, { "role", w.role } })
end

-- HM-82: whether trigger trig has one of `things` (this game's listed
-- physics objects and items) inside it now. Disabling a trigger ends every
-- touch at once, and its OnEndTouch runs the map's logic in this game alone:
-- a2_headcrabs_tunnel's wheel trigger, disabled with the shotgun bar in it,
-- unlocked the wheel and enabled the trigger that removes the bar, before
-- the bar had its id. Such a trigger is left as it is.
S.holdsThing = function(trig, things)
    local ok, c, lo, hi = pcall(function()
        return trig:GetCenter(), trig:GetBoundingMins(), trig:GetBoundingMaxs()
    end)
    if not ok or c == nil then
        return false
    end
    local reach = (hi - lo):Length() / 2 + 8
    for _, e in ipairs(things) do
        -- Only a touch the trigger counts (its flags and filter let the
        -- thing in): a trigger for players only ends no touch of a prop.
        if valid(e) and (e:GetAbsOrigin() - c):Length() <= reach then
            local okT, touching = pcall(function() return trig:IsTouching(e) end)
            if okT and touching == true then
                return true
            end
        end
    end
    return false
end

-- HM-328: whether e is a physics prop of this map's templates
-- (S.MAP_KEYS.made rows, `made`, by name and class) that no enemy carries
-- (HM-77: a carried one is listed, and handed on to the enemy's puppet).
S.madeByTemplate = function(e, made)
    local ok, name = pcall(function() return e:GetName() end)
    if not ok or name == nil or name == "" then
        return false
    end
    local r = made[name]
    if r == nil or r[2] ~= e:GetClassname() then
        return false
    end
    return S.carrier == nil or S.carrier(e) == nil
end

-- Lists the shared entities: one WENT line each, then WLIST count=<n>
-- map=<map> role=<role> time=<game time> (and on the host WREADY).
-- (A field, not a local: the main chunk may hold at most 200 locals.)
function S.listWorld(role)
    S.world = freshWorld(role)
    local w = S.world
    local n = 0
    local count = 0
    -- HM-82: a client's listed entities as listed (class, model, name,
    -- place): one that goes before its id comes is still known by its id,
    -- so every look reports it gone and the desync repair makes it again.
    w.listInfo = {}
    local made = nil
    if role == "host" then
        S.listTies(w) -- HM-79: which props hang on constraints at load
        made = S.keyLines(S.MAP_KEYS.made and S.MAP_KEYS.made[mapName()])
    end
    local e = Entities:First()
    while e ~= nil do
        n = n + 1
        -- HM-328: a physics prop a template made before this listing (its
        -- template ran first) isn't a map entity: left unseen, the first
        -- scan shares it as a spawn, with its model, just as when the
        -- template runs after the listing. Its number n is still used up,
        -- so every other entity keeps its id.
        local late = made ~= nil and S.madeByTemplate(e, made)
        if late then
            emit("WTEMPLATED", { { "n", n }, { "class", e:GetClassname() },
                { "name", e:GetName(), 128 } })
        else
            w.seen[e] = true
        end
        if not late and listable(e) then
            count = count + 1
            w.byN[n] = e
            local name = e:GetName()
            local p = e:GetAbsOrigin()
            local id = "-"
            if role == "host" then
                id = n
                assign(w, e, n)
            else
                local okM, model = pcall(function() return e:GetModelName() end)
                w.listInfo[n] = {
                    class = e:GetClassname(),
                    model = (okM and model ~= nil and model ~= "") and model or nil,
                    name = (name ~= nil and name ~= "") and name or nil,
                    t = transformOf(e),
                }
            end
            local fields = {
                { "n", n },
                { "id", id },
                { "i", e:GetEntityIndex() },
                { "class", e:GetClassname() },
                -- HM-51: a client's renamed cue lists as the map named it
                { "name", (name ~= nil and name ~= "") and S.cueBase(name) or "-", 128 },
                { "pos", string.format("%.2f,%.2f,%.2f", p.x, p.y, p.z) },
            }
            -- HM-73: the host's physics props carry their exact place and
            -- angles: the app makes it each one's first rest, which every
            -- client's copy is set to and the desync digest compares.
            -- HM-77: not one an enemy holds: it has no rest until it is let
            -- go, and a client's copy given one would be let go there.
            if role == "host" and string.sub(e:GetClassname(), 1, 12) == "prop_physics"
                and S.carrier(e) == nil then
                table.insert(fields, { "at", fmt(transformOf(e)) })
                -- HM-79: and whether constraints hold it: its first rest
                -- is a tied one, like every later rest of a prop that
                -- still hangs.
                if not S.parented(e) and S.tiesOf(w, e) ~= nil then
                    table.insert(fields, { "tied", 1 })
                end
            end
            emit("WENT", fields)
        end
        e = Entities:Next(e)
    end
    emit("WLIST", {
        { "count", count }, { "map", mapName() }, { "role", role },
        { "time", string.format("%.2f", Time()) },
    })
    if role == "host" then
        ready(w)
        return
    end
    -- Rule 4: this game doesn't run shared logic by itself.
    local stripped, randoms, kept = 0, 0, 0
    local choose = wordSet((RANDOM_LOGIC[mapName()] or {}).choose)
    local things = {} -- HM-82: what a trigger may hold
    for _, ent in pairs(w.byN) do
        if prefixed(ent:GetClassname(), MOVING) then
            table.insert(things, ent)
        end
    end
    for n, ent in pairs(w.byN) do
        local class = ent:GetClassname()
        if RANDOM_CLASSES[class] and choose[ent:GetName()] then
            -- HM-63: only the host's game picks at random.
            w.stripped[ent] = true
            UTIL_Remove(ent)
            stripped = stripped + 1
            randoms = randoms + 1
        elseif S.kindOf ~= nil and S.kindOf(class) ~= nil and S.graphActor(ent) then
            -- HM-361: a graph actor (the snark) stays our own, awake and
            -- drawn; the host's inputs to it come as story cues.
            w.graphKept = (w.graphKept or 0) + 1
        elseif S.kindOf ~= nil and S.kindOf(class) ~= nil then
            -- HM-32: enemies think only in the host's game.
            local copy = S.sleepCopy(ent)
            if copy ~= ent then
                w.byN[n] = copy
                w.seen[copy] = true
                w.slept = w.slept + 1
            end
        elseif CLIENT_DISABLE[class] and S.holdsThing(ent, things) then
            kept = kept + 1 -- HM-82: disabling it would run its OnEndTouch
        elseif CLIENT_DISABLE[class] then
            fire(ent, "Disable")
            stripped = stripped + 1
        elseif CLIENT_REMOVE[class] then
            w.stripped[ent] = true
            UTIL_Remove(ent)
            stripped = stripped + 1
        elseif S.guarded(ent) then
            S.guard(ent) -- HM-48, HM-72
            w.guarded = w.guarded + 1
        end
    end
    local okC, cues = pcall(S.cueStrip, w) -- HM-51
    if not okC then
        emit("ERROR", { { "where", "cueStrip" }, { "what", cues } })
        cues = 0
    end
    emit("WSTRIP", { { "count", stripped }, { "slept", w.slept }, { "random", randoms },
        { "guarded", w.guarded }, { "cues", cues }, { "kept", kept } })
    local okT, errT = pcall(S.holdTies) -- HM-72
    if not okT then
        emit("ERROR", { { "where", "holdTies" }, { "what", errT } })
    end
end

-- hlamp_wlist host|client: lists the shared entities (listWorld). HM-57: a
-- game that was already at its menu runs this script, and its app asks for
-- the list, before the map's logic_auto entities have fired: what they
-- spawn (a point_template's console, its tanks and battery) isn't there yet
-- and they are still there themselves. So the list waits until 1 s of game
-- time after the script started (S.listAfter); the think lists then.
Convars:RegisterCommand("hlamp_wlist", function(_, role)
    role = (role == "host") and "host" or "client"
    if Time() < S.listAfter then
        S.listPending = role
        return
    end
    S.listPending = nil
    S.listWorld(role)
end, "HLA-MP: list the shared entities (host or client)", 0)

-- hlamp_wids n_id,n_id,...: gives a client's listed entities the host's ids.
-- (Not n:id: the console splits arguments at ":".)
Convars:RegisterCommand("hlamp_wids", function(_, pairsText)
    local w = W()
    for n, id in string.gmatch(pairsText or "", "(%d+)_(%d+)") do
        local e = w.byN[tonumber(n)]
        id = tonumber(id)
        if w.stripped[e] then
            w.stripped[id] = true
        elseif valid(e) then
            assign(w, e, id)
        elseif id ~= nil then
            S.lostAtList(w, tonumber(n), id)
        end
    end
end, "HLA-MP: give listed entities the host's ids", 0)

-- HM-82: listed entity n went before its id came (this game's own logic
-- removed it). Our own unbound copy of it near its place, if this game made
-- one again, is bound; otherwise the id keeps what the listing saw (class,
-- model, name, place), so every look reports it gone (WOBS ok=0) and the
-- desync repair makes it again (hlamp_wrevive). Answers WLOST id= class=
-- name= bound=<0|1>.
S.lostAtList = function(w, n, id)
    local info = w.listInfo and w.listInfo[n]
    if info == nil or w.byId[id] ~= nil then
        return
    end
    local own = nil
    if info.name ~= nil and info.t ~= nil then
        own = S.ownUnbound(w, info.class, info.name, info.t)
    end
    if own ~= nil then
        assign(w, own, id)
    else
        w.classOf[id] = info.class
        w.modelOf[id] = info.model
        w.nameOf[id] = info.name
        w.pos[id] = info.t
    end
    emit("WLOST", { { "id", id }, { "class", info.class }, { "name", info.name or "-", 128 },
        { "bound", own ~= nil and 1 or 0 } })
end

-- hlamp_wready: a client's ids are all given; reports start. Answers WREADY.
Convars:RegisterCommand("hlamp_wready", function()
    ready(W())
end, "HLA-MP: start reporting the shared entities", 0)

-- hlamp_wid <n> <id>: the host's app gives a spawned entity its id.
Convars:RegisterCommand("hlamp_wid", function(_, n, id)
    local w = W()
    local e = w.byN[tonumber(n)]
    id = tonumber(id)
    if id == nil or e == nil then
        return
    end
    w.byN[tonumber(n)] = nil
    if valid(e) then
        assign(w, e, id)
    elseif not w.gone[id] then
        -- HM-50: it went before its id came back (a trigger_once touched
        -- and removed at once, the WSPAWN to hlamp_wid round trip slowed):
        -- nothing would ever say so, and every other game would keep the
        -- copy the host's state makes. Reported gone now, as pollWorld would.
        w.gone[id] = true
        w.known[id] = { flags = WF_REMOVED }
        emit("WGONE", { { "id", id }, { "by", "world" } })
    end
end, "HLA-MP: give a spawned entity its id", 0)

-- For the modules loaded after this one.
S.has = has
S.WF_REMOVED = WF_REMOVED
S.WF_BROKEN = WF_BROKEN
S.POLL = POLL
S.SCAN = SCAN
S.PROP_FAST = PROP_FAST
S.PRESS_MERGE = PRESS_MERGE
S.W = W
S.health = health
S.listable = listable
S.prefixed = prefixed
S.fire = fire
S.DAMAGE_OUTPUTS = DAMAGE_OUTPUTS
S.CAUSE_WINDOW = CAUSE_WINDOW
S.GRAB_RANGE = GRAB_RANGE
S.moved = moved
S.PROP_SLOW = PROP_SLOW
S.MOVING = MOVING
S.MOVES_PER_LINE = MOVES_PER_LINE
S.FOLLOW_WAIT = FOLLOW_WAIT
S.GRACE = GRACE
S.SETTLE = SETTLE
S.SETTLE_MAX = SETTLE_MAX
S.STILL_STEP = STILL_STEP
S.REST_TOL = REST_TOL
S.REST_ANG = REST_ANG
S.REST_HOLD = REST_HOLD
S.REST_FIXES = REST_FIXES
S.DRIFT_TIME = DRIFT_TIME
S.DRIFT_UNITS = DRIFT_UNITS
S.BODY_REACH = BODY_REACH
S.THROW_MAX = THROW_MAX
S.WF_OPEN = WF_OPEN
S.WF_LOCKED = WF_LOCKED
S.WF_SOLVED = WF_SOLVED
S.WF_ON = WF_ON
S.TOUCH = TOUCH
S.DOOR_AWAY = DOOR_AWAY
S.DOOR_STILL = DOOR_STILL
S.assign = assign
S.WF_MOVING = WF_MOVING
S.RANDOM_LOGIC = RANDOM_LOGIC
S.wordSet = wordSet
S.DOORS = DOORS
S.PRESS = PRESS
S.DOOR_OUTPUTS = DOOR_OUTPUTS
S.DOOR_STEP = DOOR_STEP
S.DOOR_GRACE = DOOR_GRACE
S.DOOR_NEAR = DOOR_NEAR
S.DOOR_PLACE = DOOR_PLACE
S.DOOR_ANSWER = DOOR_ANSWER
S.PRESS_ECHO = PRESS_ECHO
S.TOUCH_WAIT = TOUCH_WAIT
S.TRIGGER_ROOM = TOUCH_ROOM
