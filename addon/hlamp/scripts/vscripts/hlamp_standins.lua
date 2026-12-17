-- HLA-MP: stand-ins for other players in the host's game, a module of
-- hlamp_main.lua (P-8 m2, HM-319).
--
-- What it holds: the stand-ins, kept every tick from hlamp_players.lua's
-- think (S.sinThink), and hlamp_sininfo for checks. The host's game knows only its own player, so its enemies can't see a
-- client's. For each other player in the map the host keeps one awake
-- npc_vr_citizen_male, named hlamp_sin_<slot>, at that player's feet
-- (docs/projects/P-8.md, "The stand-in recipe (m2)"):
-- - made with SpawnEntityFromTableAsynchronous (the model may not be loaded,
--   HM-268) at the avatar's feet, and SetAbsOrigin to the feet every tick;
-- - not solid (DisableCollision), health padded to PAD;
-- - unseen: rendermode 10 on the body and on every child (its four clothes
--   and a TeleportBuffer), set again every second for children made later;
-- - neutral: one ai_relationship per enemy class and for the player,
--   subject the stand-in, disposition 4. Never SetRelationship (s14 to s17
--   closed the game);
-- - made again when it goes (a map trigger's Kill, s139), removed when the
--   player leaves or the world stops being the host's.
-- It is never shared: hlamp_world.lua lists nothing named hlamp*, and
-- hlamp_npcs.lua skips hlamp_sin_* (no WNPC for it). P-7's recorder
-- (hlamp_wtrack.lua) leaves it and everything parented to it out.
-- Hated (HM-320): one ai_relationship per enemy kind (SIN.HATERS, subject
-- the class, target hlamp_sin_*, disposition 1) at the host's player's rank
-- (SIN.RANK), and a copy aimed at the stand-ins of each of the map's
-- relationships at !player (SIN.MIRROR), under the map's name so the map's
-- own inputs apply and revert it. STANDREL lines say what was made.
-- Its hits (HM-321): each tick the health it lost is put back and paired
-- with the attackers its OnDamaged named; a hit by an enemy that counts
-- (S.sinHitValue: zombies, headcrabs, soldiers and their grenades,
-- manhacks) goes to that player's game as WNPCHIT at the player's value
-- for that attack. The world, triggers, players and other NPCs give
-- nothing. STANDHIT slot=N by=<class> name id read=<lost> what sent=<dmg>
-- to=<id sent> per hit (sent=0: not counted).
--
-- STANDIN lines: what=made|kept|gone|remade|removed slot=N, with where it
-- stands and how far it is from the player's feet. `kept` every KEPT_EVERY
-- seconds per stand-in. hlamp_sininfo prints one STANDINFO line per
-- stand-in and, in any game, how many entities named hlamp_sin_* it has.

local S = HLAMP
local emit, valid = S.emit, S.valid

S.SIN_PREFIX = "hlamp_sin_"
local SIN = {
    PAD = 100000,
    KEPT_EVERY = 5,     -- seconds between kept lines
    -- HM-349: owned by the host's player the stand-in is walked through on
    -- the desktop, but a VR player's body and hands still met it as a box.
    -- So while the host's eyes or a hand come within DODGE units of it
    -- (along the floor) it waits DODGE_DOWN units below its feet, out of
    -- reach, and comes back once all are beyond DODGE_BACK.
    DODGE = 40,
    DODGE_BACK = 56,
    DODGE_DOWN = 1000,
    PAINT_EVERY = 1,    -- seconds between rendermode passes over children
    AGAIN_AFTER = 1,    -- seconds before a stand-in that went is made again
    EYE = 64,           -- an avatar's eyes above its feet (no-VR players)
    FLOOR = 33570827,   -- the floor trace's mask (hlamp_npcs.lua's)
    -- Neutral to these (subject the stand-in): the enemies of P-8 and the
    -- host's player. A class not in the map costs nothing.
    NEUTRAL = { "player", "npc_zombie", "npc_zombie_blind", "npc_headcrab", "npc_headcrab_fast",
        "npc_headcrab_black", "npc_headcrab_armored", "npc_combine_s", "npc_manhack",
        "npc_barnacle", "npc_antlion", "npc_strider", "npc_combine_gunship" },
    -- Hated by these (HM-320): every enemy kind of chapters 1 to 3 that takes
    -- a stand-in (docs/projects/P-8.md). Never npc_barnacle: one told to eats
    -- the stand-in (s125, s126).
    HATERS = { "npc_zombie", "npc_headcrab", "npc_headcrab_fast", "npc_headcrab_black",
        "npc_headcrab_armored", "npc_combine_s", "npc_manhack" },
    -- The rank of the hate: the host's player's (0, the maps' own rank for
    -- !player). A higher one beats distance (s143), so every enemy would
    -- prefer a client to the host.
    RANK = 0,
    -- The maps' ai_relationships aimed at !player, by map (tools/entlump.py:
    -- name, subject, disposition, rank, starts active). For each the host
    -- makes a copy aimed at the stand-ins, under the same name, so the map's
    -- own ApplyRelationship and RevertRelationship reach both (the game
    -- calls no script hook on an input, s156). An unnamed one (false) gets
    -- a name of ours; nothing can send it an input.
    MIRROR = {
        a1_intro_world = {
            { "51_pigeon_roof_1_relationship", "51_pigeon_roof_1", 3, 0, 0 },
            { "51_pigeon_roof_2_relationship", "51_pigeon_roof_2", 3, 0, 0 },
            { "51_pigeon_rooftop_relationship", "51_pigeon_rooftop", 3, 0, 0 },
            { "pigeon_alley_relationship", "pigeon_alley", 3, 0, 0 },
        },
        a2_train_yard = {
            { "relationship_second_zombies_like_player", "second_combine_zombie_*", 4, 0, 0 },
            { "relationship_bridge_lower_left_zombie_like_player", "bridge_lower_left_zombie_1", 4, 0, 1 },
            { "relationship_soldier_vs_zombies_player", "soldier_vs_zombie_combine_*", 3, 0, 1 },
            { "relationship_bridge_zombie_lower_right_1_likes_player", "bridge_zombie_lower_right_1", 3, 0, 0 },
        },
        a3_c17_processing_plant = {
            { "1517_197_supp_intro_combine_ai_relation_player", "1517_197_supp_intro_combine_npc_1", 4, 0, 1 },
            { "1517_197_supp_intro_zombie_ai_relationship_to_player", "1517_197_supp_intro_zombie_npc_*", 4, 0, 0 },
        },
        a3_distillery = {
            { "cheeky_headcrab_relationship", "cheeky_headcrab", 3, 0, 0 },
        },
        a3_hotel_interior_rooftop = {
            { "blackcrabarea_crabs_relationship", "blackcrabarea_nestcrab*", 4, 0, 0 },
            { "ledgecrows_like_player_relationship", "ledgecrows_crow*", 3, 0, 0 },
        },
        a3_hotel_street = {
            { "167_18945_bridge_squad_set_player_relationship", "npc_combine_s", 1, 60, 0 },
        },
        a3_hotel_street_commentary = {
            { "a2_06_move_npc_relationship_1", "a2_06_move_npc_1", 4, 0, 0 },
        },
        a3_station_street = {
            { "wander_zombie_relationship", "wander_zombie_npc_*", 4, 0, 1 },
            { "monitor_relationship", "monitor_npc_*", 4, 0, 0 },
            { "relationship_zombie_grenade_solution_room", "zombie_grenade_solution_room", 3, 0, 1 },
        },
        a4_c17_parking_garage = {
            { "enemyfinder_strider_exam_soldiers", "combine_soldier_spawned_b", 1, 10, 0 },
        },
        a4_c17_tanker_yard = {
            { "combine_gantry_01_relationship_01", "combine_gantry_01", 3, 0, 0 },
            { "rumpel_01_relationship_01", "combine_rumpel_hall_01", 3, 0, 0 },
            { "rumpel_02_relationship_01", "combine_rumpel_hall_02", 3, 0, 0 },
            { "roof_antlions_like_player_relationship", "@rooftop_antlion", 3, 0, 0 },
            { "19_5801_intro_relationship", "19_5801_npc_antlion_portal", 1, 0, 0 },
            { "19_5821_intro_relationship", "19_5821_npc_antlion_portal", 1, 0, 0 },
            { "19_5822_intro_relationship", "19_5822_npc_antlion_portal", 1, 0, 0 },
            { "antlion_tanker_spitter_01_player_relationship", "antlion_tanker_spitter_01", 1, 1, 0 },
            { "antlion_tanker_spitter_02_player_relationship", "antlion_tanker_spitter_02", 1, 0, 0 },
            { "antlion_tanker_spitter_03_player_relationship", "antlion_tanker_spitter_03", 1, 0, 0 },
        },
        a4_c17_water_tower = {
            { "11571_976_relationship_turret_player", "11571_976_combine_turret", 3, 0, 1 },
            { "11571_976_relationship_antlion_player", "11571_976_antlion_actor", 3, 0, 1 },
            { "11571_977_relationship_turret_player", "11571_977_combine_turret", 3, 0, 1 },
            { "11571_977_relationship_antlion_player", "11571_977_antlion_actor", 3, 0, 1 },
        },
        a4_c17_zoo = {
            { "combine_hate_player_relation", "npc_combine_s", 1, 20, 0 },
            { "ragdoll_zombie_exhibit_b_01_likes_player", "ragdoll_zombie_exhibit_b_01", 3, 0, 0 },
            { false, "14_2827_combine_turret", 3, 0, 1 },
            { "14_7844_relationship_turret_player", "14_7844_combine_turret", 3, 0, 1 },
            { "14_7844_relationship_antlion_player", "14_7844_antlion_actor", 3, 0, 1 },
        },
        a5_vault = {
            { "soldiers_relationship", "npc_combine_s", 4, 0, 1 },
        },
    },
    -- What makes the map revert those (map data: the outputs that send
    -- RevertRelationship to them): mirror name, the entity that fires it,
    -- its output. A copy reverts to what it held before the map applied
    -- it, which needn't be the hate (HM-320's pair run: two soldiers that
    -- liked the player never shot a stand-in after their zombie died), so
    -- when one of these fires the host applies the hate again to that
    -- relationship's subjects alone. a3_c17_processing_plant's one revert
    -- is fired by an unnamed trigger_once, which the host can't find.
    REVERT = {
        a2_train_yard = {
            { "relationship_soldier_vs_zombies_player", "soldier_vs_zombie_enemy_1", "OnDeath" },
            { "relationship_second_zombies_like_player", "second_combine_zombie_1", "OnDamagedByPlayer" },
            { "relationship_second_zombies_like_player", "second_combine_zombie_2", "OnDamagedByPlayer" },
            { "relationship_bridge_zombie_lower_right_1_likes_player", "relay_bridge_combine_lower_right_1_retreat",
                "OnTrigger" },
        },
    },
    REVERT_LOOK = 1,    -- seconds between looks for the entities that revert
}
S.sin = S.sin or {}    -- slot -> {e, name, pending, rels, made, nextKept, nextPaint, goneAt}

S.isSinName = function(name)
    return type(name) == "string" and string.sub(name, 1, #S.SIN_PREFIX) == S.SIN_PREFIX
end

-- Whether e is a stand-in or is parented (at any depth) to one.
S.isSin = function(e)
    local cur = e
    for _ = 1, 6 do
        if not valid(cur) then
            return false
        end
        local ok, name = pcall(function() return cur:GetName() end)
        if ok and S.isSinName(name) then
            return true
        end
        local okP, par = pcall(function() return cur:GetMoveParent() end)
        if not okP then
            return false
        end
        cur = par
    end
    return false
end

-- Its hits (HM-321, docs/projects/P-8.md "Its hits"): what the client's
-- player takes for a hit an enemy of class `class` landed on its stand-in,
-- which read `amount` there. The player's value, not the NPC's: the game
-- hurts the citizen with NPC values. cv(name, default) reads a skill cvar.
-- Returns the amount, what it was, and whether it is a blast; nil when
-- the attacker isn't an enemy whose hits count (the world, a trigger, a
-- player, an NPC of another kind).
SIN.HIT = {
    npc_zombie = { "sk_zombie_dmg_one_slash", 20, "swipe" },
    npc_headcrab = { "sk_headcrab_melee_dmg", 10, "leap" },
    npc_headcrab_fast = { "sk_headcrab_melee_dmg", 10, "leap" },
    npc_headcrab_armored = { "sk_headcrab_melee_dmg", 10, "leap" },
    npc_headcrab_black = { "sk_headcrab_poison_accumulate_dmg_amt", 25, "bite" },
    npc_manhack = { "sk_manhack_melee_dmg", 15, "cut" },
}
-- A soldier's bullet reads its gun's damage, the same for the player
-- (coop-requirements.md, npc_combine_s); any other amount is its grenade's
-- blast (the stand-in reads the soldier as attacker, not the grenade).
SIN.GUNS = { { "sk_npc_dmg_smg1", 7 }, { "sk_npc_dmg_ar2", 12 } }
SIN.HIT_WAIT = 0.25 -- seconds a drop and its attacker wait for each other
-- HM-322: a soldier's grenade that lands on or bounces off the stand-in
-- reads 1 with the soldier as attacker, seconds before it explodes (pair
-- --grunts, twice in 0.1 s); sent as a blast it counted as three. A
-- soldier's hit this small that isn't its gun's isn't counted.
SIN.BUMP = 2

S.sinHitValue = function(class, amount, cv)
    local h = SIN.HIT[class]
    if h ~= nil then
        return cv(h[1], h[2]), h[3], false
    end
    if class == "npc_combine_s" then
        for _, g in ipairs(SIN.GUNS) do
            if amount == cv(g[1], g[2]) then
                return amount, "bullet", false
            end
        end
        if amount <= SIN.BUMP then
            return nil -- HM-322: its grenade bouncing off the stand-in, not a blast
        end
        return amount, "grenade", true
    end
    if type(class) == "string" and string.sub(class, 1, 17) == "item_hlvr_grenade" then
        return amount, "grenade", true -- its thrower gone before the blast
    end
    return nil
end

local function skill(name, default)
    local ok, v = pcall(function() return Convars:GetFloat(name) end)
    v = ok and tonumber(v) or nil
    if v == nil or v <= 0 then
        return default
    end
    return math.floor(v + 0.5)
end

local function v3(p)
    if p == nil then
        return "-"
    end
    return string.format("%.1f,%.1f,%.1f", p.x, p.y, p.z)
end

-- HM-349: the host's eyes and hands, where its player can touch things.
local function hostReach()
    local p = Entities:GetLocalPlayer()
    if p == nil then
        return {}
    end
    local spots = {}
    local okE, eye = pcall(function() return p:EyePosition() end)
    table.insert(spots, okE and eye or p:GetAbsOrigin())
    local okA, avatar = pcall(function() return p:GetHMDAvatar() end)
    if okA and avatar ~= nil then
        for i = 0, 1 do
            local okH, hand = pcall(function() return avatar:GetVRHand(i) end)
            if okH and hand ~= nil then
                table.insert(spots, hand:GetAbsOrigin())
            end
        end
    end
    return spots
end

-- Whether the stand-in at feet `f` should be out of the way: the nearest of
-- the host's eyes and hands along the floor, against DODGE (or DODGE_BACK
-- while it is already out of the way, so it doesn't flicker).
local function inReach(f, dodging)
    local near = math.huge
    for _, at in ipairs(hostReach()) do
        near = math.min(near, Vector(at.x - f.x, at.y - f.y, 0):Length())
    end
    return near < (dodging and SIN.DODGE_BACK or SIN.DODGE), near
end

-- Where a slot's player stands: the floor under its avatar's head (the
-- stand-in ignored, see FLOOR), or nil when its pose isn't known.
local function sinFeet(slot, s)
    local av = S.slots[slot]
    local t = av and (av.current or av.target)
    local head = t and t.head
    if head == nil then
        return nil
    end
    local h = Vector(head[1], head[2], head[3])
    -- From just under the avatar's headset (so it isn't hit), ignoring the
    -- stand-in, which stops traces though it isn't solid (s137).
    local tr = { startpos = h - Vector(0, 0, 16), endpos = h - Vector(0, 0, SIN.EYE * 3), mask = SIN.FLOOR }
    if s ~= nil and valid(s.e) then
        tr.ignore = s.e
    elseif valid(av.head) then
        tr.ignore = av.head
    end
    pcall(TraceLine, tr)
    if tr.hit and tr.pos ~= nil then
        return tr.pos
    end
    return h - Vector(0, 0, SIN.EYE)
end

-- rendermode 10 (not drawn) on e and every child under it.
local function paint(e, depth)
    if not valid(e) or depth > 4 then
        return 0
    end
    local n = 0
    if pcall(function() e:SetRenderMode(10) end) then
        n = 1
    end
    local ok, kids = pcall(function() return e:GetChildren() end)
    if ok and kids ~= nil then
        for _, c in pairs(kids) do
            n = n + paint(c, depth + 1)
        end
    end
    return n
end

-- The stand-in's ai_relationships (made once per slot, applied again
-- whenever the stand-in is made again).
local function neutral(slot, s)
    if s.rels == nil then
        s.rels = {}
        for i, target in ipairs(SIN.NEUTRAL) do
            local ok, r = pcall(SpawnEntityFromTableSynchronous, "ai_relationship", {
                targetname = "hlamp_sinrel_" .. tostring(slot) .. "_" .. tostring(i),
                subject = s.name, target = target, disposition = "4", rank = "99",
                StartActive = "1", Reciprocal = "0" })
            if ok and valid(r) then
                table.insert(s.rels, r)
            end
        end
    end
    for _, r in ipairs(s.rels) do
        if valid(r) then
            pcall(DoEntFireByInstanceHandle, r, "ApplyRelationship", "", 0, nil, nil)
        end
    end
end

-- One ai_relationship aimed at every stand-in (target hlamp_sin_*).
local function sinRel(name, subject, disp, rank, active)
    local ok, r = pcall(SpawnEntityFromTableSynchronous, "ai_relationship", {
        targetname = name, subject = subject, target = S.SIN_PREFIX .. "*",
        disposition = tostring(disp), rank = tostring(rank),
        StartActive = active and "1" or "0", Reciprocal = "0" })
    if not ok or not valid(r) then
        return nil
    end
    pcall(function() r:GetOrCreatePrivateScriptScope().hlampSinRel = true end)
    if active then
        pcall(DoEntFireByInstanceHandle, r, "ApplyRelationship", "", 0, nil, nil)
    end
    return r
end

-- The enemies' hate for the stand-ins and the copies of the map's
-- relationships at !player (HM-320), made once per map while this game
-- hosts, before any stand-in. Applied once: an active ai_relationship
-- reaches enemies and stand-ins made after it by itself (s154: a zombie
-- made later attacked; s155: a stand-in made again was attacked at once),
-- so nothing applies them again, which would undo a map's relationship
-- the map applied since. The hate is made first and the copies after,
-- so that where both reach a new enemy by themselves the map's word may
-- come last (not measured; the maps' templates apply theirs again).
local function hated()
    local map = S.mapName()
    local h = S.sinHate
    if h ~= nil and h.map == map then
        return
    end
    h = { map = map, list = {}, hate = 0, mirror = 0 }
    S.sinHate = h
    for i, class in ipairs(SIN.HATERS) do
        local r = sinRel("hlamp_sinrel_hate_" .. tostring(i), class, 1, SIN.RANK, true)
        if r ~= nil then
            table.insert(h.list, r)
            h.hate = h.hate + 1
        end
    end
    h.back, h.hooks, h.deaths, h.nextLook = {}, {}, {}, 0
    local reverted = {}
    for _, v in ipairs(SIN.REVERT[map] or {}) do
        reverted[v[1]] = true
    end
    for i, m in ipairs(SIN.MIRROR[map] or {}) do
        local r = sinRel(m[1] or ("hlamp_sinrel_mirror_" .. tostring(i)), m[2], m[3], m[4], m[5] == 1)
        if r ~= nil then
            table.insert(h.list, r)
            h.mirror = h.mirror + 1
        end
        if m[1] and reverted[m[1]] and h.back[m[1]] == nil then
            -- The hate again for this relationship's subjects, applied when
            -- the map reverts it (revertLook).
            local b = sinRel("hlamp_sinrel_back_" .. tostring(i), m[2], 1, SIN.RANK, false)
            if b ~= nil then
                table.insert(h.list, b)
                h.back[m[1]] = b
            end
        end
    end
    emit("STANDREL", { { "what", "made" }, { "map", map }, { "hate", h.hate }, { "rank", SIN.RANK },
        { "mirror", h.mirror }, { "of", #(SIN.MIRROR[map] or {}) } })
end

-- Every REVERT_LOOK seconds: hooks the output of each entity that makes
-- the map revert one of its relationships at !player (they come and go
-- with templates), to apply the hate to its subjects just after.
local function revertLook(now)
    local h = S.sinHate
    if h == nil or now < h.nextLook then
        return
    end
    h.nextLook = now + SIN.REVERT_LOOK
    if not S.sinKillHeard then
        -- An NPC's OnDeath redirected to a script never ran in HM-320's
        -- pair run, though the map's own revert did; the entity_killed
        -- event (s7, s22) is heard instead.
        S.sinKillHeard = true
        pcall(ListenToGameEvent, "entity_killed", function(data)
            local hh = S.sinHate
            local f = hh ~= nil and data ~= nil and hh.deaths[data.entindex_killed] or nil
            if f ~= nil then
                hh.deaths[data.entindex_killed] = nil
                f()
            end
        end, nil)
    end
    for k, v in ipairs(SIN.REVERT[h.map] or {}) do
        local back = h.back[v[1]]
        local ok, list = pcall(Entities.FindAllByName, Entities, v[2])
        for _, e in ipairs((ok and back ~= nil and list) or {}) do
            local idx = e:GetEntityIndex()
            local key = tostring(k) .. ":" .. tostring(idx)
            if h.hooks[key] ~= e then
                h.hooks[key] = e
                local function fire()
                    if valid(back) then
                        -- after the map's own RevertRelationship (delay 0.01)
                        pcall(DoEntFireByInstanceHandle, back, "ApplyRelationship", "", 0.1, nil, nil)
                    end
                    emit("STANDREL", { { "what", "reverted" }, { "name", v[1] }, { "by", v[2] }, { "out", v[3] } })
                end
                if v[3] == "OnDeath" then
                    h.deaths[idx] = fire
                else
                    local fname = "HLAMP_SINREV" .. tostring(k)
                    e:GetOrCreatePrivateScriptScope()[fname] = fire
                    pcall(function() e:RedirectOutput(v[3], fname, e) end)
                end
            end
        end
    end
end

local function unhated()
    local h = S.sinHate
    if h == nil then
        return
    end
    S.sinHate = nil
    for _, r in ipairs(h.list) do
        if valid(r) then
            UTIL_Remove(r)
        end
    end
    emit("STANDREL", { { "what", "removed" }, { "map", h.map } })
end

-- The stand-in's OnDamaged names each hit's attacker (the activator, the
-- same tick as the drop in health, s103); kept until the think pairs it
-- with the drop it read.
local function hookHits(s, e)
    s.hitsBy = {}
    local fname = "HLAMP_SINHURT"
    e:GetOrCreatePrivateScriptScope()[fname] = function(args)
        local a = args and args.activator
        if #s.hitsBy < 16 then
            table.insert(s.hitsBy, { e = a, t = Time() })
        end
    end
    pcall(function() e:RedirectOutput("OnDamaged", fname, e) end)
end

-- One counted hit: sent to that player's game as its own damage
-- (WNPCHIT: the app sends it to that game only, whose hlamp_whurt applies
-- it, blast for a grenade's id).
local function sendHit(slot, s, a, amount)
    local okC, class = pcall(function() return a:GetClassname() end)
    class = okC and class or "-"
    local dmg, what, blast = S.sinHitValue(class, amount, skill)
    local w = S.world
    local id = (w ~= nil and w.idOf ~= nil and w.idOf[a]) or 0
    local okN, name = pcall(function() return a:GetName() end)
    local line = { { "slot", slot }, { "by", class }, { "name", (okN and name ~= "" and name) or "-", 64 },
        { "id", id }, { "read", amount } }
    if okN and type(name) == "string" and string.sub(name, 1, 12) == "hlamp_cnade_" then
        dmg = nil -- HM-339: a client grenade's blast, made by us, hurts no player
    end
    if dmg == nil then
        table.insert(line, { "sent", 0 })
        emit("STANDHIT", line)
        return
    end
    -- HM-322: counted as that enemy's hit (hlamp_wnpcinfo's hits=, the pair
    -- checks), and a blast as its grenades' (hlamp_wnpcnade's hits=), as
    -- the scripted chase counted its own.
    local n = w ~= nil and w.npc ~= nil and w.npc[id] or nil
    if n ~= nil and not blast then
        n.hits = (n.hits or 0) + 1
        n.ownHitAt = Time() -- HM-323: a manhack's puppet shows its attack code a moment
    end
    if blast and class == "npc_combine_s" and w ~= nil and w.nadeStats ~= nil and w.nadeStats[id] ~= nil
        and w.nadeStats[id].last ~= nil then
        w.nadeStats[id].hits = w.nadeStats[id].hits + 1
        id = w.nadeStats[id].last -- its grenade's id: the client's game takes it as a blast
    end
    s.hits = (s.hits or 0) + 1
    s.sent = (s.sent or 0) + dmg
    table.insert(line, { "what", what })
    table.insert(line, { "sent", dmg })
    table.insert(line, { "to", id })
    emit("STANDHIT", line)
    emit("WNPCHIT", { { "slot", slot }, { "id", id }, { "dmg", dmg } })
end

-- Every tick: the health the stand-in lost since the last tick, put back,
-- paired with the attackers OnDamaged named. Each named attacker is one
-- hit; when several came in one tick they share the drop evenly. A drop
-- nothing named, or a name with no drop, waits up to SIN.HIT_WAIT for
-- its other half (an output may come a tick late), then is dropped.
local function readHits(slot, s, now)
    local hp = S.health ~= nil and S.health(s.e) or nil
    if hp ~= nil and hp < SIN.PAD then
        s.owed = (s.owed or 0) + (SIN.PAD - hp)
        s.owedAt = s.owedAt or now
        pcall(function() s.e:SetHealth(SIN.PAD) end)
    end
    local by = s.hitsBy or {}
    if (s.owed or 0) > 0 and #by > 0 then
        local share = s.owed / #by
        s.owed, s.owedAt, s.hitsBy = 0, nil, {}
        for _, h in ipairs(by) do
            if valid(h.e) then
                sendHit(slot, s, h.e, math.floor(share + 0.5))
            else
                emit("STANDHIT", { { "slot", slot }, { "by", "-" }, { "read", math.floor(share + 0.5) },
                    { "sent", 0 } })
            end
        end
    elseif (s.owed or 0) > 0 and now - s.owedAt > SIN.HIT_WAIT then
        emit("STANDHIT", { { "slot", slot }, { "by", "-" }, { "read", s.owed }, { "sent", 0 } })
        s.owed, s.owedAt = 0, nil
    elseif #by > 0 and now - by[1].t > SIN.HIT_WAIT then
        s.hitsBy = {}
    end
end

local function made(slot, s, e, why)
    s.pending = false
    if not valid(e) then
        emit("STANDIN", { { "what", "failed" }, { "slot", slot } })
        s.goneAt = Time()
        return
    end
    s.e = e
    s.lastSet = nil
    pcall(function() e:SetMaxHealth(SIN.PAD) end)
    pcall(function() e:SetHealth(SIN.PAD) end)
    pcall(DoEntFireByInstanceHandle, e, "DisableCollision", "", 0, nil, nil)
    -- HM-349: DisableCollision doesn't take an NPC out of the player's
    -- movement (the host's player slid 26 units around it), but the game
    -- never blocks a player with what it owns: owned by the host's player,
    -- the stand-in is walked through like air.
    pcall(function()
        local p = Entities:GetLocalPlayer()
        if p ~= nil then
            e:SetOwner(p)
        end
    end)
    s.owed, s.owedAt = 0, nil
    pcall(hookHits, s, e)
    local painted = paint(e, 0)
    neutral(slot, s)
    s.made = (s.made or 0) + 1
    s.nextKept = Time() + SIN.KEPT_EVERY
    s.nextPaint = Time() + SIN.PAINT_EVERY
    local f = sinFeet(slot, s)
    emit("STANDIN", { { "what", why }, { "slot", slot }, { "name", s.name }, { "at", v3(e:GetAbsOrigin()) },
        { "feet", v3(f) }, { "hp", S.health ~= nil and S.health(e) or "-" }, { "painted", painted },
        { "rels", #s.rels } })
end

local function spawn(slot, s, f, why)
    s.pending = true
    local kv = {
        targetname = s.name,
        origin = string.format("%.3f %.3f %.3f", f.x, f.y, f.z),
        angles = "0 0 0",
        rendermode = "10",
    }
    local map = S.mapName()
    local owner = S.owner
    local ok = pcall(SpawnEntityFromTableAsynchronous, "npc_vr_citizen_male", kv, function(e)
        if S.mapName() ~= map or (owner ~= nil and not valid(owner)) or S.sin[slot] ~= s then
            if valid(e) then
                UTIL_Remove(e) -- the map changed, the script restarted or the player left
            end
            return
        end
        local okM, err = pcall(made, slot, s, e, why)
        if not okM then
            s.pending = false
            emit("ERROR", { { "where", "standin" }, { "what", err } })
        end
    end, nil)
    if not ok then
        s.pending = false
        s.goneAt = Time()
    end
end

local function remove(slot, why)
    local s = S.sin[slot]
    if s == nil then
        return
    end
    S.sin[slot] = nil
    if valid(s.e) then
        UTIL_Remove(s.e)
    end
    for _, r in ipairs(s.rels or {}) do
        if valid(r) then
            UTIL_Remove(r)
        end
    end
    emit("STANDIN", { { "what", "removed" }, { "slot", slot }, { "why", why } })
end

-- Stand-ins a stopped copy of this script left behind (a new hlamp_main in
-- the same map): removed once, made again by this copy.
local function sweep()
    for _, pat in ipairs({ S.SIN_PREFIX .. "*", "hlamp_sinrel_*" }) do
        local ok, list = pcall(Entities.FindAllByName, Entities, pat)
        if ok and list ~= nil then
            for _, e in ipairs(list) do
                if valid(e) then
                    UTIL_Remove(e)
                end
            end
        end
    end
    -- HM-320's relationships: the copies carry the map's names, so they are
    -- found by the mark sinRel leaves in their scope.
    local ok, list = pcall(Entities.FindAllByClassname, Entities, "ai_relationship")
    if ok and list ~= nil then
        for _, e in ipairs(list) do
            local okS, mine = pcall(function()
                local sc = e:GetPrivateScriptScope()
                return sc ~= nil and sc.hlampSinRel
            end)
            if valid(e) and okS and mine then
                UTIL_Remove(e)
            end
        end
    end
end

-- Every tick (hlamp_players.lua's think).
S.sinThink = function(now)
    local w = S.world
    local host = w ~= nil and w.role == "host" and w.ready
    if not S.sinSwept then
        S.sinSwept = true
        sweep()
    end
    for slot, _ in pairs(S.sin) do
        if not host or S.slots[slot] == nil then
            remove(slot, host and "left" or "not host")
        end
    end
    if not host then
        unhated()
        return
    end
    hated()
    revertLook(now)
    for slot, _ in pairs(S.slots) do
        local s = S.sin[slot]
        if s == nil then
            s = { name = S.SIN_PREFIX .. tostring(slot), pending = false }
            S.sin[slot] = s
        end
        if s.pending then
            -- waiting for the game to make it
        elseif valid(s.e) then
            local f = sinFeet(slot, s)
            if s.lastSet ~= nil then
                -- How far it moved by itself since we last put it, along the
                -- floor (its own AI). Up and down isn't counted: put above
                -- the floor (a player's feet in the air, a bot's), the game
                -- drops it onto the floor before the next tick (HM-319).
                local at = s.e:GetAbsOrigin()
                local d = Vector(at.x - s.lastSet.x, at.y - s.lastSet.y, 0):Length()
                s.drift = math.max(s.drift or 0, d)
                if d > 4 and now >= (s.nextDrift or 0) then
                    s.nextDrift = now + 1
                    emit("STANDIN", { { "what", "drift" }, { "slot", slot }, { "d", string.format("%.1f", d) },
                        { "from", v3(s.lastSet) }, { "to", v3(at) } })
                end
            end
            if f ~= nil then
                local dodge, near = inReach(f, s.dodging)
                if dodge ~= (s.dodging == true) then
                    s.dodging = dodge
                    emit("STANDIN", { { "what", dodge and "dodge" or "back" }, { "slot", slot },
                        { "near", string.format("%.1f", near) } })
                end
                local at = dodge and Vector(f.x, f.y, f.z - SIN.DODGE_DOWN) or f
                pcall(function() s.e:SetAbsOrigin(at) end)
                s.lastSet = at
            end
            local okH, errH = pcall(readHits, slot, s, now)
            if not okH then
                emit("ERROR", { { "where", "standin hits" }, { "what", errH } })
            end
            if now >= (s.nextPaint or 0) then
                s.nextPaint = now + SIN.PAINT_EVERY
                paint(s.e, 0)
            end
            if now >= (s.nextKept or 0) then
                s.nextKept = now + SIN.KEPT_EVERY
                local at = s.e:GetAbsOrigin()
                emit("STANDIN", { { "what", "kept" }, { "slot", slot }, { "at", v3(at) }, { "feet", v3(f) },
                    { "off", f ~= nil and string.format("%.1f", (at - f):Length()) or "-" },
                    { "drift", string.format("%.1f", s.drift or 0) },
                    { "hp", S.health ~= nil and S.health(s.e) or "-" } })
            end
        else
            if s.e ~= nil then
                -- it was there and is gone: a map trigger's Kill (s139)
                s.e = nil
                s.goneAt = now
                emit("STANDIN", { { "what", "gone" }, { "slot", slot } })
            end
            if s.goneAt == nil or now >= s.goneAt + SIN.AGAIN_AFTER then
                local f = sinFeet(slot, s)
                if f ~= nil then
                    spawn(slot, s, f, (s.made or 0) > 0 and "remade" or "made")
                end
            end
        end
    end
end

-- hlamp_sinchase 0|1 (checks, HM-320): 0 stops the scripted chase
-- (hlamp_npcs.lua) on this game, so only the enemies' own AI goes after
-- the stand-ins; 1 (the default) brings it back. Answers SINCHASE.
-- HM-329: the wakes of S.OWN_AI's "wake" kinds go on either way.
Convars:RegisterCommand("hlamp_sinchase", function(_, on)
    S.sinNoChase = (on == "0")
    emit("SINCHASE", { { "on", S.sinNoChase and 0 or 1 } })
end, "HLA-MP: the scripted chase on or off (checks)", 0)

-- hlamp_sininfo (checks): one STANDINFO line per stand-in (where it is, the
-- player's feet, health, its children's render modes), then SININFO with
-- how many entities named hlamp_sin_* this game has.
Convars:RegisterCommand("hlamp_sininfo", function()
    for slot, s in pairs(S.sin) do
        local e = s.e
        if valid(e) then
            local f = sinFeet(slot, s)
            local at = e:GetAbsOrigin()
            -- Its children by class (the game has no GetRenderMode to read
            -- back: STANDIN's `painted` counts the SetRenderMode calls).
            local modes = {}
            local okK, kids = pcall(function() return e:GetChildren() end)
            for _, c in pairs(okK and kids or {}) do
                local okR, m = pcall(function() return c:GetClassname() end)
                table.insert(modes, tostring(okR and m or "?"))
            end
            emit("STANDINFO", { { "slot", slot }, { "name", s.name }, { "at", v3(at) }, { "feet", v3(f) },
                { "off", f ~= nil and string.format("%.1f", (at - f):Length()) or "-" },
                { "hp", S.health ~= nil and S.health(e) or "-" },
                { "drift", string.format("%.1f", s.drift or 0) },
                { "kids", #modes }, { "classes", #modes > 0 and table.concat(modes, ",") or "-" },
                { "made", s.made or 0 }, { "hits", s.hits or 0 }, { "sent", s.sent or 0 },
                { "owned", (function()
                    local okO, o = pcall(function() return e:GetOwner() end)
                    local p = Entities:GetLocalPlayer()
                    return (okO and o ~= nil and p ~= nil and o == p) and 1 or 0
                end)() } })
        else
            emit("STANDINFO", { { "slot", slot }, { "name", s.name }, { "pending", s.pending and 1 or 0 } })
        end
    end
    local ok, list = pcall(Entities.FindAllByName, Entities, S.SIN_PREFIX .. "*")
    local w = S.world
    local h = S.sinHate
    emit("SININFO", { { "role", w ~= nil and w.role or "-" }, { "named", (ok and list ~= nil) and #list or 0 },
        { "hate", h ~= nil and h.hate or 0 }, { "mirror", h ~= nil and h.mirror or 0 } })
end, "HLA-MP: the stand-ins for other players (checks)", 0)
