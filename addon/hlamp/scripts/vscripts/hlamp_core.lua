-- HLA-MP: the core, a module of hlamp_main.lua (P-5).
--
-- What it holds: the helpers every other file uses (clean, emit for the
-- tagged HLAMP lines, mapName, wrap, fmt, valid, transformOf) and the
-- state in HLAMP (S): the avatar slots, the POSE rate and counter, the
-- hold after the script starts (HOLD) and the world listing's wait.
-- hlamp_main.lua loads it first, before anything else uses S.
--
-- hlamp_main.lua loads it with DoIncludeScript into its own scope, every
-- time hlamp_main starts (docs/research/lua-modules.md), so it sees the
-- same HLAMP table. It can't see the other files' locals, and it comes
-- first, so it takes nothing from S; the helpers the later files use are
-- handed over at its end.

local S = HLAMP

-- The models hlamp_main.lua precaches finish loading a moment after the
-- script starts: a prop spawned with one in the first frames can print
-- "requested is still pending and is not loaded" (HM-22). So avatars added in the first
-- HOLD seconds (game time) after the script starts wait, and are spawned
-- (and answered) by the think once HOLD has passed.
local HOLD = 1.0

-- Makes a value safe for a tagged line: no spaces, no "=", no line breaks,
-- at most `max` characters (64 unless given).
local function clean(value, max)
    max = max or 64
    local s = tostring(value)
    s = string.gsub(s, "[%s=]", "_")
    if #s > max then
        s = string.sub(s, 1, max)
    end
    if s == "" then
        s = "_"
    end
    return s
end

-- Prints one tagged line. `fields` is a list of {key, value} pairs, so the
-- order is fixed.
local function emit(tag, fields)
    local parts = { "HLAMP", tostring(HLAMP_PROTOCOL), tag }
    for _, kv in ipairs(fields or {}) do
        table.insert(parts, kv[1] .. "=" .. clean(kv[2], kv[3]))
    end
    print(table.concat(parts, " "))
end

local function mapName()
    local ok, name = pcall(GetMapName)
    if ok and name then
        return name
    end
    return "unknown"
end

-- An angle in (-180, 180].
local function wrap(a)
    a = a % 360
    if a > 180 then
        a = a - 360
    end
    return a
end

-- A transform is {x, y, z, pitch, yaw, roll}; written as six numbers with
-- two decimals, joined with commas.
local function fmt(t)
    if t == nil then
        return "none"
    end
    return string.format("%.2f,%.2f,%.2f,%.2f,%.2f,%.2f",
        t[1], t[2], t[3], wrap(t[4]), wrap(t[5]), wrap(t[6]))
end

local function valid(e)
    return e ~= nil and IsValidEntity(e)
end

-- The transform of an entity, or nil.
local function transformOf(e)
    if not valid(e) then
        return nil
    end
    local p = e:GetAbsOrigin()
    local a = e:GetAnglesAsVector()
    return { p.x, p.y, p.z, a.x, a.y, a.z }
end

-- HM-268: models load first. An entity made with a model (or of a class)
-- this map hasn't loaded sets a model the game doesn't hold: the game logs
-- "SetModel to nonresident asset", writes a crash file and can close
-- (a soldier in a2_pistol, docs/research/enemies.md). So:
-- resident(class, model) is true when an entity of `class` is in the map
-- and, if `model` is given, one with that model: then what it needs is
-- loaded.
local function resident(class, model)
    local okC, c = pcall(Entities.FindByClassname, Entities, nil, class)
    if not okC or c == nil then
        return false
    end
    if model == nil or model == "" then
        return true
    end
    local okM, m = pcall(Entities.FindByModel, Entities, nil, model)
    return okM and m ~= nil
end

-- spawnReady(class, kv, done) makes an entity as
-- SpawnEntityFromTableSynchronous would, and calls done(e) with it (or
-- nil). When resident(class, kv.model), it is made now: done runs before
-- it returns, and it returns the entity. Otherwise it is made through
-- SpawnEntityFromTableAsynchronous, which loads what it needs first (a
-- fraction of a second, probes s86 and s87): it returns nil, and done runs
-- when the entity is made. One made after the map changed or the script
-- stopped is removed, and done isn't called.
local function spawnReady(class, kv, done)
    if resident(class, kv.model) then
        local ok, e = pcall(SpawnEntityFromTableSynchronous, class, kv)
        e = (ok and valid(e)) and e or nil
        if done ~= nil then
            done(e)
        end
        return e
    end
    local map = mapName()
    local owner = S.owner
    S.asyncSpawns = (S.asyncSpawns or 0) + 1
    local ok = pcall(SpawnEntityFromTableAsynchronous, class, kv, function(e)
        if not valid(e) then
            e = nil
        end
        if mapName() ~= map or (owner ~= nil and not valid(owner)) then
            if e ~= nil then
                UTIL_Remove(e)
            end
            return
        end
        if done ~= nil then
            local okD, err = pcall(done, e)
            if not okD then
                emit("ERROR", { { "where", "spawn" }, { "what", err } })
            end
        end
    end, nil)
    if not ok and done ~= nil then
        done(nil)
    end
    return nil
end

---------------------------------------------------------------------------
-- State. It lives in HLAMP, a global of this script's scope: every module
-- included into the scope shares it, and a second ent_create (a new
-- scope) or a new map starts with an empty HLAMP
-- (docs/research/lua-modules.md). Only the newest script's think runs.

S.slots = S.slots or {}       -- slot number -> avatar
S.rate = S.rate or 30         -- POSE lines a second, 0 = off
S.seq = S.seq or 0            -- POSE line counter
S.nextPose = 0
S.lastThink = nil
S.waiting = S.waiting or {}   -- slot -> {name, target}: added during the hold
S.holdUntil = Time() + HOLD
S.listAfter = Time() + 1.0    -- HM-57: hlamp_wlist waits until then
S.listPending = nil           -- the role hlamp_wlist asked for, waiting
S.downAt = nil                -- HM-34: when DOWN was last said
S.atLevel = nil               -- HM-34: the level change our player stands in
S.nextLevelLook = 0

-- Avatars whose props are gone (the map changed) are forgotten.
for slot, av in pairs(S.slots) do
    if not (valid(av.head) and valid(av.left) and valid(av.right) and valid(av.tag)) then
        for _, e in ipairs({ av.head, av.left, av.right, av.lglove, av.rglove, av.gun, av.tag }) do
            if valid(e) then
                UTIL_Remove(e)
            end
        end
        S.slots[slot] = nil
    end
end

S.emit = emit
S.valid = valid
S.mapName = mapName
S.fmt = fmt
S.transformOf = transformOf
S.wrap = wrap
S.resident = resident
S.spawnReady = spawnReady
