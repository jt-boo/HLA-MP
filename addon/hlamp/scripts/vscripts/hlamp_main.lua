-- HLA-MP: the in-game half (Half-Life: Alyx VScript, Lua).
--
-- Started by the desktop app (or hlamp-check) over VConsole once a map has
-- loaded:
--   ent_create logic_script {targetname hlamp_main vscripts hlamp_main}
--
-- Every line this addon prints for the desktop app is tagged:
--   HLAMP <protocol> <TAG> key=value key=value ...
-- <protocol> is HLAMP_PROTOCOL below; the desktop side refuses lines from a
-- protocol it doesn't know. Values never contain spaces or "=" (see clean()).
-- The format is described in addon/README.md.
--
-- What it does:
-- - reports the local player's head and hands as POSE lines, 30 a second by
--   default (HM-12's rate);
-- - draws other players as avatars in numbered slots (a headset, two gloves
--   and a name tag), moved by hlamp_pose and smoothed between updates;
-- - answers hlamp_ping and hlamp_dump for checks, and hlamp_entdump (every
--   entity in the map) for research.
-- - shares the world (protocol 3): lists the shared entities at map load,
--   reports what happens to them and takes world commands by id (the
--   "shared world" section below).

HLAMP_VERSION = "0.9.0"
HLAMP_PROTOCOL = 3

-- Models of an avatar. KCOM used the same ones (docs/research/kcom.md);
-- they are precached below, so they load even in maps that don't use them.
local MODEL_HEAD = "models/props/choreo_office/headset_prop.vmdl"
local MODEL_LEFT = "models/hands/alyx_glove_left.vmdl"
local MODEL_RIGHT = "models/hands/alyx_glove_right.vmdl"

-- Where hidden parts wait: far outside any map's playable space.
local PARK = Vector(16128, 16128, 16128)

-- Slots are numbered 0 to MAX_SLOT (the session allows 16 players).
local MAX_SLOT = 15

-- How the avatars follow pose updates: each frame a part moves part of the
-- way to its newest pose, halving the distance left every SMOOTH_HALF
-- seconds, so it glides between updates (30 a second), settles in about a
-- tenth of a second and never overshoots. A jump longer than SNAP units (a
-- teleport) is taken at once, as is a part's first pose.
local SMOOTH_HALF = 0.02
local SNAP = 256

-- The models precached below finish loading a moment after the script
-- starts: a prop spawned with one in the first frames can print "requested
-- is still pending and is not loaded" (HM-22). So avatars added in the first
-- HOLD seconds (game time) after the script starts wait, and are spawned
-- (and answered) by the think once HOLD has passed.
local HOLD = 1.0

function Precache(context)
    PrecacheModel(MODEL_HEAD, context)
    PrecacheModel(MODEL_LEFT, context)
    PrecacheModel(MODEL_RIGHT, context)
end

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
-- The local player's pose

-- The glove model drawn for a VR controller, if the game made one; else the
-- controller itself.
local function handEntity(controller)
    if not valid(controller) then
        return nil
    end
    local ok, children = pcall(function() return controller:GetChildren() end)
    if ok and children then
        for _, child in ipairs(children) do
            if child:GetClassname() == "hlvr_prop_renderable_glove" then
                return child
            end
        end
    end
    return controller
end

-- Returns head, left, right (transforms; hands nil without VR) and whether
-- VR is on, or nil when there is no player yet. Never errors: a missing VR
-- part only means that part is reported as none.
local function localPose()
    local player = Entities:GetLocalPlayer()
    if not valid(player) then
        return nil
    end
    local okAvatar, avatar = pcall(function() return player:GetHMDAvatar() end)
    if okAvatar and valid(avatar) then
        local head = transformOf(avatar)
        local left, right
        local okL, l = pcall(function() return avatar:GetVRHand(0) end)
        if okL then
            left = transformOf(handEntity(l))
        end
        local okR, r = pcall(function() return avatar:GetVRHand(1) end)
        if okR then
            right = transformOf(handEntity(r))
        end
        if head ~= nil then
            return head, left, right, true
        end
    end
    -- Without VR: the eyes, no hands.
    local okE, eye = pcall(function() return player:EyePosition() end)
    local okA, ang = pcall(function() return player:EyeAngles() end)
    if not okE or eye == nil then
        return nil
    end
    local head = { eye.x, eye.y, eye.z, 0, 0, 0 }
    if okA and ang ~= nil then
        head[4], head[5], head[6] = ang.x, ang.y, ang.z
    end
    return head, nil, nil, false
end

---------------------------------------------------------------------------
-- State. It lives in a global, so a second ent_create (a new script scope)
-- keeps the same avatars; only the newest script's think runs.

HLAMP = HLAMP or {}
local S = HLAMP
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

local function park(e)
    if valid(e) then
        e:SetAbsOrigin(PARK)
    end
end

local function spawnProp(model, name)
    return SpawnEntityFromTableSynchronous("prop_dynamic", {
        origin = "16128 16128 16128",
        targetname = name,
        model = model,
        solid = "0",
        disableshadows = "1",
    })
end

local function removeAvatar(av)
    for _, e in ipairs({ av.head, av.left, av.right, av.tag }) do
        if valid(e) then
            UTIL_Remove(e)
        end
    end
end

-- An avatar's parts: head, left, right; `target` and `current` hold the
-- newest pose and the drawn one ({head=t, left=t|nil, right=t|nil}).
local function addAvatar(slot, name)
    local av = {
        name = name,
        head = spawnProp(MODEL_HEAD, "hlamp_head_" .. slot),
        left = spawnProp(MODEL_LEFT, "hlamp_left_" .. slot),
        right = spawnProp(MODEL_RIGHT, "hlamp_right_" .. slot),
        tag = SpawnEntityFromTableSynchronous("point_worldtext", {
            origin = "16128 16128 16128",
            targetname = "hlamp_tag_" .. slot,
            message = name,
            font_size = "100",
            world_units_per_pixel = "0.05",
            fullbright = "1",
            color = "255 255 255 255",
            justify_horizontal = "1",
            justify_vertical = "1",
            reorient_mode = "1",
            enabled = "1",
        }),
        target = nil,
        current = nil,
    }
    return av
end

local function partsOk(av)
    return valid(av.head) and valid(av.left) and valid(av.right) and valid(av.tag)
end

-- Spawns a slot's avatar (replacing what was there), gives it `target` as
-- its newest pose and answers SLOT added|broken.
local function spawnSlot(slot, name, target)
    if S.slots[slot] ~= nil then
        removeAvatar(S.slots[slot])
        S.slots[slot] = nil
    end
    local av = addAvatar(slot, name)
    av.target = target
    S.slots[slot] = av
    emit("SLOT", {
        { "slot", slot },
        { "state", partsOk(av) and "added" or "broken" },
        { "name", name },
    })
end

-- Spawns the avatars that waited for the hold to end, in slot order.
local function spawnWaiting()
    local slots = {}
    for slot, _ in pairs(S.waiting) do
        table.insert(slots, slot)
    end
    table.sort(slots)
    for _, slot in ipairs(slots) do
        local w = S.waiting[slot]
        S.waiting[slot] = nil
        spawnSlot(slot, w.name, w.target)
    end
end

local function slotNumber(text)
    local n = tonumber(text)
    if n == nil or n ~= math.floor(n) or n < 0 or n > MAX_SLOT then
        return nil
    end
    return n
end

---------------------------------------------------------------------------
-- Moving avatars

local function place(e, t)
    if not valid(e) then
        return
    end
    if t == nil then
        e:SetAbsOrigin(PARK)
        return
    end
    e:SetAbsOrigin(Vector(t[1], t[2], t[3]))
    e:SetAbsAngles(t[4], t[5], t[6])
end

local function draw(av)
    local c = av.current
    if c == nil then
        return
    end
    place(av.head, c.head)
    place(av.left, c.left)
    place(av.right, c.right)
    if valid(av.tag) then
        av.tag:SetAbsOrigin(Vector(c.head[1], c.head[2], c.head[3] + 14))
    end
end

-- Moves `cur` towards `want` by share `k`; returns the new transform.
local function approach(cur, want, k)
    if want == nil then
        return nil
    end
    if cur == nil then
        return { want[1], want[2], want[3], want[4], want[5], want[6] }
    end
    local dx, dy, dz = want[1] - cur[1], want[2] - cur[2], want[3] - cur[3]
    if dx * dx + dy * dy + dz * dz > SNAP * SNAP then
        k = 1
    end
    local out = {}
    for i = 1, 3 do
        out[i] = cur[i] + (want[i] - cur[i]) * k
    end
    for i = 4, 6 do
        out[i] = cur[i] + wrap(want[i] - cur[i]) * k
    end
    return out
end

local function smooth(dt)
    -- Half the remaining distance every SMOOTH_HALF seconds.
    local k = 1 - 0.5 ^ (dt / SMOOTH_HALF)
    for _, av in pairs(S.slots) do
        local t = av.target
        if t ~= nil then
            local c = av.current or {}
            av.current = {
                head = approach(c.head, t.head, k),
                left = approach(c.left, t.left, k),
                right = approach(c.right, t.right, k),
            }
            draw(av)
        end
    end
end

---------------------------------------------------------------------------
-- The think: smoothing every frame, a POSE line at the set rate.

local function reportPose()
    local head, left, right, vr = localPose()
    if head == nil then
        return
    end
    S.seq = S.seq + 1
    emit("POSE", {
        { "seq", S.seq },
        { "vr", vr and 1 or 0 },
        { "head", fmt(head) },
        { "left", fmt(left) },
        { "right", fmt(right) },
    })
end

local function think()
    if S.owner ~= thisEntity then
        return nil -- a newer copy of the script took over
    end
    local now = Time()
    local dt = 0
    if S.lastThink ~= nil then
        dt = now - S.lastThink
    end
    S.lastThink = now
    S.thinks = (S.thinks or 0) + 1
    if S.listPending ~= nil and now >= S.listAfter and S.listWorld ~= nil then
        local role = S.listPending
        S.listPending = nil
        local okL, errL = pcall(S.listWorld, role)
        if not okL then
            emit("ERROR", { { "where", "wlist" }, { "what", errL } })
        end
    end
    if next(S.waiting) ~= nil and now >= S.holdUntil then
        local okW, errW = pcall(spawnWaiting)
        if not okW then
            emit("ERROR", { { "where", "add" }, { "what", errW } })
        end
    end
    local ok, err = pcall(smooth, dt)
    if not ok then
        emit("ERROR", { { "where", "smooth" }, { "what", err } })
    end
    if S.rate > 0 and now >= S.nextPose then
        S.nextPose = now + 1 / S.rate
        local okP, errP = pcall(reportPose)
        if not okP then
            emit("ERROR", { { "where", "pose" }, { "what", errP } })
        end
    end
    if S.worldThink ~= nil then
        local okW2, errW2 = pcall(S.worldThink, now)
        if not okW2 then
            emit("ERROR", { { "where", "world" }, { "what", errW2 } })
        end
    end
    if S.levelThink ~= nil then
        local okL, errL = pcall(S.levelThink, now)
        if not okL then
            emit("ERROR", { { "where", "level" }, { "what", errL } })
        end
    end
    if S.resinThink ~= nil then
        local okR, errR = pcall(S.resinThink, now)
        if not okR then
            emit("ERROR", { { "where", "resin" }, { "what", errR } })
        end
    end
    return 0
end

S.owner = thisEntity
thisEntity:SetContextThink("hlamp_think", think, 0)

---------------------------------------------------------------------------
-- Console commands. Running this script again (a new map, a second
-- ent_create) replaces them: the game prints "RegisterCommand replacing
-- command already registered", which is harmless.

-- hlamp_ping <id>: answers "HLAMP 3 PONG id=<id> map=<map>". The desktop side
-- uses it to check the addon is running and answering.
Convars:RegisterCommand("hlamp_ping", function(_, id)
    emit("PONG", { { "id", id or "" }, { "map", mapName() } })
end, "HLA-MP: answer with a tagged PONG line", 0)

-- hlamp_time: answers "TIME t=<game time> thinks=<n> npc=<where|none>", for
-- checks (HM-46): whether game time and the script's think stand still
-- while a level change holds this game, and where the test enemy made by
-- hlamp_testnpc is.
S.thinks = S.thinks or 0
Convars:RegisterCommand("hlamp_time", function()
    local npc = "none"
    if S.testNpc ~= nil and IsValidEntity(S.testNpc) then
        local p = S.testNpc:GetAbsOrigin()
        npc = string.format("%.2f,%.2f,%.2f", p.x, p.y, p.z)
    end
    emit("TIME", {
        { "t", string.format("%.3f", Time()) },
        { "thinks", S.thinks },
        { "npc", npc },
    })
end, "HLA-MP: say the game time (checks)", 0)

-- hlamp_testnpc <class> <x> <y> <z>: makes an enemy there for a check
-- (HM-46), named hlamp_testnpc, kept as the one hlamp_time reports.
-- Answers TESTNPC ok=<0|1>.
Convars:RegisterCommand("hlamp_testnpc", function(_, class, x, y, z)
    local at = Vector(tonumber(x) or 0, tonumber(y) or 0, tonumber(z) or 0)
    local ok, e = pcall(SpawnEntityFromTableSynchronous, class or "npc_headcrab", {
        origin = at,
        targetname = "hlamp_testnpc",
    })
    if ok and e ~= nil then
        S.testNpc = e
    end
    emit("TESTNPC", { { "ok", (ok and e ~= nil) and 1 or 0 } })
end, "HLA-MP: make a test enemy (checks)", 0)

-- hlamp_rate <n>: POSE lines a second (0 stops them). Answers RATE.
Convars:RegisterCommand("hlamp_rate", function(_, n)
    local r = tonumber(n)
    if r ~= nil and r >= 0 and r <= 90 then
        S.rate = r
        S.nextPose = 0
    end
    emit("RATE", { { "rate", S.rate } })
end, "HLA-MP: set how many POSE lines a second (0 = off)", 0)

-- hlamp_add <slot> <name>: draws another player in a slot (replacing what was
-- there). Answers SLOT slot=<n> state=added|broken|bad name=<name>. In the
-- first HOLD seconds after the script starts the avatar waits (poses sent
-- for it are kept) and is spawned and answered when the hold ends.
Convars:RegisterCommand("hlamp_add", function(_, slotText, name)
    local slot = slotNumber(slotText)
    if slot == nil then
        emit("SLOT", { { "slot", slotText or "" }, { "state", "bad" } })
        return
    end
    name = name or ("player" .. slot)
    if Time() < S.holdUntil then
        if S.slots[slot] ~= nil then
            removeAvatar(S.slots[slot])
            S.slots[slot] = nil
        end
        S.waiting[slot] = { name = name, target = nil }
        return
    end
    S.waiting[slot] = nil
    spawnSlot(slot, name, nil)
end, "HLA-MP: add another player's avatar in a slot", 0)

-- hlamp_remove <slot>: removes a slot's avatar. Answers SLOT slot=<n>
-- state=removed|missing|bad.
Convars:RegisterCommand("hlamp_remove", function(_, slotText)
    local slot = slotNumber(slotText)
    if slot == nil then
        emit("SLOT", { { "slot", slotText or "" }, { "state", "bad" } })
        return
    end
    if S.waiting[slot] ~= nil then
        S.waiting[slot] = nil
        emit("SLOT", { { "slot", slot }, { "state", "removed" } })
        return
    end
    local av = S.slots[slot]
    if av == nil then
        emit("SLOT", { { "slot", slot }, { "state", "missing" } })
        return
    end
    removeAvatar(av)
    S.slots[slot] = nil
    emit("SLOT", { { "slot", slot }, { "state", "removed" } })
end, "HLA-MP: remove another player's avatar", 0)

-- Reads six numbers from args starting at i; returns the transform and the
-- next index, or nil.
local function readTransform(args, i)
    local t = {}
    for j = 0, 5 do
        local v = tonumber(args[i + j])
        if v == nil then
            return nil, i
        end
        t[j + 1] = v
    end
    return t, i + 6
end

-- A hand is six numbers, or "-" for no hand (no VR).
local function readHand(args, i)
    if args[i] == "-" then
        return nil, i + 1, true
    end
    local t, nexti = readTransform(args, i)
    return t, nexti, t ~= nil
end

-- hlamp_pose <slot> <head: x y z pitch yaw roll> <left: 6 numbers or ->
--            <right: 6 numbers or -> [<slot> ... more players]
-- Sets the newest pose of one or more slots; the avatars glide there. Silent
-- when all is well; a broken group prints POSE_BAD and the rest of the
-- command is skipped. A slot with no avatar is ignored.
Convars:RegisterCommand("hlamp_pose", function(_, ...)
    local args = { ... }
    local i = 1
    while i <= #args do
        local slot = slotNumber(args[i])
        local head, left, right, ok
        if slot ~= nil then
            head, i = readTransform(args, i + 1)
            if head ~= nil then
                left, i, ok = readHand(args, i)
                if ok then
                    right, i, ok = readHand(args, i)
                end
            end
        end
        if slot == nil or head == nil or not ok then
            emit("POSE_BAD", { { "at", i }, { "args", #args } })
            return
        end
        local av = S.slots[slot] or S.waiting[slot]
        if av ~= nil then
            av.target = { head = head, left = left, right = right }
        end
    end
end, "HLA-MP: set other players' poses", 0)

-- hlamp_dump: prints one AVATAR line per slot with where its parts are drawn
-- now, then DUMP count=<n>.
Convars:RegisterCommand("hlamp_dump", function()
    local count = 0
    local slots = {}
    for slot, _ in pairs(S.slots) do
        table.insert(slots, slot)
    end
    table.sort(slots)
    for _, slot in ipairs(slots) do
        local av = S.slots[slot]
        local c = av.current
        local head, left, right = nil, nil, nil
        if c ~= nil then
            head = transformOf(av.head)
            if c.left ~= nil then
                left = transformOf(av.left)
            end
            if c.right ~= nil then
                right = transformOf(av.right)
            end
        end
        emit("AVATAR", {
            { "slot", slot },
            { "name", av.name },
            { "ok", partsOk(av) and 1 or 0 },
            { "head", fmt(head) },
            { "left", fmt(left) },
            { "right", fmt(right) },
        })
        count = count + 1
    end
    emit("DUMP", { { "count", count } })
end, "HLA-MP: print where every avatar is", 0)

-- hlamp_entdump: a developer command (HM-26). Prints one ENT line for every
-- entity the script can see, in entity index order, then ENTDONE
-- count=<n>. Used to find entity ids every game agrees on
-- (docs/research/chapter.md).
local function vec3(v)
    if v == nil then
        return "none"
    end
    return string.format("%.2f,%.2f,%.2f", v.x, v.y, v.z)
end

local function call(e, method)
    local f = e[method]
    if f == nil then
        return nil
    end
    local ok, value = pcall(f, e)
    if ok then
        return value
    end
    return nil
end

Convars:RegisterCommand("hlamp_entdump", function()
    -- `n` is the entity's place in the game's own walk (Entities:Next),
    -- kept because it can differ from index order.
    local all = {}
    local walk = {}
    local e = Entities:First()
    while e ~= nil do
        table.insert(all, e)
        walk[e] = #all
        e = Entities:Next(e)
    end
    table.sort(all, function(a, b)
        return a:GetEntityIndex() < b:GetEntityIndex()
    end)
    for _, ent in ipairs(all) do
        local a = call(ent, "GetAngles")
        local parent = call(ent, "GetMoveParent")
        local name = call(ent, "GetName")
        local model = call(ent, "GetModelName")
        emit("ENT", {
            { "i", ent:GetEntityIndex() },
            { "n", walk[ent] },
            { "class", call(ent, "GetClassname") or "?" },
            { "name", (name ~= nil and name ~= "") and name or "-", 128 },
            { "model", (model ~= nil and model ~= "") and model or "-", 160 },
            { "origin", vec3(call(ent, "GetOrigin")) },
            { "angles", a and string.format("%.2f,%.2f,%.2f", a.x, a.y, a.z) or "none" },
            { "parent", parent and parent:GetEntityIndex() or "-" },
            { "sg", call(ent, "GetSpawnGroupHandle") or "-" },
        })
    end
    emit("ENTDONE", { { "count", #all }, { "map", mapName() }, { "time", string.format("%.2f", Time()) } })
end, "HLA-MP: print every entity (index, class, name, model, origin, angles, parent)", 0)

---------------------------------------------------------------------------
-- Modules (P-5). Code moved out of this file runs from its own file,
-- included into this script's scope at the point it used to be, every time
-- hlamp_main starts (docs/research/lua-modules.md): a module sees HLAMP and
-- thisEntity, but not this file's locals, so the helpers it uses are handed
-- across through S. Fields of S, not locals: this chunk is near Lua's limit
-- of 200 locals.
---------------------------------------------------------------------------

S.emit = emit
S.valid = valid
S.mapName = mapName
S.fmt = fmt
S.transformOf = transformOf
S.wrap = wrap
S.vec3 = vec3

S.SCOPE = getfenv(1)

-- Loads module `name` (scripts/vscripts/<name>.lua) into this script's
-- scope. A module that fails to load is reported as
-- ERROR where=module name=<name> what=<why>; the game's own lines above it
-- name the file and line.
S.include = function(name)
    local ok, res = pcall(DoIncludeScript, name, S.SCOPE)
    if not ok or res ~= true then
        emit("ERROR", { { "where", "module" }, { "name", name },
            { "what", ok and "not found" or tostring(res) } })
    end
end

-- The shared world: shared classes, map keys, ids and the listing (HM-29).
S.include("hlamp_world")

-- Doors, buttons and triggers (HM-30).
S.include("hlamp_doors")

-- Puzzles and the per-entity commands (HM-33, HM-92).
S.include("hlamp_mechanisms")

-- The desync repair (HM-40).
S.include("hlamp_repair")

-- Who caused it (HM-41).
S.include("hlamp_cause")

-- Physics props (HM-31).
S.include("hlamp_props")

-- Enemies, what they carry and grenades (HM-32, HM-113).
S.include("hlamp_npcs")

-- Story cues and the world's look each tick (HM-51).
S.include("hlamp_story")

-- Level changes, checkpoints and respawn (HM-34).
S.include("hlamp_levels")

-- Resin and weapons found in the world (HM-43, HM-91).
S.include("hlamp_items")

emit("HELLO", { { "version", HLAMP_VERSION }, { "map", mapName() } })
