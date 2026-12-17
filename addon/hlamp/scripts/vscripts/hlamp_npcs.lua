-- HLA-MP: enemies, a module of hlamp_main.lua (P-5).
--
-- What it holds: enemies (HM-32: the host's AI drives them, a client's game
-- draws each with a puppet moved by the host's samples), with their kinds
-- (KINDS), looks and clothing (HM-52, HM-97, HM-114), what they carry and
-- drop (HM-35, HM-77, HM-113), barnacles (HM-49), pieces (HM-95), ranged
-- shots at avatars (HM-96), grenades (HM-113), the puppets' collision
-- (HM-62), scripted animations (HM-55), shots (HM-53) and thrown objects
-- (HM-56) on enemies, and their console commands (hlamp_wnpc, hlamp_wss,
-- hlamp_wscript, hlamp_wshoot, hlamp_wlook, hlamp_whit, hlamp_whurt,
-- hlamp_wdamage, hlamp_wnpcinfo, hlamp_wnpcspawn, hlamp_whealth, ...).
-- hlamp_enemies.lua is a research probe, not this.
--
-- hlamp_main.lua loads it near its end with DoIncludeScript into its own
-- scope, every time hlamp_main starts (docs/research/lua-modules.md), so it
-- sees the same HLAMP table. It can't see hlamp_main.lua's locals: the
-- helpers it uses come through S, below.

local S = HLAMP
local emit = S.emit
local valid = S.valid
local fire = S.fire
local transformOf = S.transformOf
local wrap = S.wrap
local vec3 = S.vec3
local fmt = S.fmt
local DAMAGE_OUTPUTS = S.DAMAGE_OUTPUTS
local prefixed = S.prefixed
local listable = S.listable
local W = S.W
local health = S.health
local localPlayer = S.localPlayer
local setAt = S.setAt

---------------------------------------------------------------------------
-- Enemies (HM-32; docs/systems/shared-world.md, "Enemies"; the measurements are in
-- docs/research/enemies.md, "As built (HM-32)"). Enemies think only in the
-- host's game.
--
-- Host: every NPC_POLL seconds each enemy's place and what it is doing (an
-- animation code, A_* below, from its animgraph parameters and its speed)
-- go out as WNPC lines, while it moves or changes and at least every
-- NPC_KEEP seconds. Its health and death go as state (WHP, WGONE). Soldiers
-- fight another player through its stand-in with their own AI; zombies and
-- headcrabs are only walked near it, a manhack flown to it once (P-8,
-- HM-322, HM-323: S.OWN_AI; hlamp_standins.lua sends their hits). For the other kinds, when the nearest player to an enemy is another player's
-- avatar, the host's addon sends the enemy after it (an aiscripted_schedule
-- to a target kept at the avatar's feet: the host's AI knows only its own
-- player) and, within reach, plays its attack and reports the hit
-- (WNPCHIT): that player's game owns its health.
--
-- Client: each enemy's own copy is asleep and hidden (map-placed ones are
-- replaced at load by a sleeping copy at the same place, with the same
-- class, name and model), kept HP_PAD above the host's health so it never
-- dies by itself. A prop_dynamic puppet with the same model draws it,
-- moved with the host's samples (hlamp_wnpc) and playing the animation for
-- the host's code. HM-53: the puppet is solid, so this player's shots hit
-- its hitboxes in the pose the player sees; the copy is bone merged onto
-- it (posed alike, and no longer hit). A shot is placed on the puppet and
-- reported (WHIT) with the part it met. On the host's death state the copy
-- and the puppet go and a ragdoll falls where the puppet stood.

-- Animation codes, the same numbers as hlamp_net::enemies::anim (a test
-- checks).
local A_IDLE = 0
local A_WALK = 1
local A_RUN = 2
local A_ATTACK = 3
local A_ATTACK2 = 4
local A_FLINCH = 5
local A_THREAT = 6

local NPC_POLL = 0.05     -- host: seconds between looks at the enemies (20 a second)
local NPC_KEEP = 1.0      -- host: an enemy that doesn't change is still sent this often
local NPC_STEP = 0.5      -- units an enemy must move (degrees: 2x) to be sent again
local NPC_WALK = 8        -- units a second: slower counts as standing
local NPC_RUN = 90        -- units a second: faster counts as running
local NPCS_PER_LINE = 6
local HP_PAD = 100000     -- client: a copy's health is kept this far above the host's
local CHASE_LOOK = 0.25   -- host: seconds between looks for other players near enemies
local CHASE_RANGE = 768   -- an avatar this near an enemy, and nearer than our player, is chased
local CHASE_AGAIN = 48    -- the avatar moved this far from where the enemy was sent: sent again
local CHASE_EVERY = 2.0   -- seconds: a chasing enemy is sent again at least this often
local ATTACK_HIT = 0.6    -- seconds from the start of an attack to its hit
local ATTACK_END = 1.0    -- seconds the attack parameter stays set
local ATTACK_REST = 1.6   -- seconds between attacks
local EYE = 64            -- an avatar's eyes above its feet (no-VR players)
local RENAME_BACK = 0.2   -- seconds a chased enemy keeps the name its schedule found it by
local WAKE_EVERY = 5.0    -- HM-329: seconds between wakes of one enemy (S.wakeAt), and of no own hit before one
local WAKE_FOR = 1.0      -- HM-329: seconds a wake's schedule is kept before it is removed
local STANDOFF = 0.75     -- HM-332: a "near" kind is walked to this much of its `near` from the avatar
local FLOOR_MASK = 33570827

-- Kinds of enemy (by class prefix): the animgraph parameters that say what
-- it is doing (first set one wins), the animation the puppet plays for each
-- code, the parameter that makes it attack, its reach and a hit's damage.
-- Names are the models' own (docs/research/enemies.md).
local KINDS = {
    -- HM-95: the manhack flies. Its graph parameters read false whatever it
    -- does (probes s64, s65), so its speed says what it does, and its
    -- attack (it has no attack parameter) is sent while the addon has it
    -- attack another player's avatar. A prop_dynamic of its model spins its
    -- blades only playing manhack_blade_spin (s66, s68), so the puppet plays
    -- that throughout. It is sent at an avatar's chest (flyAt units above
    -- its feet); its hit on a player without a headset took 3 or 4 health,
    -- about every 5 s (s66). Its death breaks it into eight gibs and a
    -- camera ragdoll (s66): break pieces are each game's own (HM-45), so a
    -- client's game makes the same pieces where its puppet was (pieces,
    -- ragdoll) instead of a ragdoll of its model. pieceDir: where the
    -- models of its pieces are (hlamp_wnpcinfo counts them).
    {
        prefix = "npc_manhack", reach = 48, dmg = 3, rest = 5.0, flyAt = 48,
        ragdoll = "models/creatures/manhack/manhack_camera_ragdol.vmdl",
        pieceDir = "models/creatures/manhack/",
        pieces = {
            "manhack_body_gib_1", "manhack_blades_gib", "manhack_wings_gib_0", "manhack_wings_gib_1",
            "manhack_wings_gib_2", "manhack_wings_gib_2", "manhack_wings_gib_4", "manhack_wings_gib_5",
        },
        params = {},
        anims = {
            [A_IDLE] = "manhack_blade_spin",
            [A_WALK] = "manhack_blade_spin",
            [A_RUN] = "manhack_blade_spin",
            [A_ATTACK] = "manhack_blade_spin",
        },
    },
    -- HM-96: the Combine grunt (npc_combine_s, model combine_grunt, graph
    -- combine_soldier_new_content_procedural). Probe s72: b_firing is set
    -- while it fires (bursts of 7 damage a hit on a zombie,
    -- sk_npc_dmg_smg1), b_aim while it aims standing, b_combat throughout a
    -- fight; b_walking reads true even standing, so its speed says walk or
    -- run. 70 health. Its gun (weapon_smg1) and what it carries
    -- (item_hlvr_grenade_frag, a clip) are its own children: on a client
    -- they stay on the copy, bone merged onto the puppet (s73). A puppet
    -- plays these names (s73, s74: shoot_SMG_gest and tightpose_walking_combat
    -- hold one frame on a prop_dynamic). ranged: it shoots an avatar from
    -- `reach` units when nothing in the world is between them (stopping
    -- there), `shots` hits a burst `shotEvery` s apart, its gun's sound
    -- (`fire`) every `fireEvery` s while a client's puppet fires. loops:
    -- codes that loop for this kind besides LOOPS. A "still" parameter
    -- counts only while it stands.
    {
        prefix = "npc_combine_s", reach = 400, dmg = 7, attack = "b_firing", ranged = true,
        shots = 2, shotEvery = 0.35, burst = 1.2, rest = 2.0,
        fire = "CombineSMG.Fire", fireEvery = 0.12,
        -- HM-113: it throws a grenade at an avatar it is after, its first
        -- `first` s into the chase and then every `every` s, from `from`
        -- units or more; b_throw_grenade is held `hold` s (s79, s80).
        -- HM-322: no longer chased (S.OWN_AI), so only hlamp_wnpcthrow uses
        -- `hold` and `every`; its own AI throws the rest.
        grenade = { first = 4, every = 12, from = 120, hold = 1.5 },
        -- HM-337: the game scales a shot on a soldier by its own values
        -- (sk_combine_dmg_head 1.5, the rest 1), not sk_npc_head and
        -- sk_npc_chest (RQ-33; the soldier's bullets on a soldier took 10
        -- or 11 at the head for 7, HM-335 s199).
        head = "eyes", body = "chest", headScale = "sk_combine_dmg_head", bodyScale = "sk_combine_dmg_chest",
        loops = { [A_ATTACK] = true },
        params = {
            { "b_throw_grenade", A_ATTACK2 }, { "b_firing", A_ATTACK },
            { "b_stagger", A_FLINCH }, { "b_aim", A_THREAT, "still" },
        },
        anims = {
            [A_IDLE] = "idle_rifle_lowered",
            [A_WALK] = "motion_match_walk_01",
            [A_RUN] = "sprint_alt_tight_n",
            [A_ATTACK] = "combatidle",
            [A_ATTACK2] = "com_grunt_grenade_throw_all",
            [A_FLINCH] = "stumble_n",
            [A_THREAT] = "combatidle",
        },
    },
    -- HM-97: citizens (npc_vr_citizen_male and _female, graph `citizens`)
    -- don't fight: passive, so the host never sends one after a player and
    -- a client's puppet of one removed by the map (a Kill, not a death)
    -- leaves no ragdoll. Their graph's sequence and parameters say nothing
    -- of what they play (probe s75: `idle_subtle` and cycle 0 throughout),
    -- so their speed says idle, walk or run, and their scripted sequences
    -- (26 in a1_intro_world) are the host's, as an enemy's (HM-55). Both
    -- models have these names.
    {
        prefix = "npc_vr_citizen", passive = true, head = "eyes", body = "eyes",
        params = {},
        anims = {
            [A_IDLE] = "idle_subtle",
            [A_WALK] = "walk_n",
            [A_RUN] = "run_n",
        },
    },
    -- HM-120: scripted props and stand-ins (npc_furniture: scanners, scene
    -- cops, the strider, dropships, pigeons, bikes; generic_actor: Olga, the
    -- van's scanner). No AI: they only play the map's scripted sequences,
    -- which run in the host's game alone (HM-55's sharing), and a script
    -- can't play a sequence on one (probe s82: SetAnimation does nothing,
    -- ResetSequence names it but never moves it), so a puppet plays the
    -- host's by name. A scene kind's idle is what its own entity plays when
    -- its puppet is made (each has its own model); it is never a carrier
    -- (HM-77: what rides it is HM-108's). A client's map-placed one is
    -- replaced by a sleeping copy as an enemy is, but the copy is never
    -- bone merged onto the puppet: merging a1_intro_world's slat blinds
    -- (curtains_choreo_rigged_slats) closed the game (probe s83).
    {
        prefix = "npc_furniture", passive = true, scene = true, params = {}, anims = {},
    },
    {
        prefix = "generic_actor", passive = true, scene = true, params = {}, anims = {},
    },
    -- (HM-361: a generic_actor of GRAPH_ACTORS is drawn by a client's own
    -- copy instead; see S.graphActor.)
    -- HM-369: Jeff (npc_zombie_blind, a3_distillery), before the zombie's
    -- entry, which would take him by prefix. He is blind and hunts by
    -- sound, his only attack is a grab that ends the player (no damage
    -- number), and nothing hurts him (s144, s145; coop-requirements.md,
    -- "npc_zombie_blind"). So he is passive: the host never sends him
    -- after another player's avatar and he never plays a zombie's swipe
    -- (his own AI hunts the host's game's noises), and a map Kill (it
    -- remakes him 14 times) leaves no ragdoll on a client. unhurt: a
    -- client's shot is never dealt to him, as the game deals none. His
    -- puppet plays his model's own names (blind-zombie-sequences.txt) by
    -- his graph's parameters; no flinch, as nothing hurts him.
    {
        prefix = "npc_zombie_blind", passive = true, unhurt = true, attack = "b_kill_player",
        params = {
            { "b_kill_player", A_ATTACK }, { "b_melee", A_ATTACK2 },
            { "b_alert", A_THREAT, "still" },
        },
        anims = {
            [A_IDLE] = "blind_zombie_wander_idle_base",
            [A_WALK] = "blind_zombie_wander_walk_n_base",
            [A_RUN] = "blind_zombie_aware_walk_n_base",
            [A_ATTACK] = "blind_zombie_kill_player_0",
            [A_ATTACK2] = "temp_object_melee",
            [A_THREAT] = "blind_zombie_aware_idle_01",
        },
    },
    {
        prefix = "npc_zombie", reach = 72, dmg = 10, attack = "b_melee",
        -- HM-322: npc_zombie's scripted walk stops this near the avatar (its
        -- own AI swiped a stand-in 48 units off, s163).
        near = 40,
        -- HM-53: the attachments that mark its head and body, and the skill
        -- value the game scales a head shot by (bodyScale, a body shot's:
        -- sk_npc_chest when a kind has none).
        head = "eyes", body = "chest", headScale = "sk_zombie_dmg_head",
        params = {
            { "b_melee", A_ATTACK }, { "b_swat", A_ATTACK2 },
            { "b_aiinterrupt_flinch", A_FLINCH }, { "b_sprinting", A_RUN },
            { "b_walking", A_WALK }, { "b_rage", A_THREAT },
        },
        anims = {
            [A_IDLE] = "zombie_classic_stand_idle_aware_01",
            [A_WALK] = "zombie_classic_stumble_n_loop_01",
            [A_RUN] = "zombie_classic_sprint_n_v2_01_loop",
            [A_ATTACK] = "zombie_classic_attack_a_01",
            [A_ATTACK2] = "zombie_classic_attack_b_01",
            [A_FLINCH] = "zombie_flinch_chest2",
            [A_THREAT] = "zombie_classic_stand_idle_raging",
        },
    },
    -- HM-94: the fast headcrab wears the older headcrab model
    -- (models/creatures/headcrab, graph `headcrab`): the classic's
    -- parameters, its own animation names. Before the classic's entry,
    -- which would take it by prefix.
    {
        prefix = "npc_headcrab_fast", reach = 96, dmg = 5, attack = "b_ranged_attack",
        near = 80, far = 160, -- HM-323: walked this near, then its own AI until this far
        params = {
            { "b_ranged_attack", A_ATTACK2 }, { "b_hug_player_face", A_ATTACK },
            { "b_aiinterrupt_flinch", A_FLINCH }, { "b_threat_display", A_THREAT },
            { "b_running", A_RUN }, { "b_walking", A_WALK },
        },
        anims = {
            [A_IDLE] = "headcrab_idle",
            [A_WALK] = "headcrab_walk",
            [A_RUN] = "headcrab_run",
            [A_ATTACK] = "headcrab_jumpattack",
            [A_ATTACK2] = "headcrab_jumpattack",
            [A_FLINCH] = "headcrab_impact_onspot",
            [A_THREAT] = "headcrab_rearup",
        },
    },
    -- HM-94: the poison headcrab (models/creatures/headcrab_black, graph
    -- `headcrab_black`) has no walking or running parameters (its speed
    -- says which: it walks at 24 units a second, scurries at 87) and its
    -- `b_panicking` is set even standing still, so it isn't read. 50
    -- health; a bite takes what the game's poison adds up to
    -- (`sk_headcrab_poison_accumulate_dmg_amt`, 25), without the slow
    -- giving back.
    {
        prefix = "npc_headcrab_black", reach = 96, dmg = 25, attack = "b_ranged_attack",
        -- HM-323: walked this near, then its own AI until this far. HM-332:
        -- 160 and 320, not 80 and 160: walked to 80 it came in to 25 to 55,
        -- too near to leap, so its own AI backed off to about 170 (up to
        -- 310) before leaping, as against the host's own player (probes s189,
        -- s190), and a walk again at 160 cut that every time.
        near = 160, far = 320,
        params = {
            { "b_ranged_attack", A_ATTACK2 }, { "b_aiinterrupt_flinch", A_FLINCH },
            { "b_threat_display", A_THREAT },
        },
        anims = {
            [A_IDLE] = "headcrabblack_idle",
            [A_WALK] = "walk_n",
            [A_RUN] = "headcrabblack_scurry",
            [A_ATTACK] = "headcrabblack_jumpattack",
            [A_ATTACK2] = "headcrabblack_jumpattack",
            [A_FLINCH] = "headcrabblack_flinch_small",
            [A_THREAT] = "headcrabblack_threatdisplay",
        },
    },
    -- HM-94: the armored headcrab: the classic's graph and animations; its
    -- only attachment is `eye`, so it is hit anywhere, as the classic is.
    -- Its shell isn't modelled: a client's shot on it counts (see
    -- docs/research/enemies.md, "Armored, poison and fast headcrabs"). The
    -- game's bullets from the front take nothing (HM-335 s199, s200), but a
    -- script's damage goes through the shell from any side and which side
    -- is soft was never seen, so HM-337 leaves it open for m5's VR checks.
    {
        prefix = "npc_headcrab_armored", reach = 96, dmg = 5, attack = "b_ranged_attack",
        -- HM-323: walked this near, then its own AI until this far. HM-332:
        -- 160 and 320, not 80 and 160: walked to 80 it came in to 25 to 55,
        -- too near to leap, so its own AI backed off to about 170 (up to
        -- 310) before leaping, as against the host's own player (probes s189,
        -- s190), and a walk again at 160 cut that every time.
        near = 160, far = 320,
        -- params and anims: the classic's, set below.
    },
    {
        prefix = "npc_headcrab", reach = 96, dmg = 5, attack = "b_ranged_attack",
        -- HM-323: walked this near, then its own AI until this far. HM-332:
        -- 160 and 320, not 80 and 160: walked to 80 it came in to 25 to 55,
        -- too near to leap, so its own AI backed off to about 170 (up to
        -- 310) before leaping, as against the host's own player (probes s189,
        -- s190), and a walk again at 160 cut that every time.
        near = 160, far = 320,
        params = {
            { "b_ranged_attack", A_ATTACK2 }, { "b_hug_player_face", A_ATTACK },
            { "b_aiinterrupt_flinch", A_FLINCH }, { "b_threat_display", A_THREAT },
            { "b_running", A_RUN }, { "b_walking", A_WALK },
        },
        anims = {
            [A_IDLE] = "headcrab_classic_idle",
            [A_WALK] = "headcrab_classic_walk",
            [A_RUN] = "headcrab_classic_run",
            [A_ATTACK] = "headcrab_classic_jumpattack",
            [A_ATTACK2] = "headcrab_classic_jumpattack",
            [A_FLINCH] = "headcrab_classic_flinch_03",
            [A_THREAT] = "headcrab_classic_threatdisplay",
        },
    },
}
-- HM-94: the armored headcrab's model (models/creatures/headcrab_armored)
-- runs the classic's graph and has the same animation names. (No new
-- local for the shared tables: this chunk is at Lua's limit of locals.)
KINDS[#KINDS - 1].params = KINDS[#KINDS].params
KINDS[#KINDS - 1].anims = KINDS[#KINDS].anims
-- Codes that loop (the puppet's default animation); the rest play once and
-- go back to the loop.
local LOOPS = { [A_IDLE] = true, [A_WALK] = true, [A_RUN] = true, [A_THREAT] = true }

local function kindOf(class)
    for _, k in ipairs(KINDS) do
        if class ~= nil and string.sub(class, 1, #k.prefix) == k.prefix then
            return k
        end
    end
    return nil
end
S.kindOf = kindOf

-- HM-361: scripted actors only their animgraph drives (no scripted
-- sequence; map logic sets graph parameters and looks): a1_intro_world's
-- snark in its jar. A puppet can't show one: a prop_dynamic_override of
-- the snark has no graph parameters (probe: GetGraphParameter gave nil and
-- b_hungry changed nothing) and stood upright in the jar beside the hidden
-- copy, where the host's lay curled up asleep. So a client's game keeps its
-- own actor awake and drawn, and the host's inputs to it come as story cues
-- (tools/storycues.py's GRAPH_ACTORS, the same models: a test checks). Its
-- puppet is still made, hidden, so it is listed and followed as any scene
-- kind is.
local GRAPH_ACTORS = {
    ["models/creatures/snark/snark.vmdl"] = true,
}
S.GRAPH_ACTORS = GRAPH_ACTORS

function S.graphActor(e)
    local okC, class = pcall(function() return e:GetClassname() end)
    if not okC or class ~= "generic_actor" then
        return false
    end
    local okM, model = pcall(function() return e:GetModelName() end)
    return okM and GRAPH_ACTORS[model] == true
end

local function graphBool(e, name)
    local ok, v = pcall(function() return e:GetGraphParameter(name) end)
    return ok and v == true
end

local function setGraph(e, name, on)
    local ok = pcall(function() e:SetGraphParameterBool(name, on) end)
    if not ok then
        pcall(function() e:SetGraphParameter(name, on) end)
    end
end

local function flatDist(a, b)
    return math.sqrt((a.x - b.x) ^ 2 + (a.y - b.y) ^ 2)
end

-- Client: a map-placed enemy is awake when the addon starts and can't be
-- put to sleep (HM-27), so it is replaced by a sleeping, hidden copy at the
-- same place, with the same class, name and model.
local function sleepCopy(e)
    local okC, class = pcall(function() return e:GetClassname() end)
    if not okC then
        return e
    end
    local p = e:GetAbsOrigin()
    local a = e:GetAnglesAsVector()
    local kv = {
        origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
        angles = string.format("%.3f %.3f %.3f", a.x, a.y, a.z),
        sleepstate = "3",
        rendermode = "10",
    }
    local name = e:GetName()
    if name ~= nil and name ~= "" then
        kv.targetname = name
    end
    local model = e:GetModelName()
    if model ~= nil and model ~= "" then
        kv.model = model
    end
    local ok, copy = pcall(SpawnEntityFromTableSynchronous, class, kv)
    if not ok or not valid(copy) then
        return e -- left as it was: it thinks here (counted in WNPCREADY)
    end
    -- HM-35: what it carries (a zombie's clip) moves to the copy, or it
    -- would go with it.
    S.moveChildren(e, copy)
    UTIL_Remove(e)
    return copy
end
S.sleepCopy = sleepCopy

-- HM-77 (client): the physics props enemy copy e holds are handed to its
-- puppet, kept where they are (n.carried lists them, so the death lets
-- them go before the puppet is removed).
S.carryOn = function(e, pup, n)
    local ok, kids = pcall(function() return e:GetChildren() end)
    if not ok or type(kids) ~= "table" then
        return
    end
    for _, c in pairs(kids) do
        if valid(c) and prefixed(c:GetClassname(), S.CARRIED) then
            local t = transformOf(c)
            local okP = pcall(function()
                c:SetParent(pup, "")
                setAt(c, t)
            end)
            if okP then
                n.carried = n.carried or {}
                table.insert(n.carried, c)
            end
        end
    end
end

-- HM-77 (client): enemy n lets go of what it holds (it died): dropped where
-- it is, to fall by this game's physics until the host's rest comes.
S.dropCarried = function(n)
    for _, c in ipairs(n.carried or {}) do
        if valid(c) then
            local t = transformOf(c)
            pcall(function()
                c:SetParent(nil, "")
                setAt(c, t)
            end)
        end
    end
    n.carried = nil
end

-- HM-35: hands entity e's children (an item an enemy carries) to `to`, or
-- lets them go where they are when `to` is nil. Removing an entity removes
-- its children; the host's enemy drops what it carries when it dies.
S.moveChildren = function(e, to)
    local ok, kids = pcall(function() return e:GetChildren() end)
    if not ok or type(kids) ~= "table" then
        return 0
    end
    local n = 0
    for _, c in pairs(kids) do
        if valid(c) then
            local okP = pcall(function()
                if to ~= nil then
                    c:SetParent(to, "")
                else
                    c:SetParent(nil, "")
                end
            end)
            if okP then
                n = n + 1
            end
        end
    end
    return n
end

-- HM-113 (client): the host's enemy died; its copy e drops what it carried
-- that the host's world has (by id: a map-placed enemy's clip, HM-35), and
-- removes the items it carries that the host's world doesn't (a template's
-- enemy's, made with it in each game): the host's enemy's own, let go,
-- comes as a shared spawn (S.nadeTick). Anything else is let go as before.
S.dropKids = function(w, e)
    local ok, kids = pcall(function() return e:GetChildren() end)
    if not ok or type(kids) ~= "table" then
        return
    end
    for _, c in pairs(kids) do
        if valid(c) then
            local okC, class = pcall(function() return c:GetClassname() end)
            if w.idOf[c] == nil and okC and type(class) == "string" and string.sub(class, 1, 5) == "item_" then
                w.dropGone = (w.dropGone or 0) + 1
                UTIL_Remove(c)
            else
                pcall(function() c:SetParent(nil, "") end)
            end
        end
    end
end

local function setCopyHealth(n, hp)
    if hp == nil or not valid(n.copy) then
        return
    end
    n.base = math.max(hp, 0) + HP_PAD
    pcall(function() n.copy:SetMaxHealth(n.base) end)
    pcall(function() n.copy:SetHealth(n.base) end)
end

-- HM-52: how an enemy looks. The game picks it at random when the enemy
-- spawns, separately in every game: its body parts (the mesh group mask),
-- its material group, and clothing its model attaches by itself (a
-- zombie's jacket: a prop_dynamic child following its bones). The host
-- reads it (WLOOK, as state) and every client sets it on its puppet, its
-- copy and its ragdoll. Text form: hash,mask,scale,r,g,b[,model...]
-- (hlamp_net::enemies::Look; at most LOOK_MAX characters).
-- In a do-block: the main chunk may hold at most 200 locals at once.
do
    local LOOK_MAX = 255
    local LOOK_EVERY = 2.0    -- host: seconds between looks at an enemy's look
    local LOOK_AGAIN = 10.0   -- host: an unchanged look is sent again this often

    local function bigNum(v)
        if type(v) == "number" then
            return string.format("%.0f", v)
        end
        return tostring(v)
    end

    -- The bits (0 to 63) of a whole number written in decimal. The mesh
    -- group mask is a 64-bit value a Lua number can't hold exactly: the game
    -- gives it as a userdata whose text is exact, and it can only be set
    -- from such a userdata, bit by bit (SetBit, ClearBit; s28).
    local function decBits(text)
        local digits = {}
        for c in string.gmatch(text, "%d") do
            table.insert(digits, tonumber(c))
        end
        local bits = {}
        for i = 0, 63 do
            local rem, any = 0, false
            for j = 1, #digits do
                local cur = rem * 10 + digits[j]
                digits[j] = math.floor(cur / 2)
                rem = cur % 2
                any = any or digits[j] ~= 0
            end
            bits[i] = rem == 1
            if not any then
                for k = i + 1, 63 do
                    bits[k] = false
                end
                break
            end
        end
        return bits
    end

    -- Sets entity e's mesh group mask to the one written in `text`.
    local function setMask(e, text)
        local m = e:GetMaterialGroupMask()
        if type(m) ~= "userdata" then
            e:SetMaterialGroupMask(tonumber(text))
            return
        end
        local bits = decBits(text)
        for i = 0, 63 do
            if bits[i] ~= m:IsBitSet(i) then
                local r
                if bits[i] then
                    r = m:SetBit(i)
                else
                    r = m:ClearBit(i)
                end
                if type(r) == "userdata" then
                    m = r
                end
            end
        end
        e:SetMaterialGroupMask(m)
    end

    -- The folder of an entity's model ("models/characters/citizens/"), or nil.
    local function folderOf(e)
        local ok, m = pcall(function() return e:GetModelName() end)
        if not ok or type(m) ~= "string" then
            return nil
        end
        return string.match(m, "^(.*/)[^/]+$")
    end

    -- HM-97: whether k, a child of e, is clothing e's model attached: a
    -- prop_dynamic whose model is in the same folder as e's (a zombie's
    -- jacket, a citizen's jacket, trousers, shoes and hair), not a prop of
    -- the map parented to it (a citizen's choreo bread).
    S.isClothing = function(k, e)
        if not valid(k) or k:GetClassname() ~= "prop_dynamic" then
            return false
        end
        local dir = folderOf(e)
        return dir ~= nil and folderOf(k) == dir
    end

    -- HM-114: whether e is clothing its wearer's model attached by itself
    -- (a zombie's jacket): on an enemy, its puppet or copy (S.carrier), or
    -- a corpse of the map (prop_ragdoll). Each game picks it at random (on
    -- a2_train_yard the host's corpse had a jacket, the client's two others
    -- did), so it is part of its wearer (an enemy's look, HM-52), never a
    -- shared entity of its own: not listed, spawned or reported unknown.
    S.worn = function(e)
        local okP, par = pcall(function() return e:GetMoveParent() end)
        if not okP or not valid(par) then
            return false
        end
        local okC, pc = pcall(function() return par:GetClassname() end)
        if not okC or (pc ~= "prop_ragdoll" and S.carrier(e) == nil) then
            return false
        end
        return S.isClothing(e, par)
    end

    -- The clothing an entity's model attached to it.
    local function clothesOf(e)
        local out = {}
        local ok, kids = pcall(function() return e:GetChildren() end)
        if not ok or type(kids) ~= "table" then
            return out
        end
        for _, k in pairs(kids) do
            if S.isClothing(k, e) then
                local okP, parent = pcall(function() return k:GetMoveParent() end)
                if not okP or parent == nil or parent == e then
                    table.insert(out, k)
                end
            end
        end
        return out
    end

    local function lookOf(e)
        if not valid(e) then
            return nil
        end
        local ok, text = pcall(function()
            local hash = e:GetMaterialGroupHash()
            if type(hash) == "number" and hash < 0 then
                hash = hash + 4294967296
            end
            local mask = e:GetMaterialGroupMask()
            local scale = e:GetModelScale() or 1
            local c = e:GetRenderColor()
            local parts = {
                bigNum(hash), (type(mask) == "userdata" and tostring(mask) or bigNum(mask)), string.format("%d", math.floor(scale * 100 + 0.5)),
                string.format("%d", math.floor(c.x + 0.5)), string.format("%d", math.floor(c.y + 0.5)),
                string.format("%d", math.floor(c.z + 0.5)),
            }
            local s = table.concat(parts, ",")
            -- HM-97: each clothing model by its name alone (its folder is
            -- the entity's model's, as clothesOf takes only such, and
            -- `.vmdl` left out), and a tinted one (a citizen's jacket) with
            -- its colour as `.rrggbb`: a citizen's four fit.
            for _, k in ipairs(clothesOf(e)) do
                local m = k:GetModelName()
                local name = m and string.match(m, "^.*/([%w_%-]+)%.vmdl$")
                if name ~= nil then
                    local kc = k:GetRenderColor()
                    local r, g, b = math.floor(kc.x + 0.5), math.floor(kc.y + 0.5), math.floor(kc.z + 0.5)
                    if r ~= 255 or g ~= 255 or b ~= 255 then
                        name = name .. string.format(".%02x%02x%02x", r, g, b)
                    end
                    if #s + 1 + #name <= LOOK_MAX then
                        s = s .. "," .. name
                    end
                end
            end
            return s
        end)
        if ok then
            return text
        end
        return nil
    end

    local function parseLook(text)
        if text == nil then
            return nil
        end
        local f = {}
        for part in string.gmatch(text, "[^,]+") do
            table.insert(f, part)
        end
        if #f < 6 then
            return nil
        end
        local look = {
            hash = tonumber(f[1]), mask = f[2], scale = tonumber(f[3]),
            r = tonumber(f[4]), g = tonumber(f[5]), b = tonumber(f[6]), clothes = {},
        }
        if look.hash == nil or not string.find(look.mask, "^%d+$") or look.scale == nil or look.b == nil then
            return nil
        end
        for i = 7, #f do
            table.insert(look.clothes, f[i])
        end
        return look
    end

    -- Sets a look on an entity. `clothes`: also replace its clothing with the
    -- host's (followed by bone merge, as the game's own is); `color`: also its
    -- render colour (not on the hidden copy, which is kept invisible).
    local function setLook(e, look, clothes, color)
        if not valid(e) or look == nil then
            return
        end
        pcall(function() e:SetMaterialGroupHash(look.hash) end)
        pcall(setMask, e, look.mask)
        if look.scale > 0 then
            pcall(function() e:SetModelScale(look.scale / 100) end)
        end
        if color then
            pcall(function() e:SetRenderColor(look.r, look.g, look.b) end)
        end
        for _, k in ipairs(clothesOf(e)) do
            UTIL_Remove(k)
        end
        if not clothes then
            return
        end
        local p = e:GetAbsOrigin()
        local dir = string.match(e:GetModelName() or "", "^(.*/)[^/]+$") or ""
        for _, item in ipairs(look.clothes) do
            -- HM-97: a name alone is a model in this entity's model's folder,
            -- `.rrggbb` its colour; a full path is taken as it is.
            local m, tint = item, nil
            if not string.find(item, "/") then
                local base, hex = string.match(item, "^([%w_%-]+)%.(%x%x%x%x%x%x)$")
                if base ~= nil then
                    m, tint = base, hex
                end
                m = dir .. m .. ".vmdl"
            end
            -- HM-268: a piece of clothing's model may not be loaded here
            -- (S.spawnReady); one made after its wearer went is removed.
            S.spawnReady("prop_dynamic", {
                model = m,
                origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
                solid = "0",
            }, function(c)
                if not valid(c) then
                    return
                end
                if not valid(e) then
                    UTIL_Remove(c)
                    return
                end
                if tint ~= nil then
                    pcall(function()
                        c:SetRenderColor(tonumber(string.sub(tint, 1, 2), 16), tonumber(string.sub(tint, 3, 4), 16),
                            tonumber(string.sub(tint, 5, 6), 16))
                    end)
                end
                pcall(function() c:FollowEntity(e, true) end)
            end)
        end
    end

    -- Client: the host's look for an enemy, on its puppet and copy.
    local function applyLook(w, id, n)
        local text = w.lookWant[id]
        if n == nil or text == nil or n.lookSet == text then
            return
        end
        local look = parseLook(text)
        if look == nil then
            return
        end
        n.lookSet = text
        setLook(n.puppet, look, true, true)
        setLook(n.copy, look, false, false)
    end

    -- Host: an enemy's look, sent when it is first known and when it changes.
    local function sendLook(id, n, now)
        if n.lookAt ~= nil and now < n.lookAt then
            return
        end
        n.lookAt = now + LOOK_EVERY
        local text = lookOf(n.copy)
        -- Sent again now and then too: the app takes world lines only once
        -- it is ready, and keeps a look that didn't change as it was.
        if text ~= nil and (text ~= n.look or now >= (n.lookAgain or 0)) then
            n.look = text
            n.lookAgain = now + LOOK_AGAIN
            emit("WLOOK", { { "id", id }, { "look", text, LOOK_MAX } })
        end
    end
    S.LOOK_MAX = LOOK_MAX
    S.clothesOf = clothesOf
    S.lookOf = lookOf
    S.parseLook = parseLook
    S.setLook = setLook
    S.applyLook = applyLook
    S.sendLook = sendLook
end

local function playAnim(n, code)
    if n.anim == code or not valid(n.puppet) then
        return
    end
    n.anim = code
    local name = n.kind.anims[code] or n.kind.anims[A_IDLE]
    if name == nil then
        return -- HM-120: a scene kind whose own idle couldn't be read
    end
    if LOOPS[code] or (n.kind.loops ~= nil and n.kind.loops[code]) then
        fire(n.puppet, "SetDefaultAnimation", name)
    end
    fire(n.puppet, "SetAnimation", name)
end

-- HM-49, client: every barnacle in this game is told to leave enemies of
-- this class alone (`SetRelationship <class> D_NU`: a host's barnacle told
-- so let a zombie stand under it, one not told ate it). A barnacle made
-- later (a template) is told by S.barnacleTick. Our player is still eaten.
S.BARNACLE_LOOK = 2.0 -- client: seconds between looks for new barnacles
S.barnaclesIgnore = function(w, class)
    w.npcClasses = w.npcClasses or {}
    w.npcClasses[class] = true
    S.barnacleTick(w, nil)
end
S.barnacleTick = function(w, now)
    if now ~= nil then
        if now - (w.barnacleAt or -S.BARNACLE_LOOK) < S.BARNACLE_LOOK then
            return
        end
        w.barnacleAt = now
    end
    if w.npcClasses == nil then
        return
    end
    w.barnacleTold = w.barnacleTold or setmetatable({}, { __mode = "k" })
    local ok, list = pcall(Entities.FindAllByClassname, Entities, "npc_barnacle")
    if not ok or list == nil then
        return
    end
    for _, b in ipairs(list) do
        if valid(b) then
            local told = w.barnacleTold[b]
            if told == nil then
                told = {}
                w.barnacleTold[b] = told
            end
            for class in pairs(w.npcClasses) do
                if not told[class] then
                    told[class] = true
                    w.barnaclesTold = (w.barnaclesTold or 0) + 1
                    fire(b, "SetRelationship", class .. " D_NU 99")
                end
            end
        end
    end
end

-- A listed enemy got its id. Host: watched. Client: its copy is kept above
-- the host's health and hidden, and a puppet draws it.
-- Host, HM-342: a prop another player's game moves (thrown or held there:
-- its mode here is "player") is played back in this game as a real physics
-- prop, so it can strike the host's enemy and the game deals its own impact
-- damage (OnDamaged names the prop). That player's game already asked for
-- what its strike dealt (HM-56), so the game's blow is undone: the health
-- goes back to what it was after the enemy's last other hit (n.hpSeen). A
-- blow that kills can't be undone. Each hit is kept, the last HURT_KEEP as
-- <time>:<health after>:<attacker's class>[:undone] (hlamp_wnpcinfo's
-- `hurts`, for checks' messages).
local HURT_KEEP = 8
S.hurtLog = function(w, id, n, e)
    n.hpSeen = health(e)
    local scope = e:GetOrCreatePrivateScriptScope()
    scope.HLAMP_HURTLOG = function(params)
        local a = params and params.activator
        local okC, class = pcall(function() return a:GetClassname() end)
        local hp = health(e)
        local pid = valid(a) and w.idOf[a] or nil
        local p = pid ~= nil and w.prop ~= nil and w.prop[pid] or nil
        local undone = false
        if p ~= nil and p.mode == "player" and hp ~= nil and hp > 0 and n.hpSeen ~= nil and n.hpSeen > hp then
            undone = pcall(function() e:SetHealth(n.hpSeen) end)
        elseif hp ~= nil then
            n.hpSeen = hp
        end
        n.hurts = n.hurts or {}
        table.insert(n.hurts, string.format("%.2f:%s:%s%s", Time(), tostring(hp or "-"),
            (valid(a) and okC and class) or "-", undone and ":undone" or ""))
        if #n.hurts > HURT_KEEP then
            table.remove(n.hurts, 1)
        end
    end
    pcall(function() e:RedirectOutput("OnDamaged", "HLAMP_HURTLOG", e) end)
end

local function newNpc(w, id, e)
    local kind = kindOf(w.classOf[id])
    if kind == nil or (S.isSinName ~= nil and S.isSinName(e:GetName())) then
        return -- HM-319: a stand-in for another player is never shared
    end
    if kind.scene then
        -- HM-120: its idle is what its own entity plays now.
        local okS, seq = pcall(function() return e:GetSequence() end)
        kind = setmetatable({ anims = { [A_IDLE] = (okS and type(seq) == "string" and seq ~= "") and seq or nil } },
            { __index = kind })
    end
    local n = { kind = kind, copy = e, anim = nil, sent = -1, hits = 0 }
    w.npc[id] = n
    w.npcName[id] = e:GetName()
    if w.role ~= "client" then
        S.hurtLog(w, id, n, e)
        return -- its look goes out from the next npcSend (HM-52)
    end
    setCopyHealth(n, health(e))
    -- HM-49: only the host's game decides an enemy's health and death, so
    -- nothing in this game but our player hurts the copy (the world's blow
    -- killed it here: a zombie let its headcrab go), and this game's
    -- barnacles leave it alone (each game's barnacle eats what is under it,
    -- and the copy goes where the host's enemy walks).
    S.guard(e)
    S.barnaclesIgnore(w, e:GetClassname())
    -- HM-361: a graph actor (the snark) is drawn by our own copy, the
    -- puppet hidden.
    local graph = S.graphActor(e)
    n.graph = graph or nil
    if not graph then
        pcall(function() e:SetRenderAlpha(0) end)
    end
    local p = e:GetAbsOrigin()
    local a = e:GetAnglesAsVector()
    -- HM-120: a scene kind's puppet is a prop_dynamic_override: a
    -- prop_dynamic of a1_intro_world's slat blinds removed itself within
    -- 0.2 s, whatever its key values (probes s84, s85).
    local ok, pup = pcall(SpawnEntityFromTableSynchronous, kind.scene and "prop_dynamic_override" or "prop_dynamic", {
        -- HM-361: a graph actor's hidden puppet is named apart, so the
        -- chapter run's track compare sees our own drawn actor, not it.
        targetname = (graph and "hlamp_pup_hidden_" or "hlamp_pup_") .. id,
        model = e:GetModelName(),
        origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
        angles = string.format("%.3f %.3f %.3f", a.x, a.y, a.z),
        solid = graph and "0" or "2", -- HM-53: its hitboxes take this player's shots
        rendermode = graph and "10" or nil,
        health = tostring(HP_PAD),
        DefaultAnim = kind.anims[A_IDLE],
    })
    if ok and valid(pup) and graph then
        pcall(function() pup:SetRenderAlpha(0) end)
        pcall(function() pup:AddEffects(32) end) -- EF_NODRAW
    end
    if ok and valid(pup) then
        n.puppet = pup
        n.anim = A_IDLE
        -- HM-77: before the copy is bone merged onto the puppet (which
        -- turns and lifts the copy's own origin), what it holds goes to
        -- the puppet where it is now: it stayed on the copy and hung 18
        -- units off the zombie's hand, near the floor.
        if not kind.scene then
            S.carryOn(e, pup, n) -- HM-120: what rides a scene kind is HM-108's
        end
        S.shootable(w, id, n)
    end
    -- HM-52: the copy is hidden, but clothing its model attached is drawn
    -- by itself; the puppet wears the host's clothing instead.
    for _, k in ipairs(S.clothesOf(e)) do
        UTIL_Remove(k)
    end
    -- HM-65: until the host's look comes, the puppet wears this game's own
    -- copy's material group and body parts. A fresh prop_dynamic has the
    -- material group "default", where a zombie has no headcrab and its full
    -- head; the zombie's own ("classic_headcrab") also shrinks the head
    -- under the headcrab (a morph the model drives from the material group).
    if w.lookWant[id] == nil and n.puppet ~= nil then
        pcall(S.setLook, n.puppet, S.parseLook(S.lookOf(e)), false, false)
    end
    S.applyLook(w, id, n)
    local scope = e:GetOrCreatePrivateScriptScope()
    scope.HLAMP_CAUSE = function(params)
        if params and S.byPlayer(params.activator) then
            S.world.cause[id] = Time()
        end
    end
    for _, out in ipairs(DAMAGE_OUTPUTS) do
        pcall(function() e:RedirectOutput(out, "HLAMP_CAUSE", e) end)
    end
end
S.newNpc = newNpc

-- Client: the host's health for an enemy (its copy stays HP_PAD above).
S.npcHealth = function(w, id, hp)
    local n = w.npc[id]
    if n ~= nil then
        setCopyHealth(n, hp)
        if hp <= 0 then
            -- HM-53: the host's enemy is dying. Its game removes it only
            -- about 0.75 s later (the death takes that long there), so the
            -- death shows now; the removal then only takes the copy.
            S.npcDie(w, id)
        end
    end
end

-- Client: the host's enemy died. The copy and the puppet go; a ragdoll
-- falls where the puppet stood (this game's own: ragdolls aren't shared).
S.npcDie = function(w, id, removed)
    local n = w.npc[id]
    if n == nil then
        return
    end
    -- HM-97: a passive kind (a citizen) the host's map removed while alive
    -- (a Kill at the end of its walk) goes without a ragdoll.
    local quiet = removed and n.kind.passive
    w.npc[id] = nil
    w.npcDead = w.npcDead or {}
    w.npcDead[id] = true
    -- HM-53: how long after this game's last shot at it the death came
    -- (hlamp_wnpcinfo's deathms), timed by the game itself.
    if n.shotAt ~= nil then
        w.deathMs = w.deathMs or {}
        w.deathMs[id] = math.floor((Time() - n.shotAt) * 1000 + 0.5)
    end
    local from = valid(n.puppet) and n.puppet or n.copy
    if quiet then
        from = nil
    end
    if valid(from) and n.kind.pieces ~= nil then
        S.npcPieces(id, n, from) -- HM-95
    elseif valid(from) then
        local p = from:GetAbsOrigin()
        local a = from:GetAnglesAsVector()
        local ok, rag = pcall(SpawnEntityFromTableSynchronous, "prop_ragdoll", {
            targetname = "hlamp_rag_" .. id,
            model = from:GetModelName(),
            origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z + 2),
            angles = string.format("%.3f %.3f %.3f", a.x, a.y, a.z),
        })
        w.npcRagdolls = w.npcRagdolls + ((ok and valid(rag)) and 1 or 0)
        if ok and valid(rag) then
            -- HM-52: it falls looking like the host's enemy.
            S.setLook(rag, S.parseLook(w.lookWant[id]), true, true)
        end
    end
    if valid(n.puppet) then
        -- HM-53: the copy is bone merged onto the puppet; removing the
        -- puppet would take it (and what it carries) along.
        if n.merged and valid(n.copy) then
            pcall(function() n.copy:SetParent(nil, "") end)
        end
        S.dropCarried(n) -- HM-77: what it held falls
        UTIL_Remove(n.puppet)
    end
end

-- HM-95 (client): enemy n broke where `from` is, into its kind's pieces
-- (props named hlamp_gib_<id>, each pushed outwards) and its ragdoll
-- (hlamp_rag_<id>), as the host's game breaks its own.
S.npcPieces = function(id, n, from)
    local w = S.world
    local c = from:GetCenter()
    local a = from:GetAnglesAsVector()
    local ok, rag = pcall(SpawnEntityFromTableSynchronous, "prop_ragdoll", {
        targetname = "hlamp_rag_" .. id,
        model = n.kind.ragdoll,
        origin = string.format("%.3f %.3f %.3f", c.x, c.y, c.z),
        angles = string.format("%.3f %.3f %.3f", a.x, a.y, a.z),
    })
    w.npcRagdolls = w.npcRagdolls + ((ok and valid(rag)) and 1 or 0)
    for k, m in ipairs(n.kind.pieces) do
        local turn = k * 2 * math.pi / #n.kind.pieces
        local out = Vector(math.cos(turn), math.sin(turn), 0.5)
        local p = c + out * 6
        -- HM-268: a piece's model may not be loaded here (S.spawnReady).
        S.spawnReady("prop_physics", {
            targetname = "hlamp_gib_" .. id,
            model = n.kind.pieceDir .. m .. ".vmdl",
            origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
            angles = string.format("%.3f %.3f %.3f", a.x, a.y + k * 45, a.z),
        }, function(g)
            if valid(g) then
                pcall(function() g:ApplyAbsVelocityImpulse(out * 120) end)
            end
        end)
    end
end

-- HM-95 (checks): how many pieces of enemy id's kind (props and ragdolls
-- with a model in its kind's pieceDir) this game has.
S.npcPieceCount = function(w, id)
    local kind = kindOf(w.classOf[id])
    if kind == nil or kind.pieceDir == nil then
        return "-"
    end
    local count = 0
    for _, class in ipairs({ "prop_physics", "prop_ragdoll" }) do
        local okL, list = pcall(Entities.FindAllByClassname, Entities, class)
        for _, e in ipairs(okL and list or {}) do
            local m = valid(e) and e:GetModelName() or ""
            if string.sub(m, 1, #kind.pieceDir) == kind.pieceDir then
                count = count + 1
            end
        end
    end
    return count
end

-- What a host enemy is doing: its animgraph parameters first, then its
-- speed.
local function animOf(n, e, speed)
    -- HM-95: a kind with no attack parameter (the manhack) attacks while
    -- the addon has it attack an avatar.
    -- HM-96: so does a ranged kind (the grunt) the addon has shoot one.
    if (n.kind.attack == nil or n.kind.ranged) and n.chase ~= nil and n.chase.attacking then
        return A_ATTACK
    end
    -- HM-323: or (the manhack) for a second after its own hit landed on a
    -- stand-in (hlamp_standins.lua sets ownHitAt).
    if n.kind.attack == nil and n.ownHitAt ~= nil and Time() - n.ownHitAt < 1 then
        return A_ATTACK
    end
    for _, pc in ipairs(n.kind.params) do
        if (pc[3] ~= "still" or speed < NPC_WALK) and graphBool(e, pc[1]) then
            return pc[2]
        end
    end
    if speed >= NPC_RUN then
        return A_RUN
    elseif speed >= NPC_WALK then
        return A_WALK
    end
    return A_IDLE
end

-- Host: the target entity an enemy chasing slot's avatar is sent to. HM-95:
-- flying enemies have their own, at the avatar's chest (key "<slot>f").
local function chaseTarget(w, slot, fly)
    local key = fly and (slot .. "f") or slot
    local t = w.targets[key]
    if not valid(t) then
        local ok, e = pcall(SpawnEntityFromTableSynchronous, "info_target", {
            targetname = "hlamp_tgt_" .. key, origin = "16128 16128 16128",
        })
        t = (ok and valid(e)) and e or nil
        w.targets[key] = t
    end
    return t
end

-- Where a slot's avatar stands: the floor under its head.
local function avatarFeet(slot)
    local av = S.slots[slot]
    local head = av and (av.current or av.target) and (av.current or av.target).head
    if head == nil then
        return nil
    end
    local h = Vector(head[1], head[2], head[3])
    local tr = { startpos = h, endpos = h - Vector(0, 0, EYE * 3), mask = FLOOR_MASK }
    if valid(av.head) then
        tr.ignore = av.head
    end
    pcall(TraceLine, tr)
    if tr.hit and tr.pos ~= nil then
        return tr.pos
    end
    return h - Vector(0, 0, EYE)
end

local function stopChase(n)
    local c = n.chase
    if c == nil then
        return
    end
    n.chase = nil
    if valid(c.sched) then
        UTIL_Remove(c.sched)
    end
    if valid(n.copy) and c.attacking and n.kind.attack ~= nil then
        setGraph(n.copy, n.kind.attack, false)
    end
end

-- Host: sends enemy n after the target with a scripted schedule. The
-- schedule finds its NPC by name, so the enemy wears a unique one for a
-- moment and gets its own back after RENAME_BACK.
local function sendAfter(w, id, n, slot, target, now)
    local e = n.copy
    local c = n.chase
    if valid(c.sched) then
        UTIL_Remove(c.sched)
    end
    local own = e:GetName() or ""
    local unique = "hlamp_npc_" .. id
    local named = pcall(function() e:SetEntityName(unique) end)
    c.named = named and e:GetName() == unique
    local p = e:GetAbsOrigin()
    local ok, sched = pcall(SpawnEntityFromTableSynchronous, "aiscripted_schedule", {
        targetname = "hlamp_sch_" .. id,
        origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
        m_iszEntity = unique,
        goalent = target:GetName(),
        schedule = "2",       -- run to the goal entity
        forcestate = "3",     -- combat
        interruptability = "2", -- only death ends it (0 lets anything interrupt it)
    })
    if ok and valid(sched) then
        c.sched = sched
        fire(sched, "StartSchedule")
        c.sends = (c.sends or 0) + 1
        n.flights = (n.flights or 0) + 1 -- HM-323: in all, kept after the chase (WNPCINFO own=)
    end
    w.renames[id] = { due = now + RENAME_BACK, name = own }
    c.sentAt = target:GetAbsOrigin()
    c.next = now + CHASE_EVERY
end

-- HM-329 (host): wakes enemy n for the stand-in of player `slot` (S.OWN_AI
-- "wake"): an enemy out of the host's player's view runs no thinking until
-- something wakes it, and an idle one there sleeps again (docs/research/
-- enemies.md, "Keeping the host's enemies near a client awake"). One
-- aiscripted_schedule "set the goal entity as enemy" (3) on it, the stand-in
-- the goal, removed after WAKE_FOR: from then on its own AI chooses what to
-- do. Only with a clear line from its eyes to the avatar (what it would
-- see awake), while it stands still with no hit of its own for WAKE_EVERY.
S.wakeAt = function(w, id, n, slot, feet, now)
    local e = n.copy
    if now < (n.wakeNext or 0) or (n.speed or 0) >= NPC_WALK
        or now - (n.ownHitAt or -1000) < WAKE_EVERY or not S.clearShot(e, feet) then
        return
    end
    local sin = Entities:FindByName(nil, (S.SIN_PREFIX or "hlamp_sin_") .. tostring(slot))
    if not valid(sin) then
        return
    end
    n.wakeNext = now + WAKE_EVERY
    local own = e:GetName() or ""
    local unique = "hlamp_npc_" .. id
    pcall(function() e:SetEntityName(unique) end)
    local p = e:GetAbsOrigin()
    local ok, sched = pcall(SpawnEntityFromTableSynchronous, "aiscripted_schedule", {
        targetname = "hlamp_wake_" .. id,
        origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
        m_iszEntity = unique,
        goalent = sin:GetName(),
        schedule = "3",         -- set the goal entity as its enemy
        forcestate = "3",       -- combat
        interruptability = "0", -- anything ends it: its own AI goes on
    })
    if ok and valid(sched) then
        fire(sched, "StartSchedule")
        sched:SetContextThink("hlamp_wake_end", function()
            UTIL_Remove(sched)
            return nil
        end, WAKE_FOR)
        n.wakes = (n.wakes or 0) + 1
    end
    w.renames[id] = { due = now + RENAME_BACK, name = own }
end

-- HM-96 (host): whether enemy e (a ranged kind) can shoot an avatar
-- standing at `feet`: nothing in the world between its eyes and the
-- avatar's chest (what the trace meets within 32 units of the chest is the
-- avatar's own).
S.clearShot = function(e, feet)
    local from = e:GetAbsOrigin() + Vector(0, 0, EYE)
    local to = feet + Vector(0, 0, EYE * 0.75)
    local tr = { startpos = from, endpos = to, mask = FLOOR_MASK, ignore = e }
    local ok = pcall(TraceLine, tr)
    if not ok then
        return true
    end
    return not tr.hit or tr.pos == nil or (tr.pos - to):Length() < 32
end

-- ---- HM-113: what enemies carry, and grenades ----
-- Probes s77 to s80 (docs/research/enemies.md, "Grenades (HM-113)"): a
-- grunt carries a frag grenade (item_hlvr_grenade_frag, with its handle,
-- a prop_physics, as the grenade's child) and a clip, all its children. A
-- throw makes a new grenade in its hand (its handle falls free at once),
-- let go about a second later; armed (sequence vr_grenade_arm_idle), it
-- explodes 5 to 8 s after it was made and is gone. A dead grunt drops what
-- it carries (and a throw it hadn't finished, armed).
--
-- An item an enemy carries, and anything an item carries (a grenade's
-- handle), is part of its carrier while it is carried: no shared spawn
-- (each game's enemy, or copy, carries its own). The host's addon watches
-- it, and the moment it is let go (thrown, or dropped at a death) it is a
-- shared spawn and then a shared prop (host id, motion, rests).
S.enemyItem = function(e)
    local okC, class = pcall(function() return e:GetClassname() end)
    if not okC or type(class) ~= "string" then
        return false
    end
    local item = string.sub(class, 1, 5) == "item_"
    local cur = e
    for depth = 1, 4 do
        local ok, par = pcall(function() return cur:GetMoveParent() end)
        if not ok or not valid(par) then
            return false
        end
        local okP, pc = pcall(function() return par:GetClassname() end)
        pc = okP and pc or ""
        if depth == 1 and string.sub(pc, 1, 5) == "item_" then
            return true -- part of an item
        end
        if not item then
            return false
        end
        if S.kindOf(pc) ~= nil and not S.kindOf(pc).scene then
            return true -- HM-120: what rides a scene kind is HM-108's
        end
        local okN, name = pcall(function() return par:GetName() end)
        if okN and type(name) == "string" and string.sub(name, 1, 10) == "hlamp_pup_" then
            return true
        end
        cur = par
    end
    return false
end

-- The enemy (host) whose chain of move parents holds e, or nil.
S.holderOf = function(e)
    local cur = e
    for _ = 1, 4 do
        local ok, par = pcall(function() return cur:GetMoveParent() end)
        if not ok or not valid(par) then
            return nil
        end
        local okP, pc = pcall(function() return par:GetClassname() end)
        if S.isSinName ~= nil and S.isSinName(par:GetName()) then
            return nil -- HM-319: a stand-in holds nothing of the world's
        end
        if okP and S.kindOf(pc) ~= nil and not S.kindOf(pc).scene then
            return par
        end
        cur = par
    end
    return nil
end

S.isNade = function(class)
    return type(class) == "string" and string.sub(class, 1, 17) == "item_hlvr_grenade"
end

-- HM-326: enemies whose hit on a player is poison (DMG_POISON), which the
-- game brings back by itself (docs/research/enemies.md, "Poison on a
-- client"). Told by our copy's class, or the world's class for the id.
S.DMG_POISON = 131072
S.POISONERS = { npc_headcrab_black = true }
S.isPoisoner = function(copy, class)
    if copy ~= nil then
        local ok, c = pcall(function() return copy:GetClassname() end)
        if ok and S.POISONERS[c] then
            return true
        end
    end
    return type(class) == "string" and S.POISONERS[class] == true
end

-- Whether grenade e shows armed (vr_grenade_arm_idle; a carried one plays
-- vr_grenade_unarmed_idle).
S.nadeArmed = function(e)
    local ok, seq = pcall(function() return e:GetSequence() end)
    seq = ok and tostring(seq) or ""
    return string.find(seq, "arm", 1, true) ~= nil and string.find(seq, "unarm", 1, true) == nil
end

-- Host: enemy n throws a grenade (its graph's b_throw_grenade, held for
-- the kind's `hold` seconds): at the avatar of `slot` when given (aimed
-- once it is let go), else wherever its own AI throws it.
S.throwAt = function(n, slot, now)
    local g = n.kind.grenade or { hold = 1.5, every = 12 }
    setGraph(n.copy, "b_throw_grenade", true)
    n.throwing = { slot = slot, offAt = now + g.hold, keepUntil = now + g.hold + 1.5 }
    n.nextThrow = now + (g.every or 12)
end

-- Host: the enemy entry whose entity is e, and its id.
S.npcByEntity = function(w, e)
    for id, n in pairs(w.npc) do
        if n.copy == e then
            return n, id
        end
    end
    return nil, nil
end

S.NADE_SHORT = 0.1

-- Client: holds a grenade's copy on our still anchor (made at the world's
-- origin, unturned, so the copy's place on it is its place in the world).
S.nadeHold = function(e)
    if not valid(S.nadeAnchor) then
        S.nadeAnchor = SpawnEntityFromTableSynchronous("info_target", {
            targetname = "hlamp_nadeanchor",
            origin = "0 0 0",
        })
    end
    local t = transformOf(e)
    e:SetParent(S.nadeAnchor, "")
    setAt(e, t)
end
-- Host: a grenade let go at an avatar flies to its feet. Its speed when
-- let go is read from its first two places (a physics item's GetVelocity
-- reads 0), and an impulse makes up the difference to a lob that lands
-- there in `t` seconds.
S.nadeAim = function(w, e, a, now)
    local p = e:GetAbsOrigin()
    if a.p0 == nil then
        a.p0, a.t0 = p, now
        return false
    end
    local dt = now - a.t0
    if dt < 0.03 then
        return false
    end
    local f = avatarFeet(a.slot)
    if f == nil then
        return true
    end
    local g = Convars:GetFloat("sv_gravity") or 800
    if g <= 0 then
        g = 800
    end
    local v = (p - a.p0) / dt
    v = Vector(v.x, v.y, v.z - g * dt / 2) -- its speed now, not in the middle
    -- A lob (up, then down onto the avatar) that lands short of its feet by
    -- S.NADE_SHORT of the way: a grenade rolls on after it lands.
    local d = f - p
    local flat = math.sqrt(d.x * d.x + d.y * d.y)
    d = Vector(d.x * (1 - S.NADE_SHORT), d.y * (1 - S.NADE_SHORT), d.z)
    local t = math.max(0.7, math.min(1.6, 0.6 + flat / 800))
    local want = Vector(d.x / t, d.y / t, d.z / t + g * t / 2)
    pcall(function() e:ApplyAbsVelocityImpulse(want - v) end)
    a.aimed = { x = f.x, y = f.y, z = f.z }
    emit("WNADE", { { "ev", "aim" }, { "i", e:GetEntityIndex() }, { "slot", a.slot },
        { "to", string.format("%.0f,%.0f,%.0f", f.x, f.y, f.z) },
        { "v", string.format("%.0f,%.0f,%.0f", v.x, v.y, v.z) },
        { "want", string.format("%.0f,%.0f,%.0f", want.x, want.y, want.z) } })
    return true
end

-- Host: a shared spawn's WSPAWN line (scanWorld, and an enemy's item let go).
S.spawnReport = function(w, e)
    w.nextN = w.nextN + 1
    w.byN[w.nextN] = e
    local name = e:GetName()
    local model = e:GetModelName()
    emit("WSPAWN", {
        { "n", w.nextN },
        { "i", e:GetEntityIndex() },
        { "class", e:GetClassname() },
        { "name", (name ~= nil and name ~= "") and name or "-", 128 },
        { "model", (model ~= nil and model ~= "") and model or "-", 160 },
        { "at", fmt(transformOf(e)) },
    })
end

-- Host: the grenade counts of enemy `id` (kept after it dies): thrown,
-- exploded, blast hits on other players, its last grenade's id.
S.nadeStat = function(w, id)
    w.nadeStats = w.nadeStats or {}
    local st = w.nadeStats[id]
    if st == nil then
        st = { thrown = 0, blasts = 0, hits = 0 }
        w.nadeStats[id] = st
    end
    return st
end

-- Host: e, just shared, is a grenade let go by enemy entity `by` (or
-- false/nil: unknown): watched from now until it goes, and aimed when its
-- enemy threw it at an avatar.
S.nadeLetGo = function(w, e, by, now)
    if not S.isNade(e:GetClassname()) then
        return
    end
    local n, nid = nil, nil
    if by and valid(by) then
        n, nid = S.npcByEntity(w, by)
    end
    local th = n and n.throwing
    if th ~= nil and th.used then
        th = nil -- that throw's grenade went already
    end
    local nd = { by = nid, armed = S.nadeArmed(e) or th ~= nil, pos = e:GetAbsOrigin(), madeAt = now }
    w.nades = w.nades or {}
    w.nades[e] = nd
    if n ~= nil and (th ~= nil or nd.armed) then
        nd.thrower = S.nadeStat(w, nid)
        nd.thrower.thrown = nd.thrower.thrown + 1
    end
    if th ~= nil then
        if th.slot ~= nil then
            nd.aim = { slot = th.slot }
        end
        th.used = true -- (its graph's b_throw_grenade is cleared at offAt)
    end
    local okS, seq = pcall(function() return e:GetSequence() end)
    emit("WNADE", { { "ev", "letgo" }, { "i", e:GetEntityIndex() }, { "by", nid or "-" },
        { "armed", nd.armed and 1 or 0 }, { "seq", okS and tostring(seq) or "-", 64 },
        { "aim", nd.aim and nd.aim.slot or "-" }, { "at", fmt(transformOf(e)) } })
end

-- Host, every NPC_POLL: throws ending, carried items let go, thrown
-- grenades aimed and watched until they explode.
S.nadeTick = function(w, now)
    w.held = w.held or {}
    for _, n in pairs(w.npc) do
        if n.kind.grenade ~= nil and valid(n.copy) then
            -- A grenade just made in its hand is watched from its first
            -- look (scanWorld, once a second, could first see it thrown).
            local okK, kids = pcall(function() return n.copy:GetChildren() end)
            for _, k in pairs(okK and type(kids) == "table" and kids or {}) do
                if valid(k) and not w.seen[k] and listable(k) and S.enemyItem(k) then
                    w.seen[k] = true
                    w.held[k] = n.copy
                end
            end
        end
        local th = n.throwing
        if th ~= nil then
            if th.offAt ~= nil and now >= th.offAt then
                th.offAt = nil
                if valid(n.copy) then
                    setGraph(n.copy, "b_throw_grenade", false)
                end
            end
            if now >= th.keepUntil then
                n.throwing = nil
            end
        end
    end
    w.held = w.held or {}
    for e, by in pairs(w.held) do
        if not valid(e) then
            w.held[e] = nil
        elseif S.enemyItem(e) then
            w.held[e] = S.holderOf(e) or by -- still carried: who holds it
        else
            -- Let go: shared from now on.
            w.held[e] = nil
            S.spawnReport(w, e)
            S.nadeLetGo(w, e, by, now)
        end
    end
    for e, nd in pairs(w.nades or {}) do
        if not valid(e) then
            w.nades[e] = nil -- gone before its id came (pollWorld has those)
        else
            nd.pos = e:GetAbsOrigin()
            nd.t = transformOf(e)
            if not nd.armed and S.nadeArmed(e) then
                nd.armed = true
            end
            if nd.aim ~= nil and not nd.aim.done then
                nd.aim.done = S.nadeAim(w, e, nd.aim, now)
            end
        end
    end
end

-- Host: grenade `id` went (pollWorld). Armed and not taken by a player, it
-- exploded: every game shows the explosion (the OnBreak event: BROKEN, then
-- REMOVED), and its blast hurts each other player's avatar within the
-- radius with nothing in the world between, as the game's frag grenade
-- would (sk_npc_dmg_fraggrenade 75 at its centre, falling off to none at
-- sk_fraggrenade_radius 175), once (WNPCHIT with the grenade's id).
S.NADE_DMG = 75
S.NADE_RADIUS = 175
S.nadeGone = function(w, id, e)
    local nd = w.nadeId and w.nadeId[id]
    if nd == nil then
        return
    end
    w.nadeId[id] = nil
    emit("WNADE", { { "ev", "gone" }, { "id", id }, { "armed", nd.armed and 1 or 0 },
        { "pos", string.format("%.1f,%.1f,%.1f", nd.pos.x, nd.pos.y, nd.pos.z) },
        { "by", S.causedBy(id) and "player" or "world" } })
    if not nd.armed or S.causedBy(id) then
        return
    end
    -- Where it exploded goes out first as its rest, so a client whose copy
    -- is still on its way (late samples) explodes it there too.
    local pr = w.prop and w.prop[id]
    if nd.t ~= nil and (pr == nil or pr.rest == nil or fmt(nd.t) ~= fmt(pr.rest)) then
        if pr ~= nil then
            pr.rest = nd.t
        end
        emit("WREST", { { "id", id }, { "at", fmt(nd.t) } })
    end
    emit("WEVENT", { { "id", id }, { "out", "OnBreak" }, { "by", "world" } })
    local st = nd.thrower -- its enemy's counts (kept after its death)
    if st ~= nil then
        st.blasts = st.blasts + 1
        st.at = nd.pos
    end
    local dmg = tonumber(Convars:GetFloat("sk_npc_dmg_fraggrenade")) or S.NADE_DMG
    local radius = tonumber(Convars:GetFloat("sk_fraggrenade_radius")) or S.NADE_RADIUS
    if dmg <= 0 then
        dmg = S.NADE_DMG
    end
    if radius <= 0 then
        radius = S.NADE_RADIUS
    end
    -- From a little above where it lay (a grenade in a rail's gutter still
    -- reaches someone on the platform above), to the avatar's knees, chest
    -- or eyes: blocked only when the world is in the way of all three.
    local at = nd.pos + Vector(0, 0, 16)
    for slot, _ in pairs(S.slots) do
        -- HM-322: a player with a stand-in takes the blast through it (the
        -- game's own damage on the stand-in, hlamp_standins.lua), not here.
        local sin = S.sin and S.sin[slot]
        local f = not (sin ~= nil and valid(sin.e)) and avatarFeet(slot) or nil
        if f ~= nil then
            local chest = f + Vector(0, 0, EYE * 0.75)
            local d = (chest - at):Length()
            if d < radius then
                local clear = false
                for _, h in ipairs({ 12, EYE * 0.75, EYE }) do
                    local to = f + Vector(0, 0, h)
                    local tr = { startpos = at, endpos = to, mask = FLOOR_MASK }
                    local okT = pcall(TraceLine, tr)
                    if not okT or not tr.hit or tr.pos == nil or (tr.pos - to):Length() < 16 then
                        clear = true
                        break
                    end
                end
                local hurt = math.floor(dmg * (1 - d / radius) + 0.5)
                if clear and hurt > 0 then
                    emit("WNPCHIT", { { "slot", slot }, { "id", id }, { "dmg", hurt } })
                    if st ~= nil then
                        st.hits = st.hits + 1
                    end
                end
            end
        end
    end
end

-- Client: the host's grenade `id` exploded (BROKEN): the explosion here at
-- our copy (or the host's place, when the state carries it), with no
-- damage of its own (env_explosion, spawnflags 1: s80);
-- the blast's damage on our player is the host's (hlamp_whurt).
S.nadeBoom = function(w, id, e, rest)
    if not valid(e) then
        return
    end
    local p = e:GetAbsOrigin()
    if rest ~= nil and rest[3] ~= nil then
        p = Vector(rest[1], rest[2], rest[3]) -- where the host's exploded
    end
    local ok, x = pcall(SpawnEntityFromTableSynchronous, "env_explosion", {
        origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
        spawnflags = "1", iMagnitude = tostring(S.NADE_DMG), iRadiusOverride = tostring(S.NADE_RADIUS),
        targetname = "hlamp_boom",
    })
    if ok and valid(x) then
        w.seen[x] = true -- ours alone
        fire(x, "Explode")
        w.booms = (w.booms or 0) + 1
        w.lastBoom = id
        w.boomAt = p
    end
end

-- HM-339 (P-8 m3): a client's own frag grenade. The host decides (P-1), so
-- the blast that counts against enemies is the host's: the grenade goes off
-- in its thrower's game as the game makes it, and that game asks the host
-- for its blast where it went (WBLAST, then Action::Blast); the host's game
-- makes it there at once (hlamp_wblast). A grenade taken from the backpack
-- is made by that player's game alone and has no id, so the request carries
-- the place, and the id only when the grenade is shared (a map's grenade
-- the player picked up). In a function of its own: the main chunk may hold
-- at most 200 locals at once.
;(function()
    local FRAG = "item_hlvr_grenade_frag"

    -- Client: a grenade of ours went while armed: ask for its blast, once.
    -- Returns whether it was one.
    local function blastOf(w, r)
        if r.sent or not r.ours or not r.armed or r.at == nil then
            return false
        end
        r.sent = true
        w.ownBlasts = (w.ownBlasts or 0) + 1
        w.ownBlastAt = r.at
        emit("WBLAST", { { "id", r.id or "-" },
            { "at", string.format("%.2f,%.2f,%.2f", r.at.x, r.at.y, r.at.z) } })
        return true
    end

    -- Client, every look: the frag grenades in our game. One is our
    -- player's once our player held it (its parents or owner lead to our
    -- player, or a shared one is ours to simulate); it counts as armed once
    -- it shows armed while ours (S.nadeArmed). Where it is is kept each look,
    -- since a grenade that went has no place to read. One of ours that went
    -- armed exploded.
    S.ownNadeTick = function(w, now)
        w.ownNades = w.ownNades or {}
        w.ownNadeId = w.ownNadeId or {}
        local e = Entities:FindByClassname(nil, FRAG)
        while e ~= nil do
            if valid(e) then
                local r = w.ownNades[e]
                if r == nil then
                    r = {}
                    w.ownNades[e] = r
                end
                r.id = w.idOf[e]
                if not r.ours then
                    local p = r.id ~= nil and w.prop ~= nil and w.prop[r.id] or nil
                    if (p ~= nil and p.mode == "mine") or (S.byPlayer ~= nil and S.byPlayer(e)) then
                        r.ours = true
                    end
                end
                if r.ours and not r.armed and S.nadeArmed(e) then
                    r.armed = true
                end
                r.at = e:GetAbsOrigin()
                if r.id ~= nil then
                    w.ownNadeId[r.id] = r
                end
            end
            e = Entities:FindByClassname(e, FRAG)
        end
        for g, r in pairs(w.ownNades) do
            if not valid(g) then
                w.ownNades[g] = nil
                if r.id ~= nil then
                    w.ownNadeId[r.id] = nil
                end
                blastOf(w, r)
            end
        end
    end

    -- Client (pollWorld): shared grenade `id` is gone from our game. When it
    -- was our player's and armed, it exploded: its blast is asked for, and
    -- pollWorld asks for no removal (the host's game removes its own as an
    -- exploded grenade, which every game then shows).
    S.ownNadeWent = function(w, id)
        local r = w.ownNadeId and w.ownNadeId[id]
        if r == nil then
            return false
        end
        w.ownNadeId[id] = nil
        return blastOf(w, r)
    end

    -- Client (checks): grenade e, just made and armed by our game, is our
    -- player's own.
    S.ownNadeMark = function(w, e)
        if valid(e) then
            w.ownNades = w.ownNades or {}
            w.ownNades[e] = { ours = true, armed = true, at = e:GetAbsOrigin(), id = w.idOf[e] }
        end
    end

    -- Host: the blast of a client's grenade, at `at`: the host's game's own
    -- frag grenade, made there and armed with a fuse of CNADE_FUSE seconds
    -- (its ArmGrenade input takes the fuse, s207; 0 is the game's 6.9 s), so
    -- its blast is exactly the host's own grenade's (sk_npc_dmg_fraggrenade
    -- 75 at its centre to none at sk_fraggrenade_radius 175, the world in
    -- the way stopping it). An env_explosion with the same damage was tried
    -- first and missed held headcrabs a grenade reached (s204 to s206). It
    -- is named hlamp_cnade_<n>, so it and its handle are never shared, and
    -- armed by the thrower's stand-in, its owner, so an enemy it hurts turns
    -- on that player. What a grenade does to the other players is design
    -- question 42 (m4); a client's grenade hurt nobody but its thrower
    -- before, so it still doesn't: the stand-ins drop its hits (its name,
    -- S.sinHitValue's caller), and the host's player, when within its
    -- reach, is put back to the health it had (CNADE_GUARD s; S.cnadeGuard).
    -- A shared grenade's copy here goes as an exploded one (its place as its
    -- rest, then OnBreak), so every other game shows the explosion
    -- (S.nadeBoom).
    local CNADE_FUSE = 0.1
    local CNADE_GUARD = 1.5
    S.clientBlast = function(w, slot, at, id)
        local radius = tonumber(Convars:GetFloat("sk_fraggrenade_radius")) or S.NADE_RADIUS
        if radius <= 0 then
            radius = S.NADE_RADIUS
        end
        local e = id ~= nil and w.byId[id] or nil
        if valid(e) then
            local t = transformOf(e)
            t[1], t[2], t[3] = at.x, at.y, at.z
            local pr = w.prop and w.prop[id]
            if pr ~= nil then
                pr.rest = t
            end
            emit("WREST", { { "id", id }, { "at", fmt(t) } })
            emit("WEVENT", { { "id", id }, { "out", "OnBreak" }, { "by", "world" } })
            UTIL_Remove(e)
        end
        local sin = slot ~= nil and S.sin ~= nil and S.sin[slot] or nil
        local by = (sin ~= nil and valid(sin.e)) and sin.e or nil
        w.cnadeN = (w.cnadeN or 0) + 1
        local name = "hlamp_cnade_" .. w.cnadeN
        local pl = localPlayer()
        if valid(pl) and (pl:GetAbsOrigin() - at):Length() < radius + 72 then
            w.cnadeGuard = { hp = health(pl), till = Time() + CNADE_FUSE + CNADE_GUARD }
        end
        S.spawnReady(FRAG, { origin = string.format("%.3f %.3f %.3f", at.x, at.y, at.z), targetname = name },
            function(g)
                local ok = valid(g)
                if ok then
                    w.seen[g] = true -- ours alone, never shared
                    local okK, kids = pcall(function() return g:GetChildren() end)
                    for _, k in ipairs(okK and kids or {}) do
                        if valid(k) then
                            w.seen[k] = true -- its handle, which flies off
                            pcall(DoEntFireByInstanceHandle, k, "Kill", "", CNADE_FUSE + 1, nil, nil)
                        end
                    end
                    if by ~= nil then
                        pcall(function() g:SetOwner(by) end)
                    end
                    ok = pcall(DoEntFireByInstanceHandle, g, "ArmGrenade", tostring(CNADE_FUSE), 0, by, by)
                end
                w.cblasts = (w.cblasts or 0) + 1
                w.cblastAt = at
                w.cblastNade = ok and g or nil -- HM-343: checks tell its hits from other blasts
                emit("WCBLAST", { { "slot", slot or "-" }, { "id", id or "-" }, { "ok", ok and 1 or 0 },
                    { "at", string.format("%.1f,%.1f,%.1f", at.x, at.y, at.z) }, { "name", name },
                    { "by", by ~= nil and "standin" or "-" }, { "guard", w.cnadeGuard ~= nil and 1 or 0 },
                    { "n", w.cblasts } })
            end)
    end

    -- Host, every look: while a client grenade's blast may reach the host's
    -- player, health it lost is put back (a blow that killed it can't be).
    S.cnadeGuardTick = function(w, now)
        local gd = w.cnadeGuard
        if gd == nil then
            return
        end
        local pl = localPlayer()
        local hp = valid(pl) and health(pl) or nil
        if gd.hp ~= nil and hp ~= nil and hp > 0 and hp < gd.hp then
            pcall(function() pl:SetHealth(gd.hp) end)
            gd.put = (gd.put or 0) + 1
            emit("WCBLASTGUARD", { { "from", hp }, { "to", gd.hp } })
        end
        if Time() > gd.till then
            w.cnadeGuard = nil
        end
    end
end)()

-- hlamp_wblast <slot|-> <x> <y> <z> <id|-> (host, HM-339): a client's own
-- grenade exploded there; the host's app checked the request
-- (check_blast). Answers WCBLAST.
Convars:RegisterCommand("hlamp_wblast", function(_, slotText, x, y, z, idText)
    local w = W()
    local at = Vector(tonumber(x) or 0, tonumber(y) or 0, tonumber(z) or 0)
    if w.role ~= "host" or tonumber(x) == nil or tonumber(y) == nil or tonumber(z) == nil then
        emit("WCBLAST", { { "ok", 0 }, { "why", w.role ~= "host" and "not_host" or "no_place" } })
        return
    end
    local okB, err = pcall(S.clientBlast, w, tonumber(slotText), at, tonumber(idText))
    if not okB then
        emit("ERROR", { { "where", "wblast" }, { "what", err } })
    end
end, "HLA-MP: the blast of a client's grenade", 0)

-- hlamp_wnpcthrow <id> [slot] (checks, host): the host's enemy throws a
-- grenade now: at that slot's avatar, or wherever its own AI throws it.
Convars:RegisterCommand("hlamp_wnpcthrow", function(_, idText, slotText)
    local w = W()
    local n = w.npc[tonumber(idText) or -1]
    if w.role ~= "host" or n == nil or not valid(n.copy) then
        emit("WNPCTHROW", { { "id", idText or "-" }, { "ok", 0 } })
        return
    end
    S.throwAt(n, tonumber(slotText), Time())
    emit("WNPCTHROW", { { "id", idText }, { "ok", 1 } })
end, "HLA-MP: the host's enemy throws a grenade (checks)", 0)

-- HM-322 (P-8 m2): the classes that fight another player through its
-- stand-in (hlamp_standins.lua), never with a scripted attack, hit or
-- grenade: every hit is their own AI's, sent by the stand-in.
-- "all": no scripted chase at all (a soldier notices, chases, shoots and
-- throws by itself). "near": the scripted walk only, stopped `near` units
-- from the avatar (the kind's own), where its AI takes the stand-in: a
-- zombie in a2_pistol never noticed a stand-in 90 units off or more, but
-- swiped it at 48 (probes s162 to s167). HM-327 (s171 to s180): it was
-- asleep, not deaf: the game runs no thinking for an enemy out of the
-- host's player's view, and the scripted walk is what wakes it
-- (docs/research/enemies.md). Exact classes, not prefixes: Jeff
-- (npc_zombie_blind) takes no stand-in, and (HM-369) is a passive kind of
-- his own, never chased.
-- It stays in reach until beyond `far` (else `reach`), then is walked again.
-- HM-323: headcrabs are "near" too (walked to 80 units, left to leap until
-- 160; HM-332: to 120 short of it, left until 320, but the fast one):
-- none follows a moving stand-in on foot (s111 to s119). "once": one
-- scripted flight, then its own AI for good (it is handed over once in
-- reach, or once its own cut landed on the stand-in): a manhack never
-- notices a stand-in by itself, but one flight to it hands it over (s129,
-- s132). docs/projects/P-8.md, "Which kinds keep the scripted chase".
-- HM-329: "wake": no scripted chase either, but an enemy that has never
-- been in the host's player's view sleeps (HM-327), and one awake goes
-- back to sleep once idle out of it (s185). So while another player's
-- avatar is its nearest player, in a clear line from its eyes, and it is
-- standing still with no hit of its own for WAKE_EVERY, it is woken with
-- one short scripted schedule that gives it that player's stand-in as its
-- enemy (S.wakeAt); everything after is its own AI (s184).
S.OWN_AI = {
    npc_zombie = "wake", npc_combine_s = "wake", npc_manhack = "once",
    npc_headcrab = "near", npc_headcrab_fast = "near", npc_headcrab_armored = "near",
    npc_headcrab_black = "near",
}

-- Host, every CHASE_LOOK: which enemies go after another player.
local function chaseLook(w, now)
    local me = localPlayer()
    local mine = me and me:GetAbsOrigin()
    local feet = {}
    for slot, _ in pairs(S.slots) do
        feet[slot] = avatarFeet(slot)
    end
    for id, n in pairs(w.npc) do
        local e = n.copy
        if S.hitsHeld ~= nil and S.hitsHeld(id) then
            -- HM-341: held by pair --hits (hlamp_whold): never sent or woken
            -- (one flight to a stand-in gives a manhack's AI an enemy).
            stopChase(n)
        elseif n.kind.passive or (valid(e) and S.scripted ~= nil and S.scripted(e)) then
            -- HM-55: in a scripted sequence (a pose the map holds it in):
            -- it waits for the map's own trigger, as in single player.
            -- HM-97: a passive kind (a citizen) never goes after anyone.
            stopChase(n)
        elseif valid(e) and (health(e) or 0) > 0 then
            local at = e:GetAbsOrigin()
            local best, bestD = nil, CHASE_RANGE
            for slot, f in pairs(feet) do
                local d = (f - at):Length()
                if d < bestD then
                    best, bestD = slot, d
                end
            end
            if best ~= nil and mine ~= nil and (mine - at):Length() <= bestD then
                best = nil -- our own player is nearer: the game's own AI decides
            end
            local own = S.OWN_AI[w.classOf[id] or ""]
            if own == "once" and (n.hits or 0) > 0 then
                n.handed = true -- HM-323: its own cut landed: its AI has the stand-in
            end
            if own == "wake" and best ~= nil then
                -- HM-329: a wake isn't a chase, so hlamp_sinchase 0 keeps it.
                S.wakeAt(w, id, n, best, feet[best], now)
            end
            if S.sinNoChase or own == "all" or own == "wake" or n.handed then
                -- HM-320 checks: hlamp_sinchase 0, the AI alone. HM-322:
                -- soldiers fight another player's stand-in with their own
                -- AI, never sent after its avatar. HM-323: nor a manhack
                -- once handed over.
                best = nil
            end
            if best == nil then
                stopChase(n)
            else
                if n.chase == nil or n.chase.slot ~= best then
                    stopChase(n)
                    n.chase = { slot = best, next = 0 }
                    if n.kind.grenade ~= nil then
                        -- HM-113: its first grenade comes a while into the chase
                        n.nextThrow = math.max(n.nextThrow or 0, now + n.kind.grenade.first)
                    end
                end
                local c = n.chase
                local t = chaseTarget(w, best, n.kind.flyAt ~= nil)
                if t ~= nil then
                    local goal = feet[best] + Vector(0, 0, n.kind.flyAt or 0)
                    if own == "near" and n.kind.near ~= nil then
                        -- HM-332: the walk ends short of the avatar, where
                        -- the kind attacks from. Removing the schedule in
                        -- reach doesn't stop its walk (HM-332's pair runs):
                        -- a headcrab walked on to 25 units, too near to leap,
                        -- and backed off, or stood on the stand-in for good.
                        local away = Vector(at.x - goal.x, at.y - goal.y, 0)
                        local len = away:Length()
                        if len > 1 then
                            goal = goal + away * (math.min(len, n.kind.near * STANDOFF) / len)
                        end
                    end
                    t:SetAbsOrigin(goal)
                    c.dist = flatDist(feet[best], at)
                    -- HM-96: a ranged kind shoots only with nothing in the
                    -- world between it and the avatar; until then it goes
                    -- after it.
                    -- HM-322: a "near" kind is in reach within `near`, and
                    -- stays so until beyond `reach` (its own swipes come
                    -- from up to about that far; a new walk would cut them).
                    local inReach = c.dist <= ((own and not c.close) and (n.kind.near or n.kind.reach)
                        or (own and n.kind.far) or n.kind.reach)
                    c.close = own and inReach
                    if own == "once" and inReach then
                        n.handed = true -- HM-323: there; its own AI from now on (stopped next look)
                    end
                    if inReach and n.kind.ranged then
                        inReach = S.clearShot(e, feet[best])
                    end
                    if inReach and (n.kind.ranged or own) and valid(c.sched) then
                        -- In reach: it stops where it is to shoot. HM-322:
                        -- or, near, its own AI takes the stand-in.
                        UTIL_Remove(c.sched)
                        c.sched = nil
                        c.sentAt = nil
                    end
                    if own and inReach then
                        -- HM-322: no scripted attack; the stand-in sends its
                        -- own AI's hits (hlamp_standins.lua).
                        c.attacking = false
                    elseif not inReach then
                        local stuck = now >= c.next and (n.speed or 0) < NPC_WALK
                        if c.sentAt == nil or stuck
                            or (goal - c.sentAt):Length() > CHASE_AGAIN then
                            sendAfter(w, id, n, best, t, now)
                        end
                    elseif not c.attacking and now >= (c.rest or 0) and n.kind.grenade ~= nil
                        and now >= (n.nextThrow or 0) and n.throwing == nil
                        and c.dist >= n.kind.grenade.from then
                        -- HM-113: now and then a grenade at the avatar instead
                        -- of a burst (S.throwAt; aimed once let go, S.nadeAim).
                        local dir = feet[best] - at
                        e:SetAngles(0, math.deg(math.atan2(dir.y, dir.x)), 0)
                        S.throwAt(n, best, now)
                        c.rest = now + n.kind.grenade.hold + (n.kind.rest or ATTACK_REST)
                    elseif not c.attacking and now >= (c.rest or 0) then
                        -- Within reach: face it and attack.
                        local dir = feet[best] - at
                        e:SetAngles(0, math.deg(math.atan2(dir.y, dir.x)), 0)
                        if n.kind.attack ~= nil then
                            setGraph(e, n.kind.attack, true)
                        end
                        c.attacking = true
                        n.attacks = (n.attacks or 0) + 1
                        c.hitAt = now + ATTACK_HIT
                        c.endAt = now + (n.kind.burst or ATTACK_END)
                        c.rest = now + (n.kind.burst or 0) + (n.kind.rest or ATTACK_REST)
                        c.shotsLeft = n.kind.shots
                    end
                end
            end
        end
    end
end

-- Host: an attack's timing, every look. The hit lands when the avatar is
-- still within reach.
local function attackTick(w, id, n, now)
    local c = n.chase
    if c == nil or not c.attacking then
        return
    end
    if c.hitAt ~= nil and now >= c.hitAt then
        c.hitAt = nil
        local f = avatarFeet(c.slot)
        if f ~= nil and flatDist(f, n.copy:GetAbsOrigin()) <= n.kind.reach * 1.5
            and (not n.kind.ranged or S.clearShot(n.copy, f)) then
            n.hits = n.hits + 1
            emit("WNPCHIT", { { "slot", c.slot }, { "id", id }, { "dmg", n.kind.dmg } })
        end
        -- HM-96: a burst of shots (a ranged kind), each facing the avatar.
        if c.shotsLeft ~= nil then
            n.fired = (n.fired or 0) + 1
            c.shotsLeft = c.shotsLeft - 1
            if c.shotsLeft > 0 then
                c.hitAt = now + n.kind.shotEvery
                if f ~= nil then
                    local dir = f - n.copy:GetAbsOrigin()
                    n.copy:SetAngles(0, math.deg(math.atan2(dir.y, dir.x)), 0)
                end
            else
                c.shotsLeft = nil
            end
        end
    end
    if c.endAt ~= nil and now >= c.endAt then
        c.endAt = nil
        c.attacking = false
        if n.kind.attack ~= nil then
            setGraph(n.copy, n.kind.attack, false)
        end
    end
end

-- Host, every NPC_POLL: where each enemy is and what it is doing.
local function npcSend(w, now)
    local parts = {}
    local function flush()
        if #parts > 0 then
            emit("WNPC", { { "list", table.concat(parts, "|"), 480 } })
            parts = {}
        end
    end
    for id, n in pairs(w.npc) do
        local e = n.copy
        if not valid(e) or (health(e) or 1) <= 0 then
            stopChase(n)
            if not valid(e) then
                w.npc[id] = nil
            end
        else
            attackTick(w, id, n, now)
            S.sendLook(id, n, now)
            local t = transformOf(e)
            local speed = 0
            if n.at ~= nil and n.atT ~= nil and now > n.atT then
                local d = math.sqrt((t[1] - n.at[1]) ^ 2 + (t[2] - n.at[2]) ^ 2 + (t[3] - n.at[3]) ^ 2)
                speed = d / (now - n.atT)
            end
            n.at, n.atT = t, now
            n.speed = (n.speed or 0) * 0.5 + speed * 0.5
            local code = animOf(n, e, n.speed)
            S.sendScript(w, id, n, now) -- HM-55
            local last = n.last
            local changed = last == nil or code ~= n.sentAnim or now - n.sent >= NPC_KEEP
                or math.abs(t[1] - last[1]) > NPC_STEP or math.abs(t[2] - last[2]) > NPC_STEP
                or math.abs(t[3] - last[3]) > NPC_STEP or math.abs(wrap(t[5] - last[5])) > 2 * NPC_STEP
            if changed then
                n.last, n.sent, n.sentAnim = t, now, code
                table.insert(parts, string.format("%d:%.2f,%.2f,%.2f,%.2f,%.2f,%.2f,%d",
                    id, t[1], t[2], t[3], wrap(t[4]), wrap(t[5]), wrap(t[6]), code))
                if #parts >= NPCS_PER_LINE then
                    flush()
                end
            end
        end
    end
    flush()
end

-- HM-62 (client, every NPC_POLL): the puppets' collision, as
-- hlamp_wpupsolid set it. In "auto" a puppet is solid only while our player
-- is within PUP_NEAR of it or a hand (or, without hands, the eyes) points
-- within PUP_AIM of its middle: the only times a shot or a body can meet it.
S.pupCollideTick = function(w)
    local PUP_NEAR, PUP_AIM = 150, 48
    local mode = w.pupSolid or "1"
    local spots, rays = {}, {}
    if mode == "auto" then
        local player = localPlayer()
        if player ~= nil then
            table.insert(spots, player:GetAbsOrigin())
            table.insert(spots, player:EyePosition())
            local okA, avatar = pcall(function() return player:GetHMDAvatar() end)
            if okA and valid(avatar) then
                for i = 0, 1 do
                    local okH, hand = pcall(function() return avatar:GetVRHand(i) end)
                    if okH and valid(hand) then
                        table.insert(spots, hand:GetAbsOrigin())
                        table.insert(rays, { hand:GetAbsOrigin(), hand:GetForwardVector() })
                    end
                end
            end
            if #rays == 0 then
                local okF, fwd = pcall(function() return player:EyeAngles():Forward() end)
                table.insert(rays, { player:EyePosition(), okF and fwd or player:GetForwardVector() })
            end
        end
    end
    for _, n in pairs(w.npc) do
        local pup = n.puppet
        if valid(pup) then
            local want = mode ~= "0"
            if mode == "auto" then
                want = false
                local c = pup:GetCenter()
                for _, s in ipairs(spots) do
                    if (s - c):Length() <= PUP_NEAR then
                        want = true
                    end
                end
                for _, r in ipairs(rays) do
                    local v = c - r[1]
                    local along = v:Dot(r[2])
                    if along > 0 and (v - r[2] * along):Length() <= PUP_AIM then
                        want = true
                    end
                end
            end
            if n.collide == nil and want and mode == "1" then
                n.collide = true -- made solid (newNpc): nothing to fire
            elseif n.collide ~= want then
                n.collide = want
                fire(pup, want and "EnableCollision" or "DisableCollision")
            end
        end
    end
end

-- Client, every NPC_POLL: a hit on a copy is reported and put back.
local function npcHits(w)
    for id, n in pairs(w.npc) do
        local e = n.copy
        if valid(e) and n.base ~= nil then
            local hp = health(e)
            if hp ~= nil and hp < n.base then
                local dmg = n.base - hp
                pcall(function() e:SetHealth(n.base) end)
                emit("WHIT", { { "id", id }, { "dmg", dmg },
                    { "by", S.causedBy(id) and "player" or "world" } })
            end
        end
    end
end

-- HM-96 (client, every NPC_POLL): a kind with a gun (the grunt) is heard
-- firing while its puppet plays the host's attack code: its gun's sound
-- from the puppet, as often as the gun fires. (Its gun is the copy's, bone
-- merged onto the puppet.)
S.gunTick = function(w, now)
    for _, n in pairs(w.npc) do
        if n.kind.fire ~= nil and n.anim == A_ATTACK and valid(n.puppet)
            and now >= (n.fireAt or 0) then
            n.fireAt = now + n.kind.fireEvery
            n.fired = (n.fired or 0) + 1
            pcall(function() EmitSoundOn(n.kind.fire, n.puppet) end)
        end
    end
end

S.npcLook = function(w, now)
    S.ssTick(w, now) -- HM-55
    if w.role ~= "host" then
        S.scriptPlay(w, now)
        local okO, errO = pcall(S.ownNadeTick, w, now) -- HM-339
        if not okO then
            emit("ERROR", { { "where", "ownnades" }, { "what", errO } })
        end
    end
    if w.role == "host" then
        S.shotTick(w)
        pcall(S.cnadeGuardTick, w, now) -- HM-339
        local okN, errN = pcall(S.nadeTick, w, now) -- HM-113
        if not okN then
            emit("ERROR", { { "where", "nades" }, { "what", errN } })
        end
        npcSend(w, now)
        if now >= w.nextChase then
            w.nextChase = now + CHASE_LOOK
            chaseLook(w, now)
        end
        for id, r in pairs(w.renames) do
            if now >= r.due then
                w.renames[id] = nil
                local n = w.npc[id]
                if n ~= nil and valid(n.copy) then
                    pcall(function() n.copy:SetEntityName(r.name) end)
                end
            end
        end
    else
        npcHits(w)
        S.gunTick(w, now)
        S.pupCollideTick(w)
        S.barnacleTick(w, now)
    end
end
S.NPC_POLL = NPC_POLL

-- Scripted animations (HM-55; docs/research/enemies.md, "Scripted
-- animations (HM-55)"). A map's scripted_sequence holds an enemy in a pose
-- (its idle, from when it spawns) and, once begun, plays its action (an
-- entry, then the action once or looping, then an idle after it). The
-- game's scripts can't read what a sequence plays, so the app reads it from
-- the map's .vpk and gives it here (hlamp_wss).
--
-- Host: each such sequence's outputs are hooked. Its enemy's script (the
-- phase, the names, when it began, where it stood) goes out as WSCRIPT, and
-- as "-" when it ended; the app keeps it as the enemy's state. An enemy in
-- a script isn't sent after other players (that would break the sequence).
--
-- Client: its own copies of those sequences are removed (only the host's
-- run), and the puppet plays the host's named animations from as far in as
-- the host's enemy is (hlamp_wscript), instead of the animation codes,
-- until the host's script ends.
;(function()
    local SS_START_ON_SPAWN = 16
    local SS_SCAN = 1.0        -- seconds between looks for new scripted sequences
    local SCRIPT_AGAIN = 10.0  -- host: an unchanged script is sent again this often
    local SS_NEAR = 64         -- units: which of several same-named sequences an entry is
    local SS_OUTPUTS = { "OnBeginSequence", "OnEndSequence", "OnCancelSequence" }

    S.ssList = S.ssList or {}  -- the map's sequences that pose enemies (hlamp_wss)
    S.ssHooked = S.ssHooked or {} -- sequence entity -> its entry (host) / true (client: removed)
    S.ssOn = S.ssOn or {}      -- enemy entity -> {e = entry, act, t0, at, ended} (host)
    S.ssMarked = S.ssMarked or {} -- enemy entity -> true: its spawn idle was noted once
    S.ssNext = 0

    local function none(s)
        if s == nil or s == "" or s == "-" then
            return nil
        end
        return s
    end

    -- hlamp_wss <name> <target> <flags> <loop> <x> <y> <z> <yaw> <idle>
    -- <entry> <play> <post>: one of the map's sequences that poses an enemy.
    Convars:RegisterCommand("hlamp_wss", function(_, name, target, flags, loop, x, y, z, yaw, idle, entry, play, post)
        if name == nil or post == nil then
            return
        end
        local key = name .. "@" .. x .. "," .. y .. "," .. z
        for _, e in ipairs(S.ssList) do
            if e.key == key then
                return -- sent again (a resync): already known
            end
        end
        table.insert(S.ssList, {
            key = key, name = name, target = target, flags = tonumber(flags) or 0,
            loop = loop == "1", at = Vector(tonumber(x) or 0, tonumber(y) or 0, tonumber(z) or 0),
            yaw = tonumber(yaw) or 0,
            idle = none(idle), entry = none(entry), play = none(play), post = none(post),
        })
        S.ssNext = 0
    end, "HLA-MP: a scripted sequence of the map that poses an enemy", 0)

    -- The entry for a sequence entity: by name, the nearest when several
    -- share it (a template's are placed where it spawns: then the first).
    local function entryOf(ss)
        local name = ss:GetName()
        local best, bd = nil, math.huge
        for _, e in ipairs(S.ssList) do
            if e.name == name then
                local d = (e.at - ss:GetAbsOrigin()):Length()
                if best == nil or d < bd then
                    best, bd = e, d
                end
            end
        end
        return best
    end

    -- The enemy a sequence poses: its target by name, the nearest one.
    local function targetOf(e, near)
        local best, bd = nil, math.huge
        for _, t in ipairs(Entities:FindAllByName(e.target)) do
            if kindOf(t:GetClassname()) ~= nil and (health(t) or 0) > 0 then
                local d = (t:GetAbsOrigin() - near):Length()
                if d < bd then
                    best, bd = t, d
                end
            end
        end
        return best
    end

    local function begin(e, npc, act)
        local a = npc:GetAnglesAsVector()
        S.ssOn[npc] = { e = e, act = act, t0 = Time(), at = npc:GetAbsOrigin(), yaw = a.y }
    end

    -- Host: a sequence's outputs.
    local function hook(w, ss, e)
        S.ssHooked[ss] = e
        local scope = ss:GetOrCreatePrivateScriptScope()
        scope.HLAMP_SS_BEGIN = function()
            local npc = targetOf(e, ss:GetAbsOrigin())
            if npc ~= nil then
                S.ssMarked[npc] = true
                begin(e, npc, true)
                S.ssOn[npc].ss = ss
            end
        end
        local function ended(params)
            local act = params and params.activator
            for npc, st in pairs(S.ssOn) do
                if st.e == e and (st.ss == ss or npc == act) and not st.ended then
                    st.ended = true
                end
            end
        end
        scope.HLAMP_SS_END = ended
        scope.HLAMP_SS_CANCEL = ended
        local fn = { OnBeginSequence = "HLAMP_SS_BEGIN", OnEndSequence = "HLAMP_SS_END",
            OnCancelSequence = "HLAMP_SS_CANCEL" }
        for _, out in ipairs(SS_OUTPUTS) do
            pcall(function() ss:RedirectOutput(out, fn[out], ss) end)
        end
    end

    -- Every SS_SCAN: sequences not seen yet (templates make some later).
    -- Host: hooked, and an enemy whose sequence starts when it spawns is
    -- noted in its idle. Client: removed.
    S.ssTick = function(w, now)
        if now < S.ssNext or #S.ssList == 0 then
            return
        end
        S.ssNext = now + SS_SCAN
        for _, ss in ipairs(Entities:FindAllByClassname("scripted_sequence")) do
            if S.ssHooked[ss] == nil then
                local e = entryOf(ss)
                if e ~= nil then
                    if w.role == "client" then
                        S.ssHooked[ss] = true
                        UTIL_Remove(ss)
                    else
                        hook(w, ss, e)
                    end
                end
            end
        end
        if w.role ~= "host" then
            return
        end
        for ss, e in pairs(S.ssHooked) do
            if e ~= true and valid(ss) and e.idle ~= nil
                and math.floor(e.flags / SS_START_ON_SPAWN) % 2 == 1 then
                for _, npc in ipairs(Entities:FindAllByName(e.target)) do
                    if S.ssMarked[npc] == nil and kindOf(npc:GetClassname()) ~= nil then
                        S.ssMarked[npc] = true
                        begin(e, npc, false)
                    end
                end
            end
        end
    end

    -- Host: whether an enemy is in a script now.
    S.scripted = function(e)
        local st = S.ssOn[e]
        return st ~= nil and not st.ended
    end

    -- Host: the script text for enemy n (see hlamp_net::enemies::Script),
    -- with how many ms ago it began; nil when it plays none.
    local function scriptText(st, now)
        local e = st.e
        local a, b, c
        if st.act then
            a, b, c = e.entry, e.play, e.post
        else
            a = e.idle
        end
        local age = math.max(0, math.floor((now - st.t0) * 1000 + 0.5))
        local head = string.format("%s,%d,", st.act and "act" or "idle", (e.loop and st.act) and 1 or 0)
        local tail = string.format(",%d,%d,%d,%d,%s,%s,%s", math.floor(st.yaw + 0.5),
            math.floor(st.at.x + 0.5), math.floor(st.at.y + 0.5), math.floor(st.at.z + 0.5),
            a or "-", b or "-", c or "-")
        return head .. age .. tail, head .. tail
    end

    -- HM-60: act busy (docs/research/enemies.md, "Act-busy zombies
    -- (HM-60)"). A hint's act-busy entry (the game's scripts/actbusy.txt)
    -- sets the zombie's animgraph parameters b_act_busy and e_act_busy_type,
    -- and the graph's act_busy states play these (read from the graph,
    -- animgraphs/zombie_classic.vanmgrph_c): an entry, a loop while busy,
    -- and an exit once b_act_busy is off. The fence-pounding loop is one of
    -- two, picked at random; which one is told by where the eyes are.
    local BUSY = {
        [0] = { entry = "zombie_act_busy_ground_inspect_enter", play = { "zombie_act_busy_ground_inspect_idle" },
            exit = "zombie_act_busy_ground_inspect_exit" },
        [1] = { play = { "zombie_act_busy_player_above_idle" } },
        [2] = { play = { "zombie_act_busy_pounding_head_02", "zombie_act_busy_pounding_hitting_01" },
            exit = "zombie_act_busy_pounding_exit" },
        [3] = { play = { "zombie_act_busy_pounding_shoulderlean_01" }, exit = "zombie_act_busy_pounding_exit" },
    }
    local BUSY_BLEND = 0.6  -- seconds into the loop before the eyes tell anything (the graph blends 0.5 s)
    local BUSY_NEAR = 9     -- units: eyes this little ahead of the origin: the head-pounding loop (s56)
    local BUSY_TELL = 3.0   -- seconds: never that near by then: the hitting loop (its eyes stay 15 ahead)
    local BUSY_EXIT = 1.6   -- seconds an exit plays when the game doesn't tell its length

    -- How far ahead of its origin an enemy's eyes are (along its facing).
    local function eyesAhead(e)
        local okA, idx = pcall(function() return e:ScriptLookupAttachment("eyes") end)
        if not okA or idx == nil or idx <= 0 then
            return nil
        end
        local d = e:GetAttachmentOrigin(idx) - e:GetAbsOrigin()
        local yaw = math.rad(e:GetAnglesAsVector().y)
        return d.x * math.cos(yaw) + d.y * math.sin(yaw)
    end

    -- Host: an act-busy zombie's script (as S.ssOn's entries are), or nil.
    local function busyOf(n, e, now, attacking)
        if n.kind.prefix ~= "npc_zombie" then
            return nil
        end
        local b = n.busy
        local on = graphBool(e, "b_act_busy")
        if not on and b == nil then
            return nil -- most of the time: one read
        end
        attacking = attacking()
        local def, ty
        if on then
            local okT, v = pcall(function() return e:GetGraphParameter("e_act_busy_type") end)
            ty = okT and tonumber(v) or nil
            def = ty ~= nil and BUSY[ty] or nil
        end
        if def ~= nil and not attacking then
            if b == nil or b.ty ~= ty or b.exit then
                b = { ty = ty, def = def, t0 = now, pick = 1 }
                n.busy = b
            end
            if #def.play > 1 and not b.sure and now - b.t0 >= BUSY_BLEND then
                local ahead = eyesAhead(e)
                if ahead ~= nil and ahead < BUSY_NEAR then
                    b.pick, b.sure = 1, true
                elseif now - b.t0 >= BUSY_TELL then
                    b.pick, b.sure = 2, true
                end
            end
            b.at, b.yaw = e:GetAbsOrigin(), e:GetAnglesAsVector().y
            return { e = { entry = def.entry, play = def.play[b.pick], loop = true }, act = true,
                t0 = b.t0, at = b.at, yaw = b.yaw }
        end
        if b == nil then
            return nil
        end
        if not b.exit then
            if b.def.exit == nil or attacking or not valid(e) then
                n.busy = nil
                return nil
            end
            b.exit, b.t0 = true, now
            local okD, d = pcall(function() return e:SequenceDuration(b.def.exit) end)
            b.dur = (okD and type(d) == "number" and d > 0) and d or BUSY_EXIT
        end
        if attacking or now - b.t0 >= b.dur then
            n.busy = nil
            return nil
        end
        return { e = { entry = b.def.exit }, act = true, t0 = b.t0, at = b.at, yaw = b.yaw }
    end

    -- Host, every NPC_POLL: an enemy's script, sent when it began or ended
    -- and again now and then (the app keeps the same script as it was). A
    -- script ends with its sequence's outputs, its enemy's death, or the
    -- enemy attacking (it left the sequence) or walking off in its idle.
    -- An enemy in no scripted sequence may be act busy (HM-60).
    S.sendScript = function(w, id, n, now)
        local e = n.copy
        local st = S.ssOn[e]
        local function attacking()
            for _, pc in ipairs(n.kind.params) do
                if (pc[2] == A_ATTACK or pc[2] == A_ATTACK2) and graphBool(e, pc[1]) then
                    return true
                end
            end
            return false
        end
        if st ~= nil and not st.ended then
            if attacking() or (not st.act and (n.speed or 0) >= NPC_WALK) then
                st.ended = true
            end
        end
        if st == nil or st.ended then
            st = busyOf(n, e, now, attacking)
        end
        if st ~= nil and not st.ended and (st.act and (st.e.entry or st.e.play) or (not st.act and st.e.idle)) then
            local text, key = scriptText(st, now)
            if key ~= n.scriptKey or now >= (n.scriptAgain or 0) then
                n.scriptKey, n.scriptText = key, text
                n.scriptAgain = now + SCRIPT_AGAIN
                emit("WSCRIPT", { { "id", id }, { "s", text, 255 } })
            end
        elseif n.scriptKey ~= nil then
            n.scriptKey, n.scriptText, n.scriptAgain = nil, nil, nil
            emit("WSCRIPT", { { "id", id }, { "s", "-" } })
        end
    end

    -- Client: how long a named animation of the puppet is (seconds), once
    -- known: from the game when it tells, else read while it plays.
    local function durOf(n, name)
        n.durs = n.durs or {}
        if n.durs[name] == nil and valid(n.puppet) then
            local ok, d = pcall(function() return n.puppet:SequenceDuration(name) end)
            if ok and type(d) == "number" and d > 0 then
                n.durs[name] = d
            end
        end
        return n.durs[name]
    end

    -- Client: what the puppet plays now for the host's script: the name,
    -- whether it loops, and how far into it (seconds; nil: from where it is).
    local function wanted(n, s, now)
        local t = now - s.t0
        if not s.act then
            return s.a[1], true, nil
        end
        local entry, play, post = s.a[1], s.a[2], s.a[3]
        if entry ~= nil then
            local d = durOf(n, entry)
            if d == nil or t < d then
                return entry, false, t
            end
            t = t - d
        end
        if play ~= nil then
            local d = durOf(n, play)
            if s.loop then
                return play, true, (d ~= nil and d > 0) and (t % d) or nil
            end
            if d == nil or t < d then
                return play, false, t
            end
            t = t - d
        end
        if post ~= nil then
            return post, true, nil
        end
        return play or entry, false, nil -- hold until the host's script ends
    end

    -- Client: the host's script for enemy id, kept until it ends.
    Convars:RegisterCommand("hlamp_wscript", function(_, idText, phase, loop, ageText, yaw, a, b, c)
        local w = W()
        local id = tonumber(idText)
        if id == nil or w.role ~= "client" then
            return
        end
        w.scriptWant = w.scriptWant or {}
        w.scriptN = w.scriptN or {}
        w.scriptN[id] = (w.scriptN[id] or 0) + 1
        if phase == "-" or phase == nil then
            w.scriptWant[id] = nil
        else
            local age = (tonumber(ageText) or 0) / 1000
            w.scriptWant[id] = {
                act = phase == "act", loop = loop == "1", t0 = Time() - age, age = age,
                yaw = tonumber(yaw), a = { none(a), none(b), none(c) },
            }
        end
        local ok, err = pcall(S.scriptPlay, w, Time(), id)
        if not ok then
            emit("ERROR", { { "where", "wscript" }, { "what", err } })
        end
    end, "HLA-MP: the host's scripted animation for an enemy", 0)

    -- Client: whether the puppet of enemy id plays a script.
    S.scriptOn = function(w, id)
        return w.scriptWant ~= nil and w.scriptWant[id] ~= nil
    end

    -- Client, every NPC_POLL (and when a script arrives): each puppet plays
    -- what the host's script has it play now.
    S.scriptPlay = function(w, now, only)
        for id, n in pairs(w.npc) do
            if (only == nil or only == id) and valid(n.puppet) then
                local s = w.scriptWant and w.scriptWant[id]
                if s == nil then
                    if n.scriptAnim ~= nil then
                        -- Back to the codes: the next hlamp_wnpc plays the host's.
                        n.scriptAnim, n.anim = nil, nil
                        fire(n.puppet, "SetDefaultAnimation", n.kind.anims[A_IDLE])
                        fire(n.puppet, "SetAnimation", n.kind.anims[A_IDLE])
                    end
                else
                    -- Learn the length of what plays now (before it is known).
                    if n.scriptAnim ~= nil and n.durs ~= nil and n.durs[n.scriptAnim] == nil then
                        local okS, seq = pcall(function() return n.puppet:GetSequence() end)
                        if okS and seq == n.scriptAnim then
                            local okD, d = pcall(function() return n.puppet:ActiveSequenceDuration() end)
                            if okD and type(d) == "number" and d > 0 then
                                n.durs[n.scriptAnim] = d
                            end
                        end
                    end
                    n.durs = n.durs or {}
                    local name, loops, at = wanted(n, s, now)
                    if name ~= nil and (name ~= n.scriptAnim or s ~= n.scriptFor) then
                        if s ~= n.scriptFor and s.act then
                            -- How late our puppet began the host's action (checks).
                            n.scriptLag = math.floor(s.age * 1000 + 0.5)
                        end
                        n.scriptAnim, n.scriptFor = name, s
                        n.anim = nil
                        fire(n.puppet, "SetDefaultAnimation", loops and name or n.kind.anims[A_IDLE])
                        fire(n.puppet, "SetAnimation", name)
                        n.scriptCycle = nil
                        local d = durOf(n, name)
                        if at ~= nil and at > 0.05 and d ~= nil and d > 0 then
                            n.scriptCycle = math.min(at / d, 0.999)
                        end
                    elseif n.scriptCycle ~= nil then
                        -- Begun part way (a late join): set once it plays.
                        local cyc = n.scriptCycle
                        n.scriptCycle = nil
                        pcall(function() n.puppet:SetCycle(cyc) end)
                    end
                end
            end
        end
    end
end)()

-- Host: a client's plain hit on an enemy (a thrown object, HM-56), applied
-- as the game's damage so the enemy reacts and can die here (SetHealth
-- alone does neither). The attacker is the world: our own player didn't do
-- it, and the enemy shouldn't turn on them for it. Exactly the amount
-- asked: S.npcHurt puts the health right when the game drops a hit (HM-32's
-- runs: five requests, four applied) and deals a dropped killing blow
-- again. The new health goes out at once.
S.npcDamage = function(w, id, e, amount)
    local n = w.npc[id]
    if n == nil or amount <= 0 or S.npcHurt == nil then
        return
    end
    n.thrown = (n.thrown or 0) + 1
    n.lastThrown = tostring(amount)
    w.thrownNote = w.thrownNote or {}
    w.thrownNote[id] = string.format("%d/%s", n.thrown, n.lastThrown)
    S.npcHurt(w, n, e, amount, e:GetCenter(), Vector(0, 0, 0))
    local hp = valid(e) and health(e) or nil
    if hp ~= nil and hp ~= w.hp[id] then
        w.hp[id] = hp
        emit("WHP", { { "id", id }, { "hp", hp }, { "by", "player" } })
    end
end

-- HM-53: shots on enemies (docs/research/enemies.md, "Shots (HM-53)").
-- Client: the puppet is solid, so its player's shots hit the puppet's own
-- hitboxes, in the pose the player sees; the copy is bone merged onto the
-- puppet (FollowEntity: posed like it, and no longer hit by anything). The
-- puppet's damage output says when; the shot is traced again (from the
-- gun's muzzle in VR; from the check's ray without VR) to find where it met
-- the puppet: the head or the body, and the point relative to that part.
-- It is reported (WHIT grp= at= dir=) with the weapon's damage, and the
-- puppet flinches at once. Host: the shot is scaled for the part with the
-- game's own skill values and applied to its enemy at the same point.
-- Parts are numbered as the game numbers its hitgroups
-- (hlamp_net::enemies::group; a test keeps them equal). In a function of
-- its own: the main chunk may hold at most 200 locals at once.
;(function()
    local G_GENERIC = 0
    local G_HEAD = 1
    local G_CHEST = 2
    local GROUP_NAMES = { [G_GENERIC] = "generic", [G_HEAD] = "head", [G_CHEST] = "chest" }
    local GROUPS = { generic = G_GENERIC, head = G_HEAD, chest = G_CHEST }
    local SHOT_MASK = 1174421507 -- MASK_SHOT
    local SHOT_KEEP = 0.25       -- seconds a check's shot stays the one hits are placed by
    local SHOT_RANGE = 8192
    local HEAD_R = 12            -- units from the head attachment that still count as the head
    local FLINCH_HOLD = 0.5      -- seconds a puppet's own flinch plays before the host's animation
    local KILL_TRIES = 40        -- host: looks a dropped killing blow is dealt again on
    local GUN_NEAR = 128         -- a gun this near our player's eyes is the one in its hand
    local BODY_BELOW = 12        -- a check's body shot aims this far below the chest attachment
    -- Our player's guns, and the skill value for one bullet (or pellet).
    local GUNS = {
        hlvr_weapon_energygun = "vr_energygun_dmg",
        hlvr_weapon_rapidfire = "vr_rapidfire_dmg",
        hlvr_weapon_shotgun = "sk_plr_dmg_buckshot",
    }

    local function cvar(name, default)
        local ok, v = pcall(function() return Convars:GetFloat(name) end)
        if ok and type(v) == "number" then
            return v
        end
        return default
    end

    local function attach(e, name)
        if name == nil or not valid(e) then
            return nil
        end
        local ok, i = pcall(function() return e:ScriptLookupAttachment(name) end)
        if ok and i ~= nil and i > 0 then
            return e:GetAttachmentOrigin(i)
        end
        return nil
    end

    local function three(v)
        return string.format("%.2f,%.2f,%.2f", v.x, v.y, v.z)
    end

    local function parse3(text)
        local x, y, z = string.match(text or "", "^([^,]+),([^,]+),([^,]+)$")
        x, y, z = tonumber(x), tonumber(y), tonumber(z)
        if z == nil then
            return nil
        end
        return Vector(x, y, z)
    end

    -- The gun in our player's hand (VR): the nearest of our guns to its
    -- eyes. Its muzzle and the way it points are where the shot went.
    local function gunRay()
        local pl = localPlayer()
        if pl == nil then
            return nil
        end
        local eye = pl:EyePosition()
        local best, bestD = nil, GUN_NEAR
        for class, _ in pairs(GUNS) do
            for _, g in ipairs(Entities:FindAllByClassname(class)) do
                local d = (g:GetAbsOrigin() - eye):Length()
                if d < bestD then
                    best, bestD = g, d
                end
            end
        end
        if best == nil then
            return nil
        end
        local from, dir = nil, nil
        local ok, i = pcall(function() return best:ScriptLookupAttachment("muzzle") end)
        if ok and i ~= nil and i > 0 then
            from = best:GetAttachmentOrigin(i)
            dir = best:GetAttachmentForward(i)
        end
        from = from or best:GetAbsOrigin()
        dir = dir or best:GetForwardVector()
        return { from = from, dir = dir, ignore = best,
            dmg = cvar(GUNS[best:GetClassname()], 0) }
    end

    -- Which part of puppet n a point on it is: the head (near the head
    -- attachment, and nearer to it than to the body's), else the body; a
    -- kind without parts is hit anywhere. Returns the part and the point
    -- relative to it, in the puppet's own axes.
    local function hitPart(n, pos)
        local pup = n.puppet
        local head, body = attach(pup, n.kind.head), attach(pup, n.kind.body)
        local grp, part = G_GENERIC, pup:GetAbsOrigin()
        local dh, db = -1, -1
        if head ~= nil then
            dh = (pos - head):Length()
            db = body ~= nil and (pos - body):Length() or math.huge
            if dh <= HEAD_R and dh <= db then
                grp, part = G_HEAD, head
            else
                grp, part = G_CHEST, body or head
            end
        end
        return grp, pup:TransformPointWorldToEntity(pos) - pup:TransformPointWorldToEntity(part),
            string.format("%.0f,%.0f", dh, math.min(db, 9999))
    end

    local function pup_rel(pup, pos)
        return pup:TransformPointWorldToEntity(pos)
    end

    local function count(n, grp, text)
        n.shotN = n.shotN or {}
        n.shotN[grp] = (n.shotN[grp] or 0) + 1
        n.lastShot = text
        n.shotAt = Time()
    end

    -- Client: the puppet plays its flinch now, without waiting for the host.
    local function flinch(n)
        local name = n.kind.anims[A_FLINCH]
        if name ~= nil and valid(n.puppet) and n.scriptAnim == nil then
            n.anim = A_FLINCH
            n.flinchTo = Time() + FLINCH_HOLD
            fire(n.puppet, "SetAnimation", name)
        end
    end
    S.flinch = flinch

    -- Client: puppet n of enemy id was hurt (its damage output).
    local function puppetHit(w, id, n, params)
        if n ~= w.npc[id] or not valid(n.puppet) then
            return
        end
        local act = params and params.activator
        local mine = S.byPlayer(act)
        local now = Time()
        local ray = nil
        n.hitCalls = (n.hitCalls or 0) + 1
        if S.shot ~= nil and S.shot.hit == n.puppet and now - S.shot.t <= SHOT_KEEP then
            -- A check's shot is one bullet: it places one hit, where it met
            -- the puppet when it was fired.
            ray = S.shot
            S.shot = nil
        elseif mine then
            ray = gunRay()
        end
        if ray ~= nil and (ray.dmg or 0) > 0 then
            local tr = { hit = ray.hit ~= nil, enthit = ray.hit, pos = ray.pos }
            if ray.hit == nil then
                tr = { startpos = ray.from, endpos = ray.from + ray.dir * SHOT_RANGE, mask = SHOT_MASK }
                if valid(ray.ignore) then
                    tr.ignore = ray.ignore
                end
                pcall(TraceLine, tr)
            end
            if not (tr.hit and tr.enthit == n.puppet) then
                n.hitMissed = (n.hitMissed or 0) + 1
            end
            if tr.hit and tr.enthit == n.puppet and tr.pos ~= nil then
                local grp, at, far = hitPart(n, tr.pos)
                -- The last one also says how far it met the puppet from the
                -- head and body attachments (checks).
                count(n, grp, GROUP_NAMES[grp] .. ":" .. string.format("%.0f", ray.dmg) .. ":" .. far
                    .. ":" .. three(pup_rel(n.puppet, tr.pos)))
                flinch(n)
                emit("WHIT", { { "id", id }, { "dmg", string.format("%.0f", ray.dmg) }, { "by", "player" },
                    { "grp", GROUP_NAMES[grp] }, { "at", three(at) }, { "dir", three(ray.dir) } })
                return
            end
        end
        -- Not a shot it can place (a thrown thing): the puppet's health says
        -- how much, for a model that keeps health (a headcrab's does).
        if mine then
            w.cause[id] = now
        end
        local hp = health(n.puppet)
        if hp ~= nil and hp > 0 and hp < HP_PAD then
            pcall(function() n.puppet:SetHealth(HP_PAD) end)
            -- HM-56: a throw already reported by S.thrownTick isn't sent
            -- twice.
            if now - (n.thrownAt or -10) > S.THROWN_SAME then
                n.healthHitAt = now
                emit("WHIT", { { "id", id }, { "dmg", HP_PAD - hp }, { "by", mine and "player" or "world" } })
            end
        end
    end

    -- Client: puppet n of enemy id takes shots; its copy is bone merged
    -- onto it.
    S.shootable = function(w, id, n)
        local scope = n.puppet:GetOrCreatePrivateScriptScope()
        scope.HLAMP_SHOT = function(params)
            local ok, err = pcall(puppetHit, w, id, n, params)
            if not ok then
                emit("ERROR", { { "where", "puppethit" }, { "what", err } })
            end
        end
        pcall(function() n.puppet:RedirectOutput("OnTakeDamage", "HLAMP_SHOT", n.puppet) end)
        -- HM-120: a scene kind's copy isn't merged (it crashed one, s83);
        -- it is moved with the puppet instead (hlamp_wnpc).
        if valid(n.copy) and not n.kind.scene then
            n.merged = pcall(function() n.copy:FollowEntity(n.puppet, true) end)
        end
    end

    -- Host: a client's shot on enemy id, as its game saw it: scaled for the
    -- part with this game's skill values and applied at the same point.
    S.npcShot = function(w, id, e, dmg, grpText, atText, dirText)
        local n = w.npc[id]
        if n == nil or dmg <= 0 then
            return
        end
        local grp = GROUPS[grpText or ""] or G_GENERIC
        local scale = 1
        if grp == G_HEAD then
            scale = cvar(n.kind.headScale or "sk_npc_head", 1)
        elseif grp == G_CHEST then
            scale = cvar(n.kind.bodyScale or "sk_npc_chest", 1)
        end
        local skill = math.floor(cvar("skill", 2) + 0.5)
        scale = scale * cvar("sk_dmg_inflict_scale" .. skill, 1)
        local amount = math.max(1, math.floor(dmg * scale + 0.5))
        local part = (grp == G_HEAD and attach(e, n.kind.head)) or (grp ~= G_GENERIC and attach(e, n.kind.body))
            or e:GetAbsOrigin()
        local at = parse3(atText) or Vector(0, 0, 0)
        local pos = e:TransformPointEntityToWorld(e:TransformPointWorldToEntity(part) + at)
        local dir = parse3(dirText) or Vector(0, 0, 0)
        count(n, grp, GROUP_NAMES[grp] .. ":" .. amount)
        S.npcHurt(w, n, e, amount, pos, dir)
        -- The new health goes out now, not at the next look (a death shows
        -- in the other games as soon as they have it).
        local hp = valid(e) and health(e) or nil
        if hp ~= nil and hp ~= w.hp[id] then
            w.hp[id] = hp
            emit("WHP", { { "id", id }, { "hp", hp }, { "by", "player" } })
        end
    end

    -- Host: the game's own damage (a bullet's, at a point, pushed the way
    -- the shot went), so its reactions are the game's. The game drops a
    -- second hit on an enemy in the same moment (HM-32), so its health is
    -- then put where it should be, and a blow that should have killed it is
    -- dealt again on the next look.
    S.npcHurt = function(w, n, e, amount, pos, dir, from)
        if n.kind.unhurt then
            return -- HM-369: Jeff; the game deals nothing to him either
        end
        local hp = health(e) or 0
        local world = Entities:FindByClassname(nil, "worldent")
        local by = from or (valid(world) and world or e)
        local want = hp - amount
        -- A small push only: a big one knocks a headcrab over as a ragdoll,
        -- and it then takes no damage until it is up (run 8).
        local info = CreateDamageInfo(by, by, dir * amount, pos, want > 0 and amount or math.max(amount, hp + 1), 2)
        pcall(function() e:TakeDamage(info) end)
        DestroyDamageInfo(info)
        if not valid(e) then
            return
        end
        local now = health(e) or 0
        if want > 0 and now > 0 and now ~= want then
            pcall(function() e:SetHealth(want) end)
        elseif want <= 0 and now > 0 then
            n.killNext = (n.killNext or 0) + 1
        end
        n.hpSeen = health(e) -- HM-342: what a played-back prop's blow is undone to
    end

    -- Host, every look: a killing blow the game dropped is dealt again.
    S.shotTick = function(w)
        for _, n in pairs(w.npc) do
            -- HM-342: health given back since (a map's, a check's padding)
            -- is what a played-back prop's blow is undone to.
            local up = n.hpSeen ~= nil and valid(n.copy) and health(n.copy) or nil
            if up ~= nil and up > n.hpSeen then
                n.hpSeen = up
            end
            if n.killNext ~= nil and valid(n.copy) then
                local tries = n.killNext
                n.killNext = nil
                local hp = health(n.copy) or 0
                if hp > 0 and tries <= KILL_TRIES then
                    -- Again from the world, then from the host's player
                    -- (a headcrab sometimes drops the world's blows: runs
                    -- 8 and 13), then with the SetHealth input.
                    local pl = tries > 2 and localPlayer() or nil
                    if tries > 6 then
                        pcall(DoEntFireByInstanceHandle, n.copy, "SetHealth", "0", 0, pl, pl)
                    end
                    S.npcHurt(w, n, n.copy, hp + 1, n.copy:GetCenter(), Vector(0, 0, 0), pl)
                    if n.killNext ~= nil then
                        n.killNext = tries + 1
                    end
                end
            end
        end
    end

    -- hlamp_wshoot <id> <head|chest|center> <dmg>: our player shoots enemy
    -- id's puppet as a gun would, for checks without VR (no gun fires in a
    -- game without a headset): a ray from its eyes at that part, traced as
    -- a bullet is, and the game's damage on what it hits. The hit is then
    -- placed like a VR shot (the damage output comes a moment later; the
    -- part it was placed on shows in hlamp_wnpcinfo's lastshot). Answers
    -- WSHOT id=<id> aim=<part> ent=<what the ray met> ok=<0|1>.
    Convars:RegisterCommand("hlamp_wshoot", function(_, idText, aim, dmgText)
        local w = W()
        local id = tonumber(idText) or -1
        local n = w.npc[id]
        local pl = localPlayer()
        local function answer(ent, ok, more)
            local f = { { "id", id }, { "aim", aim or "-" }, { "ent", ent }, { "ok", ok and 1 or 0 } }
            for _, kv in ipairs(more or {}) do
                f[#f + 1] = kv
            end
            emit("WSHOT", f)
        end
        if n == nil or pl == nil or not valid(n.puppet) then
            answer("none", false)
            return
        end
        -- The body: its middle, well below the chest attachment, which sits
        -- at the neck (s40); a ray just below the neck can pass through a
        -- leaning zombie's head (run 11), and so can one at its middle
        -- while it is bent in a flinch (run 19): the stomach.
        local body = attach(n.puppet, n.kind.body)
        local mid = n.puppet:GetCenter()
        local target = (aim == "head" and attach(n.puppet, n.kind.head))
            or (aim == "chest" and body ~= nil and Vector(body.x, body.y, math.min(body.z - BODY_BELOW, mid.z - 8)))
            or mid
        local from = pl:EyePosition()
        if aim == "chest" then
            -- Level, as from a gun held low: from eye height a zombie
            -- close by shows its head in front of its body (run 12).
            -- At least 48 units out. (A headcrab, aimed at its center, is
            -- shot from the eyes: at the player's feet a level shot meets
            -- the floor, runs 18 and 20.)
            local flat = Vector(from.x - target.x, from.y - target.y, 0)
            if flat:Length() < 1 then
                flat = Vector(-pl:GetForwardVector().x, -pl:GetForwardVector().y, 0)
            end
            from = target + flat:Normalized() * math.max(flat:Length(), 48)
        end
        local dir = (target - from):Normalized()
        S.shot = { from = from, dir = dir, t = Time(), dmg = tonumber(dmgText) or 8, ignore = pl }
        local tr = { startpos = from, endpos = from + dir * SHOT_RANGE, mask = SHOT_MASK, ignore = pl }
        pcall(TraceLine, tr)
        local hit = tr.hit and tr.enthit or nil
        S.shot.hit, S.shot.pos = hit, tr.pos
        local what = "world"
        if hit == n.puppet then
            what = "puppet"
        elseif hit ~= nil and hit == n.copy then
            what = "copy"
        elseif hit ~= nil and valid(hit) and hit:GetClassname() ~= "worldent" then
            what = hit:GetClassname()
        elseif not tr.hit then
            what = "none"
        end
        -- Only the enemy aimed at is hurt: a check shot that meets
        -- something else (another enemy's puppet in the way) is a miss.
        if what ~= "puppet" then
            S.shot = nil
        else
            local info = CreateDamageInfo(pl, pl, dir * 100, tr.pos, S.shot.dmg, 2)
            pcall(function() hit:TakeDamage(info) end)
            DestroyDamageInfo(info)
        end
        -- HM-336: the name of what it met, so a miss can be told apart.
        local okN, hitName = pcall(function() return hit:GetName() end)
        answer(what, what == "puppet", { { "from", vec3(from) }, { "to", vec3(target) },
            { "at", vec3(tr.pos) }, { "org", vec3(n.puppet:GetAbsOrigin()) },
            { "name", (okN and hitName ~= nil and hitName ~= "") and hitName or "-" } })
    end, "HLA-MP: shoot an enemy's puppet as a gun would (checks)", 0)
end)()

-- HM-56: thrown objects on enemies (docs/research/enemies.md, "Thrown
-- objects (HM-56)"). Client: a prop thrown at a puppet does no damage in
-- this game (s39), so the hit is noticed here. A prop our player lets go of
-- is followed each frame from that moment (its velocity from its places,
-- the first one the hand's). When its velocity changes sharply it struck
-- something: if the way it was going this frame, swept as a box of its
-- size and traced as a shot is (MASK_SHOT), meets a puppet, or passes
-- through a puppet's box before anything else, it struck that enemy, at
-- the speed it had just before. The damage is the game's own for
-- that speed (one game, s42 and s43) and goes to the host as plain damage
-- (WHIT by=player); each throw hurts an enemy once. Host: applied with the
-- game's damage, like a shot.
;(function()
    local SHOT_MASK = 1174421507 -- MASK_SHOT
    local FLY_FOR = 3.0          -- seconds after a let-go a prop is followed
    local STRUCK_DV = 150        -- units a second of sudden change: it struck something
    local REACH_MORE = 16        -- units past where the frame took it that still count
    -- HM-338: a lighter thing hurts nobody (a paint can of 1.4 took nothing
    -- from a zombie, HM-335 s198); one under LIGHT_MASS hurts at most
    -- LIGHT_CAP (a cardboard box of 4.1 took 5 at 906 and 1139, s198, s201).
    local MIN_MASS = 2
    local LIGHT_MASS, LIGHT_CAP = 5, 5
    -- HM-338: a frame whose speed jumps past this much of the one before
    -- (and JUMP_MORE more) is a jump of place, not flight: HM-336's runs read
    -- 4924 to 5443 for a throw of 1250, and a strike at that speed.
    local JUMP_TIMES, JUMP_MORE = 1.5, 300
    S.THROWN_SAME = 0.5          -- seconds: the puppet's own damage output is the same hit
    -- The damage an enemy takes in the host's game from a prop striking it
    -- at a speed, per kind (by class prefix; the first row at or under the
    -- speed, as the client's game measures it). HM-338, from HM-335's and
    -- HM-336's quiet runs (docs/research/enemies.md, "Thrown objects on
    -- every kind (HM-338)"): the game's physics damage isn't a function of
    -- speed alone (the same throw of 1250 took 100 or 500 from a zombie), so
    -- each row is what the host's game took most often near that speed.
    -- The headcrabs (all four) take 10 where the zombie takes 5 and never
    -- 500; a soldier takes 100 from a slow drum. HM-344: the manhack takes
    -- nothing, as in the host's game: its drum met a hovering manhack about
    -- thirty times at 620 and 1250 and took no health every time, also with
    -- physdamagescale 1 and the drum owned by the host's player (HM-343).
    -- HM-372: re-measured with the check's drum kept off the floor and only
    -- throws that met the enemy first counted (the earlier runs' drums
    -- often bounced off the floor first, a small headcrab's most of all):
    -- the headcrabs take 5 at about 600, not 10, and a zombie or soldier
    -- 500 at about 1200 (read as low as 1075), not 100.
    local DAMAGE = {
        { prefix = "npc_headcrab", rows = { { 650, 100 }, { 450, 5 } } },
        { prefix = "npc_combine_s", rows = { { 1050, 500 }, { 450, 100 } } },
        { prefix = "npc_manhack", rows = {} },
    }
    local ZOMBIE = { { 1050, 500 }, { 650, 100 }, { 450, 5 } }

    -- The damage for a prop of `mass` (nil: a heavy one) striking an enemy
    -- of class `cls` (nil: the zombie's) at `speed`.
    local function damageFor(speed, cls, mass)
        local rows = ZOMBIE
        for _, k in ipairs(DAMAGE) do
            if cls ~= nil and string.sub(cls, 1, #k.prefix) == k.prefix then
                rows = k.rows
                break
            end
        end
        if mass ~= nil and mass < MIN_MASS then
            return 0
        end
        for _, row in ipairs(rows) do
            if speed >= row[1] then
                if mass ~= nil and mass < LIGHT_MASS then
                    return math.min(row[2], LIGHT_CAP)
                end
                return row[2]
            end
        end
        return 0
    end
    S.thrownDamage = damageFor

    local fly = {} -- prop id -> what is followed of it

    -- The enemy whose puppet is e, if any.
    local function puppetOf(w, e)
        for id, n in pairs(w.npc) do
            if n.puppet == e then
                return id, n
            end
        end
        return nil
    end

    -- The enemy whose puppet's box the way from a to b (a prop whose
    -- sides are r out from its middle, up to rz above and below) passes
    -- through. The puppet collides with physics by its box (solid 2), but
    -- a shot's trace meets only its hitboxes, which a prop striking its
    -- edge can miss (a pair run: a throw at 1000 struck its box, the trace
    -- met nothing).
    local function puppetOnWay(w, a, b, r, rz)
        for id, n in pairs(w.npc) do
            local pup = n.puppet
            if valid(pup) then
                local o = pup:GetAbsOrigin()
                local mins, maxs = pup:GetBoundingMins(), pup:GetBoundingMaxs()
                local reach = math.max(maxs.x, maxs.y, -mins.x, -mins.y) + r
                -- Nearest point of the way to the puppet's upright axis.
                local d = b - a
                local flat2 = d.x * d.x + d.y * d.y
                local k = 0
                if flat2 > 0.001 then
                    k = math.max(0, math.min(1, ((o.x - a.x) * d.x + (o.y - a.y) * d.y) / flat2))
                end
                local q = a + d * k
                local apart = math.sqrt((q.x - o.x) ^ 2 + (q.y - o.y) ^ 2)
                if apart <= reach and q.z >= o.z + mins.z - rz and q.z <= o.z + maxs.z + rz then
                    return id, n
                end
            end
        end
        return nil
    end

    -- Held (a hand, or a check's hlamp_wgrab): not flying.
    local function held(w, id)
        local p = w.prop[id]
        return w.held[id] or (p ~= nil and p.held)
    end

    local function struck(w, nid, n, speed, now, mass)
        local dmg = damageFor(speed, w.classOf and w.classOf[nid], mass)
        n.thrown = (n.thrown or 0) + 1
        n.lastThrown = string.format("%.0f:%d", speed, dmg)
        -- Kept past the enemy's death (a killing throw), for checks.
        w.thrownNote = w.thrownNote or {}
        w.thrownNote[nid] = string.format("%d/%s", n.thrown, n.lastThrown)
        if dmg <= 0 or n ~= w.npc[nid] or now - (n.healthHitAt or -10) <= S.THROWN_SAME then
            return
        end
        n.thrownAt = now
        if S.flinch ~= nil then
            S.flinch(n)
        end
        emit("WHIT", { { "id", nid }, { "dmg", dmg }, { "by", "player" }, { "how", "thrown" } })
    end

    -- Client: our player let go of prop id at velocity vel (a Vector, or
    -- nil when not known): it is followed from here.
    S.thrownStart = function(w, id, vel)
        local e = w.byId[id]
        if w.role ~= "client" or w.prop == nil or w.prop[id] == nil or not valid(e) then
            return
        end
        local okM, mass = pcall(function() return e:GetMass() end)
        if not (okM and type(mass) == "number" and mass >= MIN_MASS) then
            fly[id] = nil
            return
        end
        local mins, maxs = e:GetBoundingMins(), e:GetBoundingMaxs()
        local size = maxs - mins
        fly[id] = { e = e, since = Time(), done = {}, half = size * 0.25,
            r = math.max(size.x, size.y) * 0.5, rz = size.z * 0.5,
            at = e:GetCenter(), t = Time(), v = vel, mass = mass }
    end

    S.thrownFlying = function()
        local k = 0
        for _ in pairs(fly) do
            k = k + 1
        end
        return k
    end

    S.thrownTick = function(w, now)
        local later = S.throwLater
        if later ~= nil and now >= later.due then
            -- hlamp_wthrowat's throw (checks): let go, at that speed.
            S.throwLater = nil
            local e = w.byId[later.id]
            if valid(e) then
                -- HM-343: from where its target is now (still frozen, so
                -- the prop follows the new place at once).
                if later.te ~= nil and valid(later.te) and later.off ~= nil then
                    local tgt = later.te:GetCenter() + Vector(0, 0, later.up or 0)
                    local from = tgt + later.off
                    pcall(function() e:SetAbsOrigin(from + (e:GetAbsOrigin() - e:GetCenter())) end)
                    later.vel = (tgt - from):Normalized() * later.speed + Vector(0, 0, later.lift)
                end
                S.letGo(w, later.id)
                S.setMotion(e, true)
                pcall(function() e:ApplyAbsVelocityImpulse(later.vel) end)
                S.thrownStart(w, later.id, later.vel)
            end
        end
        if w.role ~= "client" or w.prop == nil or next(w.npc) == nil then
            fly = {}
            return
        end
        for id, f in pairs(fly) do
            local e = f.e
            if not valid(e) or now - f.since > FLY_FOR or held(w, id) then
                fly[id] = nil
            elseif now > f.t then
                -- A physics prop's GetVelocity reads 0 (s42): from places.
                local c = e:GetCenter()
                local v = (c - f.at) * (1 / (now - f.t))
                if f.v ~= nil and v:Length() > f.v:Length() * JUMP_TIMES + JUMP_MORE then
                    -- HM-338: a jump of place, not flight: the speed before
                    -- it is kept, and nothing struck this frame.
                    f.jumps = (f.jumps or 0) + 1
                    v = nil
                elseif f.v ~= nil then
                    local dv = (v - f.v):Length()
                    f.dvMax = math.max(f.dvMax or 0, dv)
                    local sp = f.v:Length()
                    if dv >= STRUCK_DV and sp > 1 then
                        -- Where it was going this frame, from where it was.
                        local way = f.v * (now - f.t) + f.v * (REACH_MORE / sp)
                        local tr = { startpos = f.at, endpos = f.at + way, min = f.half * -1, max = f.half,
                            mask = SHOT_MASK, ignore = e }
                        pcall(TraceHull, tr)
                        local nid, n = nil, nil
                        if tr.hit and valid(tr.enthit) then
                            nid, n = puppetOf(w, tr.enthit)
                        end
                        if nid == nil then
                            -- Not a wall first: the puppet's box on the way.
                            local stop = (tr.hit and tr.fraction ~= nil) and (f.at + way * tr.fraction) or (f.at + way)
                            nid, n = puppetOnWay(w, f.at, stop, f.r, f.rz)
                        end
                        if nid ~= nil then
                            n.tDv = math.max(n.tDv or 0, dv)
                            if not f.done[nid] then
                                f.done[nid] = true
                                struck(w, nid, n, sp, now, f.mass)
                            end
                        end
                    end
                end
                f.at, f.t, f.v = c, now, v or f.v
            end
        end
    end
end)()

-- hlamp_wnpc <id> <x y z pitch yaw roll> <anim>: where the host's enemy is
-- and what it is doing (client).
Convars:RegisterCommand("hlamp_wnpc", function(_, idText, x, y, z, p, yw, r, animText)
    local w = W()
    local n = w.npc[tonumber(idText)]
    local t = { tonumber(x), tonumber(y), tonumber(z), tonumber(p), tonumber(yw), tonumber(r) }
    if n == nil or t[6] == nil or w.role ~= "client" then
        return
    end
    local ok, err = pcall(function()
        local at = Vector(t[1], t[2], t[3])
        for _, e in ipairs({ n.copy, n.puppet }) do
            -- A copy bone merged onto the puppet goes with it (HM-53).
            -- HM-361: a graph actor's copy (the snark) is our own, left where
            -- its own game keeps it.
            if valid(e) and not (e == n.copy and (n.merged or n.graph)) then
                e:SetAbsOrigin(at)
                e:SetAngles(t[4], t[5], t[6])
            end
        end
        local code = tonumber(animText) or A_IDLE
        if n.kind.anims[code] == nil then
            code = A_IDLE
        end
        -- HM-53: a flinch this game played for its own player's shot plays
        -- out before the host's animation comes back. HM-55: a puppet
        -- playing the host's scripted animation plays no codes.
        if S.scriptOn(w, tonumber(idText)) then
            n.shownAt = t
            return
        end
        if Time() >= (n.flinchTo or 0) or code == A_FLINCH or not LOOPS[code] then
            playAnim(n, code)
        end
        n.shownAt = t
    end)
    if not ok then
        emit("ERROR", { { "where", "wnpc" }, { "what", err } })
    end
end, "HLA-MP: place and animate the host's enemy", 0)

-- hlamp_wlook <id> <look> (HM-52): how the host's enemy looks (client).
-- Kept, so an enemy that gets its puppet later still gets it.
Convars:RegisterCommand("hlamp_wlook", function(_, idText, text)
    local w = W()
    local id = tonumber(idText)
    if id == nil or w.role ~= "client" or S.parseLook(text) == nil then
        return
    end
    w.lookWant[id] = text
    local ok, err = pcall(S.applyLook, w, id, w.npc[id])
    if not ok then
        emit("ERROR", { { "where", "wlook" }, { "what", err } })
    end
end, "HLA-MP: the host's look for an enemy", 0)

-- hlamp_wsethealth <hp> (checks, HM-113): sets our player's health.
Convars:RegisterCommand("hlamp_wsethealth", function(_, hpText)
    local p = localPlayer()
    local hp = tonumber(hpText)
    if p ~= nil and hp ~= nil then
        pcall(function() p:SetHealth(hp) end)
    end
    emit("WHEALTHSET", { { "hp", (p and health(p)) or "-" } })
end, "HLA-MP: set our player's health (checks)", 0)

-- hlamp_whurt <amount> <id>: the host's enemy id hit our player.
Convars:RegisterCommand("hlamp_whurt", function(_, amountText, idText)
    local w = W()
    local player = localPlayer()
    local amount = tonumber(amountText) or 0
    if player == nil or amount <= 0 then
        return
    end
    local n = w.npc[tonumber(idText)]
    local by = (n and valid(n.copy)) and n.copy or player
    -- HM-113: the blast of the host's grenade (its id): blast damage
    local nade = n == nil and S.isNade(w.classOf[tonumber(idText) or -1])
    -- HM-326: a poison headcrab's bite is poison, which the game itself
    -- gives back (s169: 25 back in about 5 s, as in single player).
    local poison = not nade and S.isPoisoner(n and valid(n.copy) and n.copy or nil, w.classOf[tonumber(idText) or -1])
    local before = health(player)
    local info = CreateDamageInfo(by, by, Vector(0, 0, 0), player:GetAbsOrigin(), amount,
        nade and 64 or (poison and S.DMG_POISON or 4))
    local ok, err = pcall(function() player:TakeDamage(info) end)
    DestroyDamageInfo(info)
    w.hurts = w.hurts + 1
    -- HM-322: what each of the last 16 hits took (WHEALTH dmgs=, checks;
    -- a blast's marked b).
    w.hurtDmgs = w.hurtDmgs or {}
    table.insert(w.hurtDmgs, string.format("%s%d", nade and "b" or "", math.floor(amount + 0.5)))
    if #w.hurtDmgs > 16 then
        table.remove(w.hurtDmgs, 1)
    end
    if poison then
        w.poisonHurts = (w.poisonHurts or 0) + 1
    end
    if nade then
        w.blastHurts = (w.blastHurts or 0) + 1
        w.lastBlast = string.format("%s:%d:%s>%s", idText, amount, tostring(before or "-"),
            tostring(health(player) or "-"))
    end
    S.hurtAt = Time() -- HM-101: what our player touches now is the attack's doing
    emit("WHURT", { { "id", idText or "-" }, { "dmg", amount }, { "before", before or "-" },
        { "hp", health(player) or "-" }, { "ok", ok and 1 or 0 } })
    if not ok then
        emit("ERROR", { { "where", "whurt" }, { "what", err } })
    end
end, "HLA-MP: the host's enemy hit our player", 0)

-- hlamp_whit <id> <amount> player|world: hurts our copy of an enemy as our
-- player's shot (or the world) would. For checks (hlamp-bot pair --enemies).
Convars:RegisterCommand("hlamp_whit", function(_, idText, amountText, who)
    local w = W()
    local id = tonumber(idText)
    local n = w.npc[id]
    if n == nil or not valid(n.copy) then
        return
    end
    local by = nil
    if who == "player" then
        by = localPlayer()
        w.cause[id] = Time()
    end
    by = by or Entities:FindByClassname(nil, "worldent") or n.copy
    local info = CreateDamageInfo(by, by, Vector(0, 0, 0), n.copy:GetCenter(), tonumber(amountText) or 10, 2)
    local ok, err = pcall(function() n.copy:TakeDamage(info) end)
    DestroyDamageInfo(info)
    if not ok then
        emit("ERROR", { { "where", "whit" }, { "what", err } })
    end
end, "HLA-MP: hurt our copy of an enemy (checks)", 0)

-- hlamp_wdamage <id|name> <amount> [player]: hurts a shared entity in this game
-- only, as a shot by our player (or the world: a puppet's shove, a zombie)
-- would, so its OnTakeDamage wiring runs here (HM-63: a nailed board's
-- break-or-fall pick). For checks (hlamp-bot pair --late). Prints WDAMAGE.
-- (HM-66: it was also named hlamp_whurt, which replaced the enemy-hit
-- command above, so the host's enemies never hurt a client's player.)
Convars:RegisterCommand("hlamp_wdamage", function(_, idText, amountText, who)
    local w = W()
    local id = tonumber(idText)
    if id == nil and idText ~= nil then
        -- HM-48: or by name (a route can't know a spawn's id).
        local named = Entities:FindByName(nil, idText)
        id = named and w.idOf[named]
    end
    local e = id and w.byId[id]
    if not valid(e) then
        emit("WDAMAGE", { { "id", idText or "-" }, { "ok", 0 } })
        return
    end
    local by = nil
    if who == "player" then
        by = localPlayer()
        w.cause[id] = Time()
    end
    by = by or Entities:FindByClassname(nil, "worldent") or e
    local info = CreateDamageInfo(by, by, Vector(0, 0, 0), e:GetCenter(), tonumber(amountText) or 1, 2)
    local ok, err = pcall(function() e:TakeDamage(info) end)
    DestroyDamageInfo(info)
    if not ok then
        emit("ERROR", { { "where", "wdamage" }, { "what", err } })
    end
    emit("WDAMAGE", { { "id", id }, { "ok", ok and 1 or 0 } })
end, "HLA-MP: hurt a shared entity in this game only (checks)", 0)

-- hlamp_wnpcinfo <id>: answers WNPCINFO with what this game has for an
-- enemy, for checks.
Convars:RegisterCommand("hlamp_wnpcinfo", function(_, idText)
    local w = W()
    local id = tonumber(idText) or -1
    local n = w.npc[id]
    local e = w.byId[id]
    local seq = "-"
    if n ~= nil and valid(n.puppet) then
        local ok, s = pcall(function() return n.puppet:GetSequence() end)
        seq = ok and tostring(s) or "-"
    end
    local rag = Entities:FindByName(nil, "hlamp_rag_" .. id)
    if w.role == "host" then
        -- The host's enemy became a ragdoll with its own name (HM-27).
        rag = nil
        local name = w.npcName[id]
        if name ~= nil and name ~= "" then
            for _, r in ipairs(Entities:FindAllByName(name)) do
                if r:GetClassname() == "prop_ragdoll" then
                    rag = r
                end
            end
        end
    end
    emit("WNPCINFO", {
        { "id", id },
        { "role", w.role or "-" },
        { "npc", n ~= nil and 1 or 0 },
        { "valid", valid(e) and 1 or 0 },
        { "hp", valid(e) and (health(e) or "-") or "-" },
        { "at", valid(e) and fmt(transformOf(e)) or "none" },
        { "anim", n and ((w.role == "client" and n.anim or n.sentAnim) or "-") or "-" },
        { "pup", (n and valid(n.puppet)) and 1 or 0 },
        { "pupat", (n and valid(n.puppet)) and fmt(transformOf(n.puppet)) or "none" },
        { "seq", seq, 96 },
        { "rag", valid(rag) and 1 or 0 },
        { "chase", (n and n.chase) and n.chase.slot or "-" },
        { "sends", (n and n.chase) and (n.chase.sends or 0) or "-" },
        { "goal", (n and n.chase and n.chase.sentAt) and string.format("%.0f,%.0f,%.0f",
            n.chase.sentAt.x, n.chase.sentAt.y, n.chase.sentAt.z) or "-" },
        { "named", (n and n.chase and n.chase.named) and 1 or 0 },
        { "cdist", (n and n.chase and n.chase.dist) and string.format("%.0f", n.chase.dist) or "-" },
        -- HM-323: the scripted sends in all and whether it was handed to its
        -- own AI for good (a manhack after its one flight).
        { "own", n and string.format("%d,%d", n.flights or 0, n.handed and 1 or 0) or "-" },
        { "attacks", n and (n.attacks or 0) or "-" },
        { "hits", n and n.hits or "-" },
        { "wakes", n and (n.wakes or 0) or "-" }, -- HM-329: S.wakeAt's schedules
        -- HM-52: the look this game shows (host: its enemy; client: the
        -- puppet) and, on a client, the copy's and the ragdoll's.
        { "look", (n and S.lookOf(w.role == "client" and n.puppet or n.copy)) or "-", S.LOOK_MAX },
        { "copylook", (n and w.role == "client" and S.lookOf(n.copy)) or "-", S.LOOK_MAX },
        { "raglook", (valid(rag) and S.lookOf(rag)) or "-", S.LOOK_MAX },
        -- HM-53: shots by part (host: applied to its enemy; client: placed
        -- on its puppet), the last one's part and amount, and on a client
        -- whether the copy is bone merged onto the puppet and the puppet
        -- solid.
        { "shots", n and string.format("%d,%d,%d", (n.shotN or {})[0] or 0, (n.shotN or {})[1] or 0,
            (n.shotN or {})[2] or 0) or "-" },
        { "lastshot", (n and n.lastShot) or "-" },
        -- HM-56: thrown objects (client: hits noticed on its puppet, the
        -- last one's speed and damage; host: plain damage requests
        -- applied, the last one's amount).
        { "thrown", (n and string.format("%d/%s", n.thrown or 0, n.lastThrown or "-"))
            or (w.thrownNote and w.thrownNote[id]) or "-" },
        -- Client: the biggest change of velocity a followed prop had
        -- striking the puppet, and props followed now (failure messages).
        { "tdbg", n and string.format("%.0f,%d", n.tDv or 0, S.thrownFlying and S.thrownFlying() or 0) or "-" },
        -- Host, HM-342: its last hits, <time>:<health after>:<attacker>.
        { "hurts", (n and n.hurts and #n.hurts > 0) and table.concat(n.hurts, ",") or "-", 400 },
        { "merged", (n and n.merged) and 1 or 0 },
        -- Client: the puppet's damage outputs, and of them shots that met
        -- something else when traced again (checks).
        { "pdbg", n and string.format("%d,%d", n.hitCalls or 0, n.hitMissed or 0) or "-" },
        -- Once it died: milliseconds from this game's last shot at it to
        -- its ragdoll.
        { "deathms", (w.deathMs or {})[id] or "-" },
        -- HM-95: pieces of its kind in this game (props and ragdolls).
        { "pieces", S.npcPieceCount(w, id) },
        -- HM-96: gunfire (host: shots the addon had it fire at other
        -- players' avatars; client: its gun's sounds the puppet made).
        { "fired", n and (n.fired or 0) or "-" },
        -- HM-113: grenades (host: thrown by it, exploded, blast hits on
        -- other players, its last grenade's id, where its last one
        -- exploded; client: explosions shown, blasts that hurt our player,
        -- the last as id:dmg:before>after, where the last explosion was).
        { "nades", w.role == "host" and (function()
            local st = S.nadeStat(w, id)
            return string.format("%d,%d,%d,%s,%s", st.thrown, st.blasts, st.hits, tostring(st.last or "-"),
                st.at and string.format("%.1f;%.1f;%.1f", st.at.x, st.at.y, st.at.z) or "-")
        end)()
            or string.format("%d,%d,%s,%s", w.booms or 0, w.blastHurts or 0, w.lastBlast or "-",
                w.boomAt and string.format("%.1f;%.1f;%.1f", w.boomAt.x, w.boomAt.y, w.boomAt.z) or "-") },
        -- HM-55: the scripted animation (host: the script it sent; client:
        -- the name its puppet plays for the host's script, and how many ms
        -- after the host's enemy began its action the puppet began it),
        -- and where the eyes are (host: its enemy's; client: the puppet's).
        { "script", (n and (w.role == "client" and n.scriptAnim or n.scriptText)) or "-", 255 },
        { "slag", (n and n.scriptLag) or "-" },
        { "swant", (function()
            local s = w.scriptWant and w.scriptWant[id]
            return (s == nil and "-" or (s.act and "act" or "idle")) .. "/" .. ((w.scriptN or {})[id] or 0)
        end)() },
        { "eyes", (function()
            local from = n and (w.role == "client" and n.puppet or n.copy)
            if not valid(from) then
                return "-"
            end
            local okA, idx = pcall(function() return from:ScriptLookupAttachment("eyes") end)
            if not okA or idx == nil or idx <= 0 then
                return "-"
            end
            local p = from:GetAttachmentOrigin(idx)
            return string.format("%.1f,%.1f,%.1f", p.x, p.y, p.z)
        end)() },
    })
end, "HLA-MP: print what the addon knows of an enemy", 0)

-- hlamp_wnpcspawn <class> <x> <y> <z> <yaw> <name>: makes an enemy in this
-- game, as the map's own makers would (checks, on the host). HM-343: an
-- optional [physdamagescale] key value, as the maps give their manhacks.
Convars:RegisterCommand("hlamp_wnpcspawn", function(_, class, x, y, z, yaw, name, physText)
    -- HM-268: through S.spawnReady, answered once it is made.
    local kv = {
        origin = string.format("%s %s %s", x or 0, y or 0, z or 0),
        angles = "0 " .. (yaw or 0) .. " 0",
        targetname = name or "check_enemy",
    }
    if tonumber(physText) ~= nil then
        kv.physdamagescale = physText
    end
    S.spawnReady(class or "npc_zombie", kv, function(e)
        emit("WNPCSPAWNED", { { "ok", valid(e) and 1 or 0 }, { "i", valid(e) and e:GetEntityIndex() or "-" } })
    end)
end, "HLA-MP: make an enemy (checks)", 0)

-- hlamp_whealth: answers WHEALTH hp=<our player's health> hurts=<n>
-- (poison=<n>: how many were a poison bite, HM-326).
Convars:RegisterCommand("hlamp_whealth", function()
    local p = localPlayer()
    local d = W().hurtDmgs
    emit("WHEALTH", { { "hp", p and (health(p) or "-") or "-" }, { "hurts", W().hurts },
        { "dmgs", (d ~= nil and #d > 0) and table.concat(d, ",") or "-", 96 },
        { "poison", W().poisonHurts or 0 } })
end, "HLA-MP: print our player's health (checks)", 0)
