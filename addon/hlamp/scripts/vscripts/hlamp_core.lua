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
        for _, e in ipairs({ av.head, av.left, av.right, av.tag }) do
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
