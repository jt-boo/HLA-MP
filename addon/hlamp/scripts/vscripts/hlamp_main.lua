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

HLAMP_VERSION = "0.4.0"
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
-- The shared world (protocol 3, HM-29). The rules are in
-- docs/projects/P-1.md ("Replication rules"); the lines and commands are in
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

-- Classes HLA-MP shares (by prefix): props, doors, buttons, breakables,
-- triggers and logic, NPCs and their makers, items, puzzle entities. Only
-- these are listed and matched (fewer entries, fewer ties).
local SHARED = {
    "prop_physics", "prop_door_rotating", "prop_dynamic", "prop_ragdoll",
    "prop_animinteractable", "prop_hlvr_", "func_door", "func_button",
    "func_physical_button", "func_physbox", "func_breakable",
    "func_shatterglass", "func_tracktrain", "func_movelinear", "func_rotating",
    "trigger_", "logic_", "math_", "npc_", "point_template",
    "env_entity_maker", "item_", "info_hlvr_",
}

-- What a client's game must not run by itself (rule 4): triggers that move
-- the story are disabled, and autosaves, makers and templates are removed.
local CLIENT_DISABLE = {
    trigger_changelevel = true, trigger_once = true, trigger_multiple = true,
    trigger_autosave = true,
}
local CLIENT_REMOVE = {
    logic_autosave = true, npc_maker = true, npc_template_maker = true,
    point_template = true, env_entity_maker = true,
}

-- Moving props the host reports with WMOVE, and how far one must move
-- (units, degrees) to be reported again.
local MOVING = { "prop_physics", "func_physbox", "item_" }
local MOVE_STEP = 0.5
local TURN_STEP = 1.0
local POLL = 0.1        -- seconds between looks at the listed entities
local SCAN = 1.0        -- seconds between looks for new entities (host)
local MOVES_PER_LINE = 8
local SPAWN_N = 1000000 -- `n` of spawned entities starts here
local CAUSE_WINDOW = 5.0 -- seconds a player's hit, hold or throw still counts
local GRAB_RANGE = 80   -- units from a hand to the object it picked up
-- Outputs that say who hurt or broke an entity (the activator is the
-- attacker); hooked on a client's entities that have health.
local DAMAGE_OUTPUTS = { "OnTakeDamage", "OnDamaged", "OnHealthChanged", "OnBreak" }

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
    if not ok or class == nil or not prefixed(class, SHARED) then
        return false
    end
    local okN, name = pcall(function() return e:GetName() end)
    if okN and name ~= nil and string.sub(name, 1, 5) == "hlamp" then
        return false -- our own avatars and scripts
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

-- Gives entity e the id; its present health and place are the baseline.
local function assign(w, e, id)
    w.byId[id] = e
    w.idOf[e] = id
    w.seen[e] = true
    w.classOf[id] = e:GetClassname()
    w.hp[id] = health(e)
    w.pos[id] = transformOf(e)
end

local function ready(w)
    w.ready = true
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

-- hlamp_wlist host|client: lists the shared entities. Answers one WENT line
-- each, then WLIST count=<n> map=<map> role=<role> (and on the host WREADY).
Convars:RegisterCommand("hlamp_wlist", function(_, role)
    role = (role == "host") and "host" or "client"
    S.world = freshWorld(role)
    local w = S.world
    local n = 0
    local count = 0
    local e = Entities:First()
    while e ~= nil do
        n = n + 1
        w.seen[e] = true
        if listable(e) then
            count = count + 1
            w.byN[n] = e
            local name = e:GetName()
            local p = e:GetAbsOrigin()
            local id = "-"
            if role == "host" then
                id = n
                assign(w, e, n)
            end
            emit("WENT", {
                { "n", n },
                { "id", id },
                { "i", e:GetEntityIndex() },
                { "class", e:GetClassname() },
                { "name", (name ~= nil and name ~= "") and name or "-", 128 },
                { "pos", string.format("%.2f,%.2f,%.2f", p.x, p.y, p.z) },
            })
        end
        e = Entities:Next(e)
    end
    emit("WLIST", { { "count", count }, { "map", mapName() }, { "role", role } })
    if role == "host" then
        ready(w)
        return
    end
    -- Rule 4: this game doesn't run shared logic by itself.
    local stripped = 0
    for _, ent in pairs(w.byN) do
        local class = ent:GetClassname()
        if CLIENT_DISABLE[class] then
            fire(ent, "Disable")
            stripped = stripped + 1
        elseif CLIENT_REMOVE[class] then
            w.stripped[ent] = true
            UTIL_Remove(ent)
            stripped = stripped + 1
        end
    end
    emit("WSTRIP", { { "count", stripped } })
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
        end
    end
end, "HLA-MP: give listed entities the host's ids", 0)

-- hlamp_wready: a client's ids are all given; reports start. Answers WREADY.
Convars:RegisterCommand("hlamp_wready", function()
    ready(W())
end, "HLA-MP: start reporting the shared entities", 0)

-- hlamp_wid <n> <id>: the host's app gives a spawned entity its id.
Convars:RegisterCommand("hlamp_wid", function(_, n, id)
    local w = W()
    local e = w.byN[tonumber(n)]
    id = tonumber(id)
    if valid(e) and id ~= nil then
        assign(w, e, id)
        w.byN[tonumber(n)] = nil
    end
end, "HLA-MP: give a spawned entity its id", 0)

-- hlamp_wset <id> <flags> <hp|-> [force]: the host's state for an entity,
-- replayed here. It becomes the entity's known state, so it is not reported
-- back. With `force` (HM-41: local drift, or a refused request) every part
-- is applied again, since the game may differ from the state last recorded.
Convars:RegisterCommand("hlamp_wset", function(_, idText, flagsText, hpText, forceText)
    local w = W()
    local id = tonumber(idText)
    local flags = tonumber(flagsText) or 0
    local hp = tonumber(hpText)
    if id == nil then
        return
    end
    local old = w.known[id] or { flags = 0 }
    local force = forceText == "force"
    w.known[id] = { flags = flags, hp = hp }
    local e = w.byId[id]
    if not valid(e) then
        return
    end
    w.replaying = true
    local ok, err = pcall(function()
        if has(flags, WF_REMOVED) and not has(old.flags, WF_REMOVED) then
            w.gone[id] = true
            w.byId[id] = nil
            UTIL_Remove(e)
            return
        end
        if has(flags, WF_BROKEN) and not has(old.flags, WF_BROKEN) then
            fire(e, "Break")
        end
        if force or has(flags, WF_OPEN) ~= has(old.flags, WF_OPEN) then
            fire(e, has(flags, WF_OPEN) and "Open" or "Close")
        end
        if force or has(flags, WF_LOCKED) ~= has(old.flags, WF_LOCKED) then
            fire(e, has(flags, WF_LOCKED) and "Lock" or "Unlock")
        end
        if hp ~= nil and health(e) ~= hp then
            e:SetHealth(hp)
            w.hp[id] = hp
        end
    end)
    w.replaying = false
    if not ok then
        emit("ERROR", { { "where", "wset" }, { "what", err } })
    end
end, "HLA-MP: replay the host's state of an entity", 0)

-- hlamp_wmove <id> <x y z pitch yaw roll>: places an entity where the host
-- has it.
Convars:RegisterCommand("hlamp_wmove", function(_, idText, x, y, z, p, yw, r)
    local w = W()
    local e = w.byId[tonumber(idText)]
    local t = { tonumber(x), tonumber(y), tonumber(z), tonumber(p), tonumber(yw), tonumber(r) }
    if not valid(e) or t[6] == nil then
        return
    end
    w.replaying = true
    pcall(function()
        e:SetAbsOrigin(Vector(t[1], t[2], t[3]))
        e:SetAngles(t[4], t[5], t[6])
    end)
    w.replaying = false
    w.pos[tonumber(idText)] = t
end, "HLA-MP: place an entity where the host has it", 0)

-- hlamp_wspawn <id> <class> <model|-> <x y z pitch yaw roll> <name|->: makes
-- an entity the host's game made. Answers WSPAWNED id=<id> ok=<0|1>.
Convars:RegisterCommand("hlamp_wspawn", function(_, idText, class, model, x, y, z, p, yw, r, name)
    local w = W()
    local id = tonumber(idText)
    if id == nil or class == nil then
        return
    end
    local kv = {
        origin = string.format("%s %s %s", x or 0, y or 0, z or 0),
        angles = string.format("%s %s %s", p or 0, yw or 0, r or 0),
    }
    if model ~= nil and model ~= "-" then
        kv.model = model
    end
    if name ~= nil and name ~= "-" then
        kv.targetname = name
    end
    w.replaying = true
    local ok, e = pcall(SpawnEntityFromTableSynchronous, class, kv)
    w.replaying = false
    if ok and valid(e) then
        assign(w, e, id)
        w.known[id] = { flags = 0 }
    end
    emit("WSPAWNED", { { "id", id }, { "ok", (ok and valid(e)) and 1 or 0 } })
end, "HLA-MP: make an entity the host's game made", 0)

-- hlamp_wdo <id> remove | fire <output> | damage <n>: the host applies a
-- client's request in its own game. Not a replay: what changes is reported
-- as usual, and goes to everyone.
Convars:RegisterCommand("hlamp_wdo", function(_, idText, what, arg)
    local w = W()
    local e = w.byId[tonumber(idText)]
    if not valid(e) then
        return
    end
    local ok, err = pcall(function()
        if what == "remove" then
            UTIL_Remove(e)
        elseif what == "fire" and arg ~= nil then
            e:FireOutput(arg, Entities:GetLocalPlayer(), e, nil, 0)
        elseif what == "damage" then
            local n = tonumber(arg) or 0
            local hp = health(e)
            if hp ~= nil then
                e:SetHealth(hp - n)
            end
        end
    end)
    if not ok then
        emit("ERROR", { { "where", "wdo" }, { "what", err } })
    end
end, "HLA-MP: apply a player's request to an entity", 0)

-- hlamp_whook <id> <output>: reports the entity's output as WEVENT (the
-- door, button and puzzle tickets hook what they share).
Convars:RegisterCommand("hlamp_whook", function(_, idText, out)
    local w = W()
    local id = tonumber(idText)
    local e = w.byId[id]
    if not valid(e) or out == nil then
        return
    end
    w.hooks = w.hooks + 1
    local fname = "HLAMP_W" .. w.hooks
    local scope = e:GetOrCreatePrivateScriptScope()
    scope[fname] = function(params)
        if not S.world.replaying then
            local act = params and params.activator
            local by = (S.byPlayer(act) or S.causedBy(id)) and "player" or "world"
            emit("WEVENT", { { "id", id }, { "out", out }, { "by", by } })
        end
    end
    local ok, err = pcall(function() e:RedirectOutput(out, fname, e) end)
    if not ok then
        emit("ERROR", { { "where", "whook" }, { "what", err } })
    end
end, "HLA-MP: report an entity's output", 0)

-- hlamp_winfo <id>: answers WINFO id=<id> valid=<0|1> known=<flags>
-- hp=<n|-> class=<class>, for checks.
Convars:RegisterCommand("hlamp_winfo", function(_, idText)
    local w = W()
    local id = tonumber(idText) or -1
    local e = w.byId[id]
    local k = w.known[id] or { flags = 0 }
    emit("WINFO", {
        { "id", id },
        { "valid", valid(e) and 1 or 0 },
        { "known", k.flags },
        { "hp", valid(e) and (health(e) or "-") or "-" },
        { "class", w.classOf[id] or "-" },
    })
end, "HLA-MP: print what the addon knows of an entity", 0)

---------------------------------------------------------------------------
-- Who caused it (HM-41). The local player's things: the player, its HMD
-- avatar, hands and weapons (anything whose owner or parent chain reaches
-- the player), and objects the player holds or threw.

local function localPlayer()
    local p = Entities:GetLocalPlayer()
    if valid(p) then
        return p
    end
    return nil
end

-- Whether entity e is the local player or one of its things.
local function byPlayer(e)
    local player = localPlayer()
    if player == nil or not valid(e) then
        return false
    end
    local okA, avatar = pcall(function() return player:GetHMDAvatar() end)
    if not okA then
        avatar = nil
    end
    local cur = e
    for _ = 1, 6 do
        if not valid(cur) then
            return false
        end
        if cur == player or (avatar ~= nil and cur == avatar) then
            return true
        end
        local okO, owner = pcall(function() return cur:GetOwner() end)
        if okO and valid(owner) and (owner == player or owner == avatar) then
            return true
        end
        local okP, parent = pcall(function() return cur:GetMoveParent() end)
        if not okP or not valid(parent) then
            break
        end
        cur = parent
    end
    local w = S.world
    local id = w and w.idOf[e]
    return id ~= nil and S.causedBy(id)
end
S.byPlayer = byPlayer

-- Whether the local player held, threw or hit entity id lately.
S.causedBy = function(id)
    local w = S.world
    if w == nil or id == nil then
        return false
    end
    if w.held[id] then
        return true
    end
    local t = w.cause[id]
    return t ~= nil and Time() - t <= CAUSE_WINDOW
end

local function markCause(e)
    local w = S.world
    local id = w and valid(e) and w.idOf[e]
    if id then
        w.cause[id] = Time()
    end
    return id
end

-- The listed entity of `class` (and `name`, when given) nearest the
-- player's hands or eyes, within GRAB_RANGE: what an item_pickup or
-- item_released event means (the events name a class, not an entity).
local function grabbed(class, name)
    local player = localPlayer()
    if player == nil or class == nil then
        return nil
    end
    local spots = { player:EyePosition() }
    local okA, avatar = pcall(function() return player:GetHMDAvatar() end)
    if okA and valid(avatar) then
        for i = 0, 1 do
            local okH, hand = pcall(function() return avatar:GetVRHand(i) end)
            if okH and valid(hand) then
                table.insert(spots, hand:GetAbsOrigin())
            end
        end
    end
    local best, bestD = nil, GRAB_RANGE
    for _, at in ipairs(spots) do
        local ok, list = pcall(Entities.FindAllByClassnameWithin, Entities, class, at, GRAB_RANGE)
        if ok and list then
            for _, e in ipairs(list) do
                local okN, n = pcall(function() return e:GetName() end)
                if name == nil or name == "" or (okN and n == name) then
                    local d = (e:GetAbsOrigin() - at):Length()
                    if d <= bestD and S.world.idOf[e] then
                        best, bestD = e, d
                    end
                end
            end
        end
    end
    return best
end

local function onPickup(data)
    local e = grabbed(data and data.item, data and data.item_name)
    local id = markCause(e)
    if id then
        S.world.held[id] = true
    end
end

local function onRelease(data)
    local e = grabbed(data and data.item, data and data.item_name)
    local id = markCause(e) -- thrown or dropped: still the player's for a while
    if id then
        S.world.held[id] = nil
    end
end

local function onBreak(data)
    if data == nil or data.entindex == nil then
        return
    end
    local ok, e = pcall(EntIndexToHScript, data.entindex)
    if not ok or not valid(e) then
        return
    end
    local yes = function(v) return v == true or v == 1 end
    if yes(data.player_held) or yes(data.player_thrown) or yes(data.player_dropped) then
        markCause(e)
    end
end

-- A client listens for the player's pickups, throws and breaks, and hooks
-- the damage outputs of its entities that have health. Done once per list.
local function watchCauses(w)
    for _, h in ipairs(S.listeners or {}) do
        pcall(StopListeningToGameEvent, h)
    end
    S.listeners = {}
    for ev, fn in pairs({ item_pickup = onPickup, item_released = onRelease, break_prop = onBreak }) do
        local ok, h = pcall(ListenToGameEvent, ev, fn, nil)
        if ok and h ~= nil then
            table.insert(S.listeners, h)
        end
    end
    local hooked = 0
    for id, e in pairs(w.byId) do
        local hp = health(e)
        if hp ~= nil and hp > 0 then
            local scope = e:GetOrCreatePrivateScriptScope()
            scope.HLAMP_CAUSE = function(params)
                if params and byPlayer(params.activator) then
                    S.world.cause[id] = Time()
                end
            end
            for _, out in ipairs(DAMAGE_OUTPUTS) do
                pcall(function() e:RedirectOutput(out, "HLAMP_CAUSE", e) end)
            end
            hooked = hooked + 1
        end
    end
    emit("WCAUSE", { { "hooked", hooked }, { "events", #S.listeners } })
end
S.watchCauses = watchCauses

-- hlamp_wtest <id> <output> player|world: fires an entity's output in this
-- game with the local player (or nothing) as the activator, as a player's
-- press or a map's own logic would. For checks (hlamp-bot pair --world).
Convars:RegisterCommand("hlamp_wtest", function(_, idText, out, who)
    local w = W()
    local e = w.byId[tonumber(idText)]
    if not valid(e) or out == nil then
        return
    end
    local act = nil
    if who == "player" then
        act = localPlayer()
    end
    local ok, err = pcall(function() e:FireOutput(out, act, e, nil, 0) end)
    if not ok then
        emit("ERROR", { { "where", "wtest" }, { "what", err } })
    end
end, "HLA-MP: fire an entity's output as the player or the world (checks)", 0)

-- One look at the listed entities: gone, health, and on the host motion.
local function pollWorld(w)
    local moves = {}
    for id, e in pairs(w.byId) do
        local k = w.known[id] or { flags = 0 }
        if not valid(e) then
            w.byId[id] = nil
            if not w.gone[id] and not w.stripped[id]
                and not has(k.flags, WF_REMOVED) and not has(k.flags, WF_BROKEN) then
                w.gone[id] = true
                w.known[id] = { flags = k.flags + WF_REMOVED, hp = k.hp }
                emit("WGONE", { { "id", id }, { "by", S.causedBy(id) and "player" or "world" } })
            end
        else
            local hp = health(e)
            if hp ~= w.hp[id] then
                w.hp[id] = hp
                if hp ~= nil and hp ~= k.hp then
                    emit("WHP", { { "id", id }, { "hp", hp },
                        { "by", S.causedBy(id) and "player" or "world" } })
                end
            end
            if w.role == "host" and prefixed(w.classOf[id] or "", MOVING) then
                local t = transformOf(e)
                if moved(t, w.pos[id]) then
                    w.pos[id] = t
                    table.insert(moves, id .. ":" .. fmt(t))
                end
            end
        end
    end
    for i = 1, #moves, MOVES_PER_LINE do
        local part = {}
        for j = i, math.min(i + MOVES_PER_LINE - 1, #moves) do
            table.insert(part, moves[j])
        end
        emit("WMOVE", { { "list", table.concat(part, "|"), 4000 } })
    end
end

-- The host looks for shared entities made after the map loaded.
local function scanWorld(w)
    local e = Entities:First()
    while e ~= nil do
        if not w.seen[e] then
            w.seen[e] = true
            if listable(e) then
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
    if w.role == "host" and now >= w.nextScan then
        w.nextScan = now + SCAN
        scanWorld(w)
    end
end
S.worldThink = worldThink

emit("HELLO", { { "version", HLAMP_VERSION }, { "map", mapName() } })
