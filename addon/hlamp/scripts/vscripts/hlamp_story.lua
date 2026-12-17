-- HLA-MP: story cues, a module of hlamp_main.lua (P-5).
--
-- What it holds: story cues (HM-51: a scene, sound or other cue that only
-- the host's map logic starts plays in every game), with their console
-- commands (hlamp_wcue, hlamp_wact), and the shared world's look each tick
-- (pollWorld, scanWorld, worldThink), which came after the cues in
-- hlamp_main.lua. The cue data itself is hlamp_storycues.lua, loaded with
-- require; hlamp_cues.lua is a research probe, not this.
--
-- hlamp_main.lua loads it near its end with DoIncludeScript into its own
-- scope, every time hlamp_main starts (docs/research/lua-modules.md), so it
-- sees the same HLAMP table. It can't see hlamp_main.lua's locals: the
-- helpers it uses come through S, below.

local S = HLAMP
local emit = S.emit
local valid = S.valid
local has = S.has
local hookOut = S.hookOut
local WF_REMOVED = S.WF_REMOVED
local WF_BROKEN = S.WF_BROKEN
local POLL = S.POLL
local SCAN = S.SCAN
local PROP_FAST = S.PROP_FAST
local PRESS_MERGE = S.PRESS_MERGE
local W = S.W
local health = S.health
local listable = S.listable
local mapName = S.mapName
local prefixed = S.prefixed

---------------------------------------------------------------------------
-- Story cues (HM-51; docs/systems/shared-world.md, "Story cues";
-- docs/research/chapter.md, "Story cues").
--
-- A client's game doesn't run the story (rule 4), so a scene, sound, music
-- cue, radio line, fade, moving part or teleport that only the host's logic
-- starts would play in the host's game only (HM-355: and a background
-- event: an animated prop's sequence or look, a particle, a spark, a wired
-- light, a func_brush, a shake; docs/research/background-events.md),
-- and one a client's own map logic starts (its trigger fired at load
-- before rule 4 turned it off)
-- would play there by itself. hlamp_storycues.lua (tools/storycues.py)
-- lists, by map, every output wired to such an entity ("source output
-- target input param delay times kind").
--
-- Host: every source's output is hooked; when it fires, WCUE id=<target>
-- in=<input> p=<param> d=<delay ms> k=<once|music|state> goes to the app,
-- which counts it in the target's state. A scene is reported from its own
-- OnStart and OnCanceled instead (whatever started it, even before the
-- addon did), and a load-time wiring (logic_auto) whose delay is still to
-- come when the map is listed is reported then.
--
-- Client: every listed cue target is renamed (name .. CUE_SUFFIX) when the
-- map is listed, so its own logic, even an input already queued, misses it;
-- hlamp_wcue <id> <input> <param> <delay ms> plays the host's cue on it
-- (WCUEPLAY). Hints and the player's own sounds stay per player: they are
-- not in the table.

S.CUE_SUFFIX = "_hlampcue"
S.CUE_RETRY = 2.0 -- seconds between looks for sources not found yet (host)
-- Sources that are each player's own in every game (a client's runs for its
-- own player and is never the host's to decide): a cue they start in a
-- client's game plays there too (WCUEOWN), as before HM-51 (the radio's
-- line when this player first uses a health station, runs out of ammo...).
-- HM-355: a hand pose too (a lever or horn a player's hand works; the
-- host's game never sees a client's hand there).
S.CUE_OWN = { "item_healthcharger", "trigger_detect_bullet_fire", "trigger_player_out_of_ammo",
    "trigger_xen_flora_intercept", "trigger_resource_analyzer", "item_hlvr_", "prop_handpose" }

-- This map's wiring, parsed once a map: {lines = {...}, targets = {name = true}}.
function S.cueWiring()
    local map = mapName()
    if S.cueMap == map and S.cueData ~= nil then
        return S.cueData
    end
    local data = { lines = {}, targets = {} }
    local ok, all = pcall(require, "hlamp_storycues")
    local text = ok and type(all) == "table" and all[map] or nil
    if not ok then
        emit("ERROR", { { "where", "cues" }, { "what", all } })
    end
    for line in string.gmatch(text or "", "[^\r\n]+") do
        local src, out, target, input, param, delay, times, kind =
            string.match(line, "^(%S+) (%S+) (%S+) (%S+) (%S+) (%S+) (%S+) (%S+)$")
        if src ~= nil then
            table.insert(data.lines, {
                src = src, out = out, target = target, input = input, param = param,
                delay = tonumber(delay) or 0, times = tonumber(times) or -1, kind = kind,
            })
            data.targets[target] = kind
        end
    end
    S.cueMap = map
    S.cueData = data
    return data
end

-- A cue entity's name as the map gave it (a client's has CUE_SUFFIX).
function S.cueBase(name)
    if name ~= nil and #name > #S.CUE_SUFFIX
        and string.sub(name, -#S.CUE_SUFFIX) == S.CUE_SUFFIX then
        return string.sub(name, 1, #name - #S.CUE_SUFFIX)
    end
    return name
end

-- Whether e is a story cue of this map (listed and shared whatever its class).
function S.isCue(e)
    local ok, name = pcall(function() return e:GetName() end)
    if not ok or name == nil or name == "" then
        return false
    end
    return S.cueWiring().targets[S.cueBase(name)] ~= nil
end

-- once, music or state: what a late joiner does with it (hlamp_net::cues).
-- HM-355: a light, a brush and a mover's last input leave it set; an
-- animated prop's or a particle's too, but for what plays once and ends (a
-- sequence, a fade, one spark) and a shake.
function S.cueKind(kind, input)
    if kind == "mover" or kind == "teleport" or kind == "light" or kind == "brush" then
        return "state"
    end
    if kind == "shake" then
        return input == "StopShake" and "state" or "once"
    end
    if kind == "anim" then
        return (input == "SetAnimation" or input == "Start" or input == "SetPlaybackRate") and "once" or "state"
    end
    if kind == "particle" then
        return input == "SparkOnce" and "once" or "state"
    end
    if input == "StopSound" or input == "Cancel" or input == "Pause" or input == "Resume"
        or input == "ToggleSound" then
        return "state"
    end
    if kind == "music" then
        return "music"
    end
    return "once"
end

-- The param as the game takes it (the table and WCUE have it percent-encoded).
function S.cueParam(p)
    if p == nil or p == "-" then
        return ""
    end
    return (string.gsub(p, "%%(%x%x)", function(h) return string.char(tonumber(h, 16)) end))
end

-- Host: a cue on entity id begins in `delay` seconds.
function S.cueReport(w, id, input, param, delay, kind)
    if w.role ~= "host" or id == nil then
        return
    end
    w.cueN[id] = (w.cueN[id] or 0) + 1
    emit("WCUE", { { "id", id }, { "in", input }, { "p", param, 200 },
        { "d", math.floor((delay or 0) * 1000 + 0.5) }, { "k", S.cueKind(kind, input) } })
end

-- The listed entities a wiring's target name stands for (ids).
function S.cueIds(w, name)
    local list = {}
    for id, n in pairs(w.nameOf) do
        if S.cueBase(n) == name and not w.gone[id] then
            table.insert(list, id)
        end
    end
    return list
end

-- The entities a wiring's source stands for: by name, or `class@x,y,z`.
function S.cueSources(src)
    local list = {}
    local class, x, y, z = string.match(src, "^([%w_]+)@(%-?%d+),(%-?%d+),(%-?%d+)$")
    if class ~= nil then
        local e = Entities:FindByClassnameNearest(class, Vector(tonumber(x), tonumber(y), tonumber(z)), 8)
        if e ~= nil then
            table.insert(list, e)
        end
        return list
    end
    local e = Entities:FindByName(nil, src)
    while e ~= nil do
        table.insert(list, e)
        e = Entities:FindByName(e, src)
    end
    return list
end

-- Host: hooks one wiring on its sources; false when none is there yet.
function S.cueHook(w, li, line)
    local found = S.cueSources(line.src)
    if #found == 0 then
        return false
    end
    for _, src in ipairs(found) do
        local fired = 0
        hookOut(w, src, line.out, function()
            fired = fired + 1
            if line.times > 0 and fired > line.times then
                return -- the connection is used up: the game sends nothing
            end
            for _, id in ipairs(S.cueIds(w, line.target)) do
                S.cueReport(w, id, line.input, line.param, line.delay, line.kind)
            end
        end)
        w.cueHooks = w.cueHooks + 1
    end
    return true
end

-- Client: a wiring whose source is our player's own plays here too.
function S.cueHookOwn(w, line)
    for _, src in ipairs(S.cueSources(line.src)) do
        -- HM-91: a found weapon's pickup is the host's story, not ours.
        if prefixed(src:GetClassname(), S.CUE_OWN) and S.WEAPON[src:GetClassname()] == nil then
            hookOut(w, src, line.out, function()
                for _, id in ipairs(S.cueIds(w, line.target)) do
                    local e = w.byId[id]
                    if valid(e) then
                        pcall(DoEntFireByInstanceHandle, e, line.input, S.cueParam(line.param), line.delay, nil, nil)
                        emit("WCUEOWN", { { "id", id }, { "in", line.input } })
                    end
                end
            end)
            w.cueHooks = w.cueHooks + 1
        end
    end
end

-- At ready: hooks this map's cues (host) and counts them.
function S.setupCues(w)
    local data = S.cueWiring()
    w.cueN = {}
    w.cueHooks = 0
    w.cueMissing = {}
    w.cueNext = 0
    local targets = 0
    for id, n in pairs(w.nameOf) do
        if data.targets[S.cueBase(n)] ~= nil then
            targets = targets + 1
        end
    end
    -- Scenes: every start is told (WSCENE, for the checks); the host's
    -- are reported from the scene's own outputs, whatever starts them.
    for id, n in pairs(w.nameOf) do
        if data.targets[S.cueBase(n)] == "scene" then
            local e = w.byId[id]
            hookOut(w, e, "OnStart", function()
                emit("WSCENE", { { "id", id }, { "t", string.format("%.2f", Time()) } })
                S.cueReport(w, id, "Start", "-", 0, "scene")
            end)
            hookOut(w, e, "OnCanceled", function() S.cueReport(w, id, "Cancel", "-", 0, "scene") end)
            w.cueHooks = w.cueHooks + 2
        end
    end
    if w.role == "client" then
        for _, line in ipairs(data.lines) do
            if line.src ~= "load" then
                S.cueHookOwn(w, line)
            end
        end
    end
    if w.role == "host" then
        local now = Time()
        for li, line in ipairs(data.lines) do
            if line.kind == "scene" and (line.input == "Start" or line.input == "Cancel") then
                -- reported from the scene's own outputs
            elseif line.src == "load" then
                -- Fired at map load in every game; one still to come is the
                -- host's to report (a client's own misses its renamed target).
                if line.delay > now + 0.05 then
                    for _, id in ipairs(S.cueIds(w, line.target)) do
                        S.cueReport(w, id, line.input, line.param, line.delay - now, line.kind)
                    end
                end
            elseif not S.cueHook(w, li, line) then
                w.cueMissing[li] = line
            end
        end
    end
    local missing = 0
    for _ in pairs(w.cueMissing) do
        missing = missing + 1
    end
    emit("WCUES", { { "wirings", #data.lines }, { "targets", targets }, { "hooks", w.cueHooks },
        { "missing", missing }, { "renamed", w.cueRenamed or 0 } })
end

-- Host, every CUE_RETRY: hooks wirings whose source wasn't there (a
-- template's, made later).
function S.cueThink(w, now)
    if w.role ~= "host" or w.cueMissing == nil or now < w.cueNext then
        return
    end
    w.cueNext = now + S.CUE_RETRY
    for li, line in pairs(w.cueMissing) do
        if S.cueHook(w, li, line) then
            w.cueMissing[li] = nil
        end
    end
end

-- Client, when the map is listed: renames its cue targets so its own logic
-- can't start them (an input queued for the old name misses too).
function S.cueStrip(w)
    local renamed = 0
    for _, e in pairs(w.byN) do
        if valid(e) and S.isCue(e) then
            local name = e:GetName()
            if S.cueBase(name) == name then
                e:SetEntityName(name .. S.CUE_SUFFIX)
            end
            renamed = renamed + 1
        end
    end
    w.cueRenamed = renamed
    return renamed
end

-- hlamp_wcue <id> <input> <param> <delay ms>: a client's game plays the
-- host's cue on its own entity. Answers WCUEPLAY id= in= d= ok=.
Convars:RegisterCommand("hlamp_wcue", function(_, idText, input, param, delayText)
    local w = W()
    local id = tonumber(idText)
    local e = id and w.byId[id]
    local d = (tonumber(delayText) or 0) / 1000
    if not valid(e) or input == nil then
        emit("WCUEPLAY", { { "id", idText }, { "in", input }, { "ok", 0 } })
        return
    end
    pcall(DoEntFireByInstanceHandle, e, input, S.cueParam(param), d, nil, nil)
    if w.cueN ~= nil then
        w.cueN[id] = (w.cueN[id] or 0) + 1
    end
    emit("WCUEPLAY", { { "id", id }, { "in", input }, { "d", math.floor(d * 1000 + 0.5) }, { "ok", 1 } })
end, "HLA-MP: play the host's story cue", 0)

-- hlamp_wact <input> <param> <delay-ms> (HM-110): the host's game fired a
-- trigger for our player, and one of its outputs is aimed at !activator
-- (S.fireFor): it is applied to our player, as the trigger would have in
-- single player. The param is percent-encoded, "-" for none. Kill is never
-- applied. Answers WACTED in= ok=.
-- HM-366: input S.TELEPORT_ACT (HLAMP_Teleport) fires Teleport on our own
-- copy of the point_teleport named by param, whose !player is our player:
-- a zombie clip moves the player who walked into it, in that player's game.
Convars:RegisterCommand("hlamp_wact", function(_, input, param, delayText)
    local p = Entities:GetLocalPlayer()
    if not valid(p) or input == nil or S.ACT_NEVER[string.lower(input)] then
        emit("WACTED", { { "in", input or "-" }, { "ok", 0 } })
        return
    end
    local d = (tonumber(delayText) or 0) / 1000
    local ok
    if input == S.TELEPORT_ACT then
        local name = S.cueParam(param)
        local okF, list = pcall(Entities.FindAllByName, Entities, name or "")
        ok = false
        for _, t in ipairs((okF and list) or {}) do
            ok = pcall(DoEntFireByInstanceHandle, t, "Teleport", "", d, p, p) or ok
        end
    else
        ok = pcall(DoEntFireByInstanceHandle, p, input, S.cueParam(param), d, p, p)
    end
    emit("WACTED", { { "in", input }, { "p", param or "-", 200 }, { "ok", ok and 1 or 0 } })
end, "HLA-MP: apply a trigger's output to our player", 0)

-- One look at the listed entities: gone and health (props: propsLook).
local function pollWorld(w)
    for id, e in pairs(w.byId) do
        local k = w.known[id] or { flags = 0 }
        if not valid(e) then
            w.byId[id] = nil
            if not w.gone[id] and not w.stripped[id]
                and not has(k.flags, WF_REMOVED) and not has(k.flags, WF_BROKEN) then
                w.gone[id] = true
                if w.role == "host" and w.nadeId ~= nil then
                    S.nadeGone(w, id, e) -- HM-113: a grenade exploded
                end
                w.known[id] = { flags = k.flags + WF_REMOVED, hp = k.hp }
                local wp = w.weapon and w.weapon[id]
                if wp ~= nil and wp.given == nil and not S.weaponTaken(w, id) then
                    -- HM-111: a found weapon gone with no sign of a pickup
                    -- (yet): S.weaponWaits decides.
                    w.weaponWait = w.weaponWait or {}
                    w.weaponWait[id] = Time()
                elseif w.role == "client" and S.ownNadeWent ~= nil and S.ownNadeWent(w, id) then
                    -- HM-339: our player's grenade exploded: its blast is
                    -- asked for (WBLAST), no removal; the host's game
                    -- removes its own as an exploded grenade.
                    w.known[id] = { flags = k.flags + WF_REMOVED + WF_BROKEN, hp = k.hp }
                else
                    local byP = S.causedBy(id) or (wp ~= nil and S.weaponTaken(w, id))
                    emit("WGONE", { { "id", id }, { "by", byP and "player" or "world" } })
                    if byP and S.resinGone ~= nil then
                        S.resinGone(w, id) -- HM-43: stored in our backpack?
                    end
                    if byP then
                        S.weaponMine(w, id) -- HM-91: our player picked it up
                    end
                end
            end
        else
            if w.weapon ~= nil and w.weapon[id] ~= nil then
                S.weaponLook(w, id) -- HM-111
            end
            local d = w.door[id]
            if d ~= nil then
                S.doorLook(w, id, e, d)
            end
            local tr = w.touch[id]
            if tr ~= nil and not has(k.flags, WF_REMOVED) then
                S.touchLook(w, id, e, tr)
            end
            local pz = w.puz and w.puz[id]
            if pz ~= nil then
                S.puzzleLook(w, id, e, pz) -- HM-33
            end
            local hp = health(e)
            -- A client's copy of an enemy reports hits as WHIT (HM-32), and
            -- so does its padded barnacle (HM-353, hlamp_barnacles.lua).
            if hp ~= w.hp[id] and not (w.role == "client"
                and (w.npc[id] ~= nil or w.classOf[id] == "npc_barnacle")) then
                w.hp[id] = hp
                if hp ~= nil and hp ~= k.hp then
                    emit("WHP", { { "id", id }, { "hp", hp },
                        { "by", S.causedBy(id) and "player" or "world" } })
                end
            end
        end
    end
    if w.weaponWait ~= nil then
        S.weaponWaits(w) -- HM-111
    end
end

-- The host looks for shared entities made after the map loaded.
local function scanWorld(w)
    local e = Entities:First()
    while e ~= nil do
        if not w.seen[e] then
            w.seen[e] = true
            -- HM-43: resin our player just took out of the backpack is
            -- theirs, not a new find for everyone.
            -- HM-97: clothing a template's citizen (or enemy) wears is part
            -- of its look (WLOOK), not a shared spawn: shared, each client
            -- made it standing alone where the citizen was made. HM-114:
            -- listable leaves it out (S.worn), as it does at the listing.
            if listable(e) and S.enemyItem(e) then
                -- HM-113: carried by an enemy (or part of an item): shared
                -- only once it is let go (S.nadeTick)
                w.held = w.held or {}
                w.held[e] = S.holderOf(e) or false
            elseif listable(e) and not (S.resinFromBackpack ~= nil and S.resinFromBackpack(e)) then
                S.spawnReport(w, e)
                S.nadeLetGo(w, e, nil, Time()) -- HM-113: a grenade first seen loose
            end
        end
        e = Entities:Next(e)
    end
end

local function worldThink(now)
    local w = S.world
    if w == nil or not w.ready then
        return
    end
    if now >= w.nextPoll then
        w.nextPoll = now + POLL
        pollWorld(w)
    end
    if S.npcLook ~= nil and now >= w.nextNpc then
        w.nextNpc = now + S.NPC_POLL
        local ok, err = pcall(S.npcLook, w, now)
        if not ok then
            emit("ERROR", { { "where", "npcLook" }, { "what", err } })
        end
    end
    if S.thrownTick ~= nil and w.role == "client" then
        local ok, err = pcall(S.thrownTick, w, now) -- HM-56: every frame
        if not ok then
            emit("ERROR", { { "where", "thrown" }, { "what", err } })
        end
    end
    if w.prop ~= nil and S.propsLook ~= nil and now >= w.nextProps then
        w.nextProps = now + PROP_FAST
        S.propsLook(w, now)
    end
    for id, due in pairs(w.breakWait) do
        if now >= due then
            w.breakWait[id] = nil
            local e = w.byId[id]
            if valid(e) then
                UTIL_Remove(e) -- it didn't break: gone all the same
            end
        end
    end
    if w.role == "host" and now >= w.nextScan then
        w.nextScan = now + SCAN
        scanWorld(w)
    end
    if w.cueMissing ~= nil then
        local ok, err = pcall(S.cueThink, w, now) -- HM-51
        if not ok then
            emit("ERROR", { { "where", "cueThink" }, { "what", err } })
        end
    end
    if w.heldTeleports ~= nil and S.heldThink ~= nil then
        pcall(S.heldThink, w, now) -- HM-366: held teleports get their names back
    end
    for id, wait in pairs(w.pressWait) do
        if now >= wait.due then
            w.pressWait[id] = nil
            local e = w.byId[id]
            local last = w.lastPress[id]
            if last ~= nil and last >= wait.asked - PRESS_MERGE then
                emit("WPRESS", { { "id", id }, { "ok", 0 }, { "why", "same_press" } })
            elseif valid(e) then
                S.fireFor(w, e, wait.out, wait.slot) -- HM-110: its stand-in the activator
                emit("WPRESS", { { "id", id }, { "ok", 1 } })
            end
        end
    end
    for id, wait in pairs(w.touchWait) do
        if now > wait.untilT then
            -- No answer to TouchTest: the host's trigger is disabled.
            w.touchWait[id] = nil
            emit("WTOUCH", { { "id", id }, { "out", wait.out }, { "ok", 0 }, { "why", "disabled" } })
        end
    end
end
S.worldThink = worldThink
