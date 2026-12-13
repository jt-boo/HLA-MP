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
    -- HM-120: scripted stand-ins (Olga, the van's scanner), shared as a
    -- scene kind (KINDS), as npc_furniture is
    "generic_actor",
}

-- What a client's game must not run by itself (rule 4): triggers that move
-- the story are disabled, and autosaves, makers and templates are removed.
-- HM-48: trigger_look too (its outputs start scenes, relays and templates;
-- a fired one removes itself, in that game only).
local CLIENT_DISABLE = {
    trigger_changelevel = true, trigger_once = true, trigger_multiple = true,
    trigger_autosave = true, trigger_look = true,
}
local CLIENT_REMOVE = {
    logic_autosave = true, npc_maker = true, npc_template_maker = true,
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
-- Generated from the maps' entity lumps by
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
            case_figure_nag russell_gg_sparks_timer russell_out_of_ammo_case timer_get_moving
            timer_headset_nag timer_headset_nag_end timer_rumblers traincar_move_timer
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
-- S.fireFor).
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
local MOVING = { "prop_physics", "func_physbox", "item_" }
local MOVE_STEP = 0.5
local TURN_STEP = 1.0
local POLL = 0.1        -- seconds between looks at the listed entities
local SCAN = 1.0        -- seconds between looks for new entities (host)
local MOVES_PER_LINE = 8
local SPAWN_N = 1000000 -- `n` of spawned entities starts here
local CAUSE_WINDOW = 5.0 -- seconds a player's hit, hold or throw still counts
local GRAB_RANGE = 80   -- units from a hand to the object it picked up
-- Physics props (HM-31; docs/projects/P-1.md, "Physics props").
local PROP_FAST = 1 / 30 -- seconds between looks at the props (held and thrown ones are sent each look)
local PROP_SLOW = 0.1   -- a prop moving by itself is sent 10 a second
local SETTLE = 0.5      -- seconds without moving before a prop has settled
local SETTLE_MAX = 5.0  -- a thrown prop counts as settled at the latest this long after release
local STILL_STEP = 0.1  -- units a look may move (5x that in degrees) and still count as still
local REST_TOL = 0.1    -- units off its rest (REST_ANG degrees) before a prop is put back
local REST_ANG = 0.1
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
    local name = e:GetName()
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
    local name = e:GetName()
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
    if role == "host" then
        S.listTies(w) -- HM-79: which props hang on constraints at load
    end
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

---------------------------------------------------------------------------
-- Doors, buttons and triggers (HM-30)

local function pressOutput(class)
    for _, p in ipairs(PRESS) do
        if string.sub(class, 1, #p[1]) == p[1] then
            return p[2]
        end
    end
    return nil
end

-- How far apart two transforms are: the larger of the distance and the
-- biggest angle difference (doors turn or slide).
local function apart(a, b)
    if a == nil or b == nil then
        return 0
    end
    local d = math.sqrt((a[1] - b[1]) ^ 2 + (a[2] - b[2]) ^ 2 + (a[3] - b[3]) ^ 2)
    for k = 4, 6 do
        d = math.max(d, math.abs(wrap(a[k] - b[k])))
    end
    return d
end

-- Hooks output `out` of entity e (id) to fn(params), on its own name so
-- hooks never replace each other.
local function hookOut(w, e, out, fn)
    w.outs = w.outs + 1
    local fname = "HLAMP_K" .. w.outs
    local scope = e:GetOrCreatePrivateScriptScope()
    scope[fname] = function(params)
        local ok, err = pcall(fn, params)
        if not ok then
            emit("ERROR", { { "where", "kinds" }, { "what", err } })
        end
    end
    pcall(function() e:RedirectOutput(out, fname, e) end)
end

local function by(params, id)
    local act = params and params.activator
    return (S.byPlayer(act) or S.causedBy(id)) and "player" or "world"
end

-- Whether point p is inside trigger e (its box, turned with it), with
-- `room` units to spare.
local function within(e, p, room)
    local ok, inside = pcall(function()
        local l = e:TransformPointWorldToEntity(p)
        local lo, hi = e:GetBoundingMins(), e:GetBoundingMaxs()
        return l.x >= lo.x - room and l.x <= hi.x + room
            and l.y >= lo.y - room and l.y <= hi.y + room
            and l.z >= lo.z - room and l.z <= hi.z + room
    end)
    return ok and inside
end

-- The local player's feet and eyes.
local function playerPoints()
    local p = Entities:GetLocalPlayer()
    if not valid(p) then
        return {}
    end
    return { p:GetAbsOrigin() + Vector(0, 0, 8), p:EyePosition() }
end

-- Whether the local player is near door e (eyes or a hand).
local function nearDoor(e)
    local okC, c = pcall(function() return e:GetCenter() end)
    if not okC then
        return false
    end
    local spots = playerPoints()
    local p = Entities:GetLocalPlayer()
    local okA, avatar = pcall(function() return p:GetHMDAvatar() end)
    if okA and valid(avatar) then
        for i = 0, 1 do
            local okH, hand = pcall(function() return avatar:GetVRHand(i) end)
            if okH and valid(hand) then
                table.insert(spots, hand:GetAbsOrigin())
            end
        end
    end
    for _, at in ipairs(spots) do
        if (at - c):Length() <= DOOR_NEAR then
            return true
        end
    end
    return false
end

-- A door's own outputs say what its internal state is (whether an Open or
-- Close would do anything) and whether a player found it locked.
local function doorOutput(w, id, out, params)
    local d = w.door[id]
    if d == nil then
        return
    end
    if out == "OnOpen" then
        -- The game fires OnOpen twice for one Open (docs/research/chapter.md).
        if d.inner ~= "opening" then
            d.opens = (d.opens or 0) + 1
        end
        d.inner, d.locked = "opening", false
    elseif out == "OnFullyOpen" then
        d.inner, d.locked = "open", false
    elseif out == "OnClose" then
        d.inner = "closing"
    elseif out == "OnFullyClosed" then
        d.inner = "closed"
        d.base = transformOf(w.byId[id]) or d.base
    elseif out == "OnLockedUse" then
        d.locked = true
    end
    if not w.replaying and by(params, id) == "player" then
        d.cause = Time()
    end
end

-- Host: a press of one of its buttons (its own player's, or a client's
-- request) is reported and counted. Client: a press of our player's is
-- reported (a request) and remembered, so the host's count of it isn't
-- replayed on top; a press we replayed is not ours.
local function pressed(w, id, out, params)
    if w.replaying or Time() - (w.pressedAt[id] or -100) < PRESS_ECHO then
        return
    end
    local who = by(params, id)
    w.lastPress[id] = Time()
    if w.role == "client" and who == "player" then
        w.pending[id] = (w.pending[id] or 0) + 1
    end
    emit("WEVENT", { { "id", id }, { "out", out }, { "by", who } })
end

-- HM-110: map logic the host's game runs for a client's player (a touch, a
-- look, a press, a puzzle, a pickup, any other output it asks for) has
-- that player's stand-in as its activator, never the host's own player: an
-- invisible info_target per client slot, at its avatar's head, made when
-- first needed and again if map logic removed it (an output aimed at
-- !activator lands on it: `!activator Kill` removes the stand-in, not the
-- host's player). Never shared (info_target isn't a shared class). A
-- trigger's outputs aimed at !activator are also sent to that client's
-- game (WACT slot= in= p= d=; the host's app sends them to that player
-- alone, whose addon applies them to its own player, hlamp_wact): what the
-- trigger would have done to the player it touched (an elevator's
-- SetAnchorParent, a room's SetDamageFilter). Kill is never sent: a player
-- is never removed.
S.STANDIN_PREFIX = "hlamp_standin_"
S.ACT_NEVER = { kill = true, killhierarchy = true }

S.standIn = function(slot)
    S.standIns = S.standIns or {}
    local key = slot or "any"
    local e = S.standIns[key]
    if not valid(e) then
        local ok, made = pcall(SpawnEntityFromTableSynchronous, "info_target",
            { targetname = S.STANDIN_PREFIX .. tostring(key) })
        e = ok and made or nil
        S.standIns[key] = e
        if e ~= nil and S.world ~= nil then
            S.world.seen[e] = true -- ours alone, never a shared spawn
        end
    end
    local av = slot and S.slots[slot]
    if e ~= nil and av ~= nil and valid(av.head) then
        e:SetAbsOrigin(av.head:GetAbsOrigin())
    end
    return e
end

-- The slot of the client avatar nearest entity e (within `room` units), or
-- nil: who a request without a slot was for (HM-91's pickups).
S.nearestSlot = function(e, room)
    local okC, at = pcall(function() return e:GetAbsOrigin() end)
    if not okC or at == nil then
        return nil
    end
    local best, bestD = nil, room or 400
    for slot, av in pairs(S.slots) do
        if valid(av.head) then
            local d = (av.head:GetAbsOrigin() - at):Length()
            if d < bestD then
                best, bestD = slot, d
            end
        end
    end
    return best
end

-- What S.MAP_KEYS.triggers says of trigger e (by its brush model, as
-- S.lookTrigger): "no" (a player never sets it off: its spawnflags or its
-- filter), a list of {out, input, param, delay} (its outputs aimed at
-- !activator), or nil (nothing to do).
S.triggerRow = function(e)
    local ok, model = pcall(function() return e:GetModelName() end)
    if not ok or model == nil then
        return nil
    end
    local base = string.match(string.gsub(model, "\\", "/"), "([^/]+)%.vmdl$")
    local map = mapName()
    if S.trigRows == nil or S.trigRows.map ~= map then
        S.trigRows = { map = map, rows = S.keyLines(S.MAP_KEYS.triggers[map]) }
    end
    local r = base and S.trigRows.rows[base]
    if r == nil then
        return nil
    end
    if r[2] == "no" then
        return "no"
    end
    local acts = {}
    for i = 3, #r do
        local o, input, param, delay = string.match(r[i], "^([^,]+),([^,]+),([^,]+),([^,]+)$")
        if o ~= nil then
            table.insert(acts, { out = o, input = input, param = param, delay = tonumber(delay) or 0 })
        end
    end
    return acts
end

-- Host: fires output `out` of e for the client's player in `slot`, its
-- stand-in the activator; a trigger's outputs aimed at !activator go to
-- that client's game too (WACT).
S.fireFor = function(w, e, out, slot)
    e:FireOutput(out, S.standIn(slot), e, nil, 0)
    local row = TOUCH[e:GetClassname()] and S.triggerRow(e)
    if type(row) ~= "table" then
        return
    end
    for _, a in ipairs(row) do
        if a.out == out then
            if slot == nil or S.ACT_NEVER[string.lower(a.input)] then
                emit("WACT", { { "slot", slot or "-" }, { "in", a.input }, { "p", a.param, 200 },
                    { "d", math.floor(a.delay * 1000 + 0.5) }, { "ok", 0 } })
            else
                emit("WACT", { { "slot", slot }, { "in", a.input }, { "p", a.param, 200 },
                    { "d", math.floor(a.delay * 1000 + 0.5) }, { "ok", 1 } })
            end
        end
    end
end

-- Host: its trigger answered TouchTest, so it is enabled: fire the touch a
-- client's player asked for, as the trigger would have (HM-110: for that
-- player's stand-in, S.fireFor).
local function touchAnswered(w, id)
    local wait = w.touchWait[id]
    local e = w.byId[id]
    if wait == nil or not valid(e) then
        return
    end
    w.touchWait[id] = nil
    local slot = wait.slot
    if w.classOf[id] == "trigger_look" then
        -- HM-48: a client's player looked (OnTrigger) or stood in it long
        -- enough (OnTimeout), as this trigger would have fired for ours.
        if wait.out == "OnTrigger" then
            S.fireFor(w, e, "OnStartLook", slot)
        end
        S.fireFor(w, e, wait.out, slot)
        local look = S.lookTrigger(e)
        if look == nil or look.once then
            DoEntFireByInstanceHandle(e, "Kill", "", 0.1, nil, nil)
        end
    elseif wait.out == "OnStartTouch" then
        S.fireFor(w, e, "OnStartTouch", slot)
        S.fireFor(w, e, "OnTrigger", slot)
        if w.classOf[id] == "trigger_once" then
            -- A trigger_once removes itself once it fired; the outputs
            -- queued above still run.
            DoEntFireByInstanceHandle(e, "Kill", "", 0.1, nil, nil)
        end
    else
        S.fireFor(w, e, "OnEndTouch", slot)
    end
    emit("WTOUCH", { { "id", id }, { "out", wait.out }, { "ok", 1 } })
end

-- Sets up doors, buttons and triggers once the ids are known (both roles).
-- HM-63: name -> outputs of the props whose output makes a random chooser
-- pick (removed here on a client): a client reports its player's doing,
-- and the host fires that output in its own game.
S.feedOutputs = function(w)
    local feed = {}
    if w.role == "client" then
        for word in pairs(wordSet((RANDOM_LOGIC[mapName()] or {}).feed)) do
            local name, o = string.match(word, "^(.+):(%a+)$")
            if name ~= nil then
                feed[name] = feed[name] or {}
                table.insert(feed[name], o)
            end
        end
    end
    return feed
end

-- Sets up one shared entity's door, button, window and trigger hooks (at
-- ready, and HM-47: for one given its id later). Adds to counts n.
S.setupKind = function(w, id, e, feed, n)
    local class = w.classOf[id] or ""
    local outs = {}
    for _, o in ipairs(feed[e:GetName()] or {}) do
        outs[o] = true
    end
    if w.role == "client" then
        -- HM-72: a listed prop's damage outputs, as HM-63's feeds.
        for _, o in ipairs(S.damageFeed(e)) do
            outs[o] = true
        end
    end
    for o in pairs(outs) do
        hookOut(w, e, o, function(params)
            if not S.world.replaying and by(params, id) == "player" then
                emit("WEVENT", { { "id", id }, { "out", o }, { "by", "player" } })
            end
        end)
        n.feeds = n.feeds + 1
    end
    if S.WEAPON[class] ~= nil then
        S.weaponSetup(w, id, e) -- HM-91
    end
    if class == "point_training_gravity_gloves" and w.role == "client" then
        -- HM-93: only a player's gloves finish the training: a client's
        -- OnComplete asks the host, whose game runs it for that player.
        hookOut(w, e, "OnComplete", function()
            if not S.world.replaying then
                emit("WEVENT", { { "id", id }, { "out", "OnComplete" }, { "by", "player" } })
            end
        end)
        n.feeds = n.feeds + 1
    end
    if prefixed(class, DOORS) then
        local t = transformOf(e)
        -- spawn: where the map put it, in every game (HM-122: base moves
        -- to where the door last closed, spawn never does).
        w.door[id] = { base = t, spawn = t, last = t, away = 0, still = DOOR_STILL,
            dir = 0, inner = "closed", locked = false, sent = 0, sentAt = t }
        for _, out in ipairs(DOOR_OUTPUTS) do
            hookOut(w, e, out, function(params) doorOutput(w, id, out, params) end)
        end
        n.doors = n.doors + 1
    end
    local out = pressOutput(class)
    if out ~= nil then
        w.press[id] = out
        w.count[id] = 0
        hookOut(w, e, out, function(params) pressed(w, id, out, params) end)
        n.buttons = n.buttons + 1
    end
    if class == "func_shatterglass" then
        -- HM-69: a window's break, in either game, is told as OnBreak.
        -- The host's goes to everyone (each game shatters its own
        -- pane); a client's is an echo of the host's state, or its
        -- player's request.
        w.shattered = w.shattered or {}
        hookOut(w, e, "OnBroken", function(params)
            if w.shattered[id] ~= nil then
                return
            end
            w.shattered[id] = Time()
            local b = by(params, id)
            -- HM-70: a window names no cause for a bullet (nor for its Hit
            -- input); a thrown prop that breaks it is its activator. Broken
            -- just after our player fired, in plain sight of it, it was
            -- our player's shot.
            if b == "world" and S.shotNear ~= nil and S.shotNear(e) then
                b = "player"
            end
            -- What the game named as the cause, for checks.
            local act = params and params.activator
            local okC, ac = pcall(function() return act:GetClassname() end)
            w.shatterBy = w.shatterBy or {}
            w.shatterBy[id] = b .. ":" .. ((valid(act) and okC and ac) or "none")
            emit("WEVENT", { { "id", id }, { "out", "OnBreak" }, { "by", b } })
        end)
    end
    if TOUCH[class] then
        if w.role == "host" then
            for _, o in ipairs({ "OnStartTouch", "OnTrigger", "OnEndTouch" }) do
                hookOut(w, e, o, function(params)
                    emit("WEVENT", { { "id", id }, { "out", o }, { "by", by(params, id) } })
                end)
            end
            for _, o in ipairs({ "OnTouching", "OnNotTouching" }) do
                hookOut(w, e, o, function() touchAnswered(w, id) end)
            end
        elseif class == "trigger_look" then
            -- HM-48: a client tests its own player's look (S.lookLook).
            local look = S.lookTrigger(e)
            if look ~= nil then
                w.touch[id] = { inside = false, look = look }
            end
        else
            w.touch[id] = { inside = false }
        end
        n.triggers = n.triggers + 1
    end
end

local function setupKinds(w)
    local n = { doors = 0, buttons = 0, triggers = 0, feeds = 0 }
    local feed = S.feedOutputs(w)
    for id, e in pairs(w.byId) do
        S.setupKind(w, id, e, feed, n)
    end
    emit("WKINDS", { { "doors", n.doors }, { "buttons", n.buttons }, { "triggers", n.triggers },
        { "feeds", n.feeds } })
end
S.setupKinds = setupKinds

-- Applies the host's door state in a client's game, so it converges from
-- any start: Unlock and Open when the host's is open or opening (a door
-- that opened isn't locked), Close when closed or closing, Lock when the
-- host's is locked. An Open or Close is fired only when the door isn't
-- already that way (the game ignores it anyway: docs/research/chapter.md),
-- or with `force`. Where the host's door stopped is placed by doorLook once
-- ours has settled too.
local function applyDoor(w, id, e, flags, old, rest, force)
    local d = w.door[id]
    local open = has(flags, WF_OPEN)
    if open then
        if force or not (d.inner == "open" or d.inner == "opening") then
            fire(e, "Unlock")
            fire(e, "Open")
            d.locked = false
            d.grace = Time() + DOOR_GRACE
        end
    elseif force or not (d.inner == "closed" or d.inner == "closing") then
        fire(e, "Close")
        d.grace = Time() + DOOR_GRACE
    end
    if has(flags, WF_LOCKED) and (force or not d.locked) then
        fire(e, "Lock")
        d.locked = true
    elseif not open and not has(flags, WF_LOCKED) and has(old, WF_LOCKED) then
        fire(e, "Unlock")
        d.locked = false
    end
    -- HM-122: the host sends where its door stopped only once it settled
    -- away from where the map put it (doorLook), so a closed door with no
    -- place is still at its spawn place. That isn't always where Close
    -- leaves ours: a door the map spawns ajar (spawnpos 3, a1_intro_world's
    -- tv_apartment_exterior_door) closes 30 degrees further in.
    if rest == nil and not open then
        rest = d.spawn
    end
    d.rest = (not has(flags, WF_MOVING)) and rest or nil
    d.asked = nil
end

-- Replays the host's new presses of a button in a client's game, once
-- each, leaving out the ones our own player already made here.
local function applyPress(w, id, e, count, force)
    local old = w.count[id] or 0
    local delta = count - old
    w.count[id] = count
    if delta > 0 then
        local mine = w.pending[id] or 0
        local replay = math.max(0, delta - mine)
        w.pending[id] = math.max(0, mine - delta)
        for _ = 1, replay do
            w.pressedAt[id] = Time()
            S.fireOut(e, w.press[id], nil, nil)
        end
    end
    if force then
        w.pending[id] = 0
    end
end

-- One look at a door: whether it moves, which way, whether it is open, and
-- where it stopped. The host reports every change (WDOOR); a client
-- reports only a difference from the host's state it didn't make itself,
-- and puts its door where the host's stopped.
local function doorLook(w, id, e, d)
    local t = transformOf(e)
    if t == nil then
        return
    end
    local step = apart(t, d.last)
    d.last = t
    d.still = (step > DOOR_STEP) and 0 or (d.still + 1)
    local away = apart(t, d.base)
    if away > d.away + 0.1 then
        d.dir = 1
    elseif away < d.away - 0.1 then
        d.dir = -1
    end
    d.away = away
    local flags = 0
    local settled = d.still >= DOOR_STILL
    if not settled then
        flags = WF_MOVING + ((d.dir >= 0) and WF_OPEN or 0)
    elseif away > DOOR_AWAY then
        flags = WF_OPEN
    end
    if d.locked then
        flags = flags + WF_LOCKED
    end
    local now = Time()
    local who = (d.cause ~= nil and now - d.cause <= CAUSE_WINDOW) or nearDoor(e)
    if w.role == "host" then
        if flags ~= d.sent or (settled and apart(t, d.sentAt) > DOOR_PLACE) then
            d.sent, d.sentAt = flags, t
            emit("WDOOR", { { "id", id }, { "flags", flags },
                { "at", settled and fmt(t) or "none" }, { "by", who and "player" or "world" } })
        end
        return
    end
    -- Client.
    local known = (w.known[id] or { flags = 0 }).flags
    if now < (d.grace or 0) or w.replaying then
        return
    end
    if settled and has(flags, WF_OPEN) ~= has(known, WF_OPEN) then
        if d.asked == nil then
            d.asked = now
            emit("WDOOR", { { "id", id }, { "flags", flags }, { "at", fmt(t) },
                { "by", who and "player" or "world" } })
        elseif now - d.asked > DOOR_ANSWER then
            -- The host never changed its door (locked there, or refused):
            -- ours goes back to the host's.
            emit("WBACK", { { "id", id }, { "why", "no_answer" } })
            applyDoor(w, id, e, known, known, d.rest, true)
        end
        return
    end
    if settled and d.rest ~= nil and not has(known, WF_MOVING) and apart(t, d.rest) > DOOR_PLACE then
        w.replaying = true
        pcall(function()
            e:SetAbsOrigin(Vector(d.rest[1], d.rest[2], d.rest[3]))
            e:SetAngles(d.rest[4], d.rest[5], d.rest[6])
        end)
        w.replaying = false
        if not has(known, WF_OPEN) then
            -- HM-122: the host's closed door is closed here too, wherever
            -- our door's own Close left it (it is measured from base).
            d.base = d.rest
        end
        d.last, d.away = d.rest, apart(d.rest, d.base)
    end
end

-- A client's own touches: its triggers are disabled, so the addon tests
-- whether its player is inside one, and asks the host (a WEVENT with
-- by=player) when the player walks in, and out of a trigger_multiple.
-- HM-48: what S.MAP_KEYS.looks says of trigger_look e (by its brush model):
-- {target, fov, time, once}, or nil when the map has no entry for it.
S.lookTrigger = function(e)
    local ok, model = pcall(function() return e:GetModelName() end)
    if not ok or model == nil then
        return nil
    end
    local base = string.match(string.gsub(model, "\\", "/"), "([^/]+)%.vmdl$")
    S.lookRows = S.lookRows or {}
    local map = mapName()
    if S.lookRows.map ~= map then
        S.lookRows = { map = map, rows = S.keyLines(S.MAP_KEYS.looks[map]) }
    end
    local r = base and S.lookRows.rows[base]
    if r == nil then
        return nil
    end
    return { target = r[2], fov = tonumber(r[3]) or 0.9, time = tonumber(r[4]) or 0.5,
        once = r[5] == "1", timeout = tonumber(r[6]) or 0 }
end

-- Where our player looks from, and which way: the headset in VR, the eyes
-- without.
S.viewRay = function()
    local p = Entities:GetLocalPlayer()
    if not valid(p) then
        return nil
    end
    local okA, avatar = pcall(function() return p:GetHMDAvatar() end)
    if okA and valid(avatar) then
        return avatar:GetAbsOrigin(), avatar:GetForwardVector()
    end
    local okF, fwd = pcall(function() return p:EyeAngles():Forward() end)
    return p:EyePosition(), okF and fwd or p:GetForwardVector()
end

-- HM-48: a client's trigger_look is disabled (rule 4). Like the trigger,
-- the addon waits for its player to be inside it (feet or eyes) looking at its
-- target (within FieldOfView) for LookTime seconds, then asks the host's
-- game to fire it (a WEVENT OnTrigger by=player); a player inside it for
-- Timeout seconds without that look asks for OnTimeout. Once per visit.
-- How the player got inside doesn't matter (a look is the player's doing,
-- unlike a touch, HM-59). The host checks the player's avatar is inside
-- and that its own trigger is enabled (touchRequest).
S.lookLook = function(w, id, e, tr)
    local look = tr.look
    local eye, fwd = S.viewRay()
    local inside = false
    for _, p in ipairs(playerPoints()) do
        inside = inside or within(e, p, 0)
    end
    local now = Time()
    if inside and not tr.inside then
        tr.entered = now
        tr.asked = false
    end
    tr.inside = inside
    if not inside or tr.asked then
        tr.since = nil
        return
    end
    if look.timeout > 0 and now - tr.entered >= look.timeout then
        tr.asked = true
        emit("WEVENT", { { "id", id }, { "out", "OnTimeout" }, { "by", "player" } })
        return
    end
    local target = Entities:FindByName(nil, look.target)
    local looking = false
    if target ~= nil and fwd ~= nil then
        local d = target:GetCenter() - eye
        local len = d:Length()
        looking = len > 0 and (d.x * fwd.x + d.y * fwd.y + d.z * fwd.z) / len >= look.fov
    end
    if not looking then
        tr.since = nil
        return
    end
    tr.since = tr.since or now
    if now - tr.since >= look.time then
        tr.asked = true
        emit("WEVENT", { { "id", id }, { "out", "OnTrigger" }, { "by", "player" } })
    end
end

local function touchLook(w, id, e, tr)
    if tr.look ~= nil then
        return S.lookLook(w, id, e, tr)
    end
    local inside = false
    for _, p in ipairs(playerPoints()) do
        if within(e, p, 0) then
            inside = true
            break
        end
    end
    if inside and not tr.inside then
        if S.justMoved() then
            -- HM-59: put here by a teleport, not walked in: no request, and
            -- none when it leaves (the host never heard it come in).
            tr.placed = true
        else
            emit("WEVENT", { { "id", id }, { "out", "OnStartTouch" }, { "by", "player" } })
        end
    elseif tr.inside and not inside then
        if not tr.placed and w.classOf[id] == "trigger_multiple" then
            emit("WEVENT", { { "id", id }, { "out", "OnEndTouch" }, { "by", "player" } })
        end
        tr.placed = nil
    end
    tr.inside = inside
end

-- Host: a client's player touched trigger e (id): its avatar must be inside
-- (or have just left, for OnEndTouch); then TouchTest asks the trigger
-- whether it is enabled (an enabled trigger answers OnTouching or
-- OnNotTouching, a disabled one nothing; docs/research/chapter.md), and
-- touchAnswered fires it.
local function touchRequest(w, id, e, out, slot)
    if S.triggerRow(e) == "no" then
        -- HM-110: a player never sets this trigger off (its spawnflags
        -- take no clients, or its filter refuses a player).
        emit("WTOUCH", { { "id", id }, { "out", out }, { "ok", 0 }, { "why", "filter" } })
        return
    end
    if out == "OnStartTouch" or out == "OnTrigger" or out == "OnTimeout" then
        local av = slot and S.slots[slot]
        local head = av and valid(av.head) and av.head:GetAbsOrigin()
        if not head or not (within(e, head, TOUCH_ROOM) or within(e, head - Vector(0, 0, 56), TOUCH_ROOM)) then
            emit("WTOUCH", { { "id", id }, { "out", out }, { "ok", 0 }, { "why", "outside" } })
            return
        end
    end
    w.touchWait[id] = { out = out, untilT = Time() + TOUCH_WAIT, slot = slot }
    fire(e, "TouchTest")
end

---------------------------------------------------------------------------
-- Puzzles (HM-33; docs/research/puzzles-and-physics.md, "As built (HM-33)").
--
-- Each puzzle is STATE the host owns, never an event: solved (SOLVED), a
-- wire path powered (ON), a wheel's or handle's turn (`count`, in
-- thousandths). A game applies the host's state only when its own puzzle
-- isn't already that way, and then fires the puzzle's own output once, so
-- the map's wiring (the locker, the door, the tunnel, the roller door) does
-- the rest in every game. A duplicate, a late copy, a repair or a late
-- joiner's snapshot fires nothing twice, and a puzzle a client already
-- solved by its own play is left alone. The puzzle's own outputs are read
-- to know its local state (`w.puz`); a change our player made is reported
-- (WEVENT, WPROG), which on a client is a request the host checks.
--
-- Kinds: holo hacking plugs (OnHackSuccess; a plug next to a crafting
-- station is per player and left alone), the Combine console (OnCompleted),
-- the wire puzzle's paths (OnPowerOn / OnPowerOff), wheels and handles
-- (prop_animinteractable: OnCompletionA, and their turn, read from the
-- cycle and replayed with SetCompletionValue and the Position output that
-- drives what they move).
--
-- In a do-block: the main chunk may hold at most 200 locals at once.
do
local PUZZLES = {
    info_hlvr_holo_hacking_plug = { kind = "hack", outs = { "OnHackSuccess" } },
    item_combine_console = { kind = "console", outs = { "OnCompleted" } },
    info_hlvr_toner_path = { kind = "path", outs = { "OnPowerOn", "OnPowerOff" } },
    prop_animinteractable = { kind = "handle", outs = { "OnCompletionA" } },
    func_combine_barrier = { kind = "fence", outs = {} }, -- HM-92
}
local SOLVED_OUT = { hack = "OnHackSuccess", console = "OnCompleted", handle = "OnCompletionA" }
local CRAFTING_NEAR = 256 -- units: a hacking plug this close to a crafting station is the station's (per player)
local PUZZLE_NEAR = 192   -- units: our player this close to a plug, console or handle is the one playing it
local PATH_NEAR = 2048    -- units: a wire path's power changes when our player turns a junction this close
local PROG_STEP = 0.01    -- a handle's turn must change this much (0 to 1) to be reported
local PROG_GRACE = 0.5    -- seconds a replayed turn may take before our own look counts again
local HANDLE_MAX = 0.999 -- the furthest a handle is set: at 1 its cycle wraps to 0
local PROG_WAIT = 3.0     -- seconds a client keeps its player's turn while the host's state catches up
S.FENCE_GRACE = 2.0 -- seconds a client's own fence change waits for the host's same change

-- A handle's turn, 0 to 1. The cycle wraps to 0 at the end (1 reads 0).
local function handleProg(e, puz)
    local ok, c = pcall(function() return e:GetCycle() end)
    if not ok or type(c) ~= "number" then
        return puz.prog
    end
    if c < 0.005 and (puz.prog or 0) > 0.5 then
        return 1
    end
    return math.max(0, math.min(1, c))
end
S.handleProg = handleProg

-- HM-119: the turn WINFO gives, in thousandths: a handle's as its game
-- shows it now (HM-118), another puzzle's last recorded one, and the cycle
-- of every prop_animinteractable the addon keeps no puzzle for, so the
-- chapter run compares every shared handle's turn, not only known ones.
function S.winfoProg(w, id, e)
    local p = w.puz and w.puz[id]
    if p then
        local v = (p.kind == "handle" and valid(e)) and handleProg(e, p) or nil
        if type(v) ~= "number" then
            v = p.prog or 0
        end
        return math.floor(v * 1000 + 0.5)
    end
    if valid(e) then
        local ok, class = pcall(function() return e:GetClassname() end)
        if ok and class == "prop_animinteractable" then
            local v = handleProg(e, {})
            if type(v) == "number" then
                return math.floor(v * 1000 + 0.5)
            end
        end
    end
    return "-"
end

-- HM-118: a client's copy of a handle holds what it is set to. With its
-- return to completion on (a wheel that springs back, the two-handed lift
-- that settles where its own outputs say), the client's copy would run
-- back by itself while the host's state said otherwise (and, with its
-- player close by, ask the host to turn there). The turn is the host's
-- state, so a client's game turns its return off; the map's own inputs
-- that change it (SetReturnToCompletionAmount, EnableReturnToCompletion)
-- then change nothing that shows, and an Enable that slips through is
-- turned off again at the next look that sees the copy move by itself.
local function holdHandle(w, e)
    if w.role == "client" then
        fire(e, "DisableReturnToCompletion")
    end
end

-- Whether our player is within `r` units of entity e.
local function playerNear(e, r)
    local okC, c = pcall(function() return e:GetCenter() end)
    if not okC then
        return false
    end
    for _, at in ipairs(playerPoints()) do
        if (at - c):Length() <= r then
            return true
        end
    end
    return false
end

-- Who changed a puzzle in this game: the output's activator, or our player
-- close by (a hack, a junction or a crank is played by hand; its outputs
-- don't always name the player).
local function puzzleBy(w, id, e, params)
    if by(params, id) == "player" then
        return "player"
    end
    if S.justMoved() then
        return "world" -- HM-59: a teleport landed next to it
    end
    local p = w.puz[id]
    return playerNear(e, (p and p.kind == "path") and PATH_NEAR or PUZZLE_NEAR) and "player" or "world"
end

-- Stops a hacking plug whose solve was replayed here (the host's, or a
-- client's on the host): its trigger is what a multitool starts a hack on,
-- so without it the solved plug can't be hacked again (gate check: only a
-- real multitool shows it).
local function stopPlug(e)
    local okN, name = pcall(function() return e:GetName() end)
    local found = nil
    if okN and name ~= nil and name ~= "" then
        found = Entities:FindByName(nil, name .. "_trigger")
    end
    if not valid(found) then
        local ok, list = pcall(Entities.FindAllByClassnameWithin, Entities,
            "hlvr_holo_hacking_plug_trigger", e:GetAbsOrigin(), 64)
        found = ok and list and list[1] or nil
    end
    fire(e, "Disable")
    if valid(found) then
        fire(found, "Disable")
        fire(found, "Kill")
        return true
    end
    return false
end

-- A puzzle's output fired in this game: its local state changes. Fired by
-- a replay (or a repeat of what it already shows) it changes nothing and
-- nothing is reported; otherwise it is reported.
local function puzzleOutput(w, id, out, params)
    local p = w.puz[id]
    local e = w.byId[id]
    if p == nil or not valid(e) then
        return
    end
    if out == "OnPowerOn" or out == "OnPowerOff" then
        local on = out == "OnPowerOn"
        if p.on == on then
            return
        end
        p.on = on
    else
        if p.solved then
            return
        end
        -- HM-118: a handle's turn stays what its looks read (it was set
        -- to 1 here, and a wheel that ran back to 0.002 then read as 1, its
        -- cycle's wrap, while the host's state had its true turn).
        p.solved = true
        -- HM-117: a client's copy of a template's puzzle has none of the
        -- map's wiring: solved by our player's own hand (the engine fired
        -- the output, not the addon), it fires its template's wiring here,
        -- as the host's state, coming after, finds it solved and fires
        -- nothing (a2_train_yard's console: its lever and handle).
        S.fireWires(e, out, params and params.activator or nil, nil)
    end
    if w.replaying then
        return
    end
    emit("WEVENT", { { "id", id }, { "out", out }, { "by", puzzleBy(w, id, e, params) } })
end

-- Where the crafting stations are (a hacking plug next to one is per player).
S.craftingStations = function(w)
    local stations = {}
    for id, e in pairs(w.byId) do
        if string.sub(w.classOf[id] or "", 1, 26) == "prop_hlvr_crafting_station" and valid(e) then
            table.insert(stations, e:GetAbsOrigin())
        end
    end
    return stations
end

-- Combine fences (HM-92). A fence is on or off: STATE the host owns (ON),
-- like a wire path. VScript can't read whether a fence is on, nor see the
-- inputs it gets, so each game keeps its fences' state itself: how the map
-- starts each one, then every output wired to it (S.MAP_KEYS.fences: a
-- relay's OnTrigger in every campaign map) as it fires in this game, and
-- every input this addon sends it. The host reports each change (WEVENT
-- OnFenceOn / OnFenceOff, by=world: the map's logic did it); a client's
-- game turns its fence the host's way (Enable / Disable). A client's own
-- logic (its copy of the relay) may change its fence first: if the host's
-- same change hasn't come within FENCE_GRACE seconds it is reported as
-- local drift, which the app puts back.

-- A fence's state changed in this game (`on`), by its map's logic.
S.fenceSet = function(w, id, p, on)
    if p.on == on then
        return
    end
    p.on = on
    if w.replaying then
        return -- the host's state, replayed: its logic runs here too
    end
    if w.role == "host" then
        p.sent = on
        emit("WEVENT", { { "id", id }, { "out", on and "OnFenceOn" or "OnFenceOff" }, { "by", "world" } })
        return
    end
    local known = w.known[id] or { flags = 0 }
    p.drift = (has(known.flags, WF_ON) ~= on) and (Time() + S.FENCE_GRACE) or nil
end

-- One of the fence's feeds fired in this game: on, off or over, now or
-- after its delay.
S.fenceFeed = function(w, id, mode, delay)
    local p = w.puz and w.puz[id]
    if p == nil or p.kind ~= "fence" then
        return
    end
    if delay > 0 then
        table.insert(p.due, { at = Time() + delay, mode = mode, replaying = w.replaying })
        return
    end
    local on = (mode == "on") or (mode == "toggle" and not p.on)
    S.fenceSet(w, id, p, on)
end

-- Sets up a fence: its start, and a hook on each output wired to it.
S.setupFence = function(w, id, e, p)
    local row = S.fenceRow(e)
    p.on = (row == nil) or row.on -- a fence no row names: on, as maps start them
    p.row = row ~= nil
    p.due = {}
    w.fenceHooks = w.fenceHooks or {}
    for _, f in ipairs(row and row.feeds or {}) do
        local srcs = Entities:FindAllByName(f.src) or {}
        for _, src in ipairs(srcs) do
            -- Once per fence, source and output: a fence set up again (a
            -- template's, HM-47) must not count a toggle twice.
            local key = id .. " " .. src:GetEntityIndex() .. " " .. f.out .. " " .. f.mode
            if not w.fenceHooks[key] then
                w.fenceHooks[key] = true
                local mode, delay = f.mode, f.delay
                hookOut(w, src, f.out, function() S.fenceFeed(w, id, mode, delay) end)
            end
        end
    end
end

-- One look at a fence: a feed's delay run out; the host's first report of
-- it (how the map started it); a client's own change the host never made.
S.fenceLook = function(w, id, e, p)
    if #p.due > 0 then
        local keep = {}
        for _, d in ipairs(p.due) do
            if Time() >= d.at then
                local was = w.replaying
                w.replaying = d.replaying
                S.fenceSet(w, id, p, (d.mode == "on") or (d.mode == "toggle" and not p.on))
                w.replaying = was
            else
                table.insert(keep, d)
            end
        end
        p.due = keep
    end
    if w.role == "host" then
        if p.sent ~= p.on then
            p.sent = p.on
            emit("WEVENT", { { "id", id }, { "out", p.on and "OnFenceOn" or "OnFenceOff" }, { "by", "world" } })
        end
        return
    end
    if p.drift ~= nil and Time() >= p.drift then
        p.drift = nil
        local known = w.known[id] or { flags = 0 }
        if has(known.flags, WF_ON) ~= p.on then
            emit("WEVENT", { { "id", id }, { "out", p.on and "OnFenceOn" or "OnFenceOff" }, { "by", "world" } })
        end
    end
end

-- Sets up one shared entity as a puzzle, if it is one (at ready, and
-- HM-47: for one given its id later). Adds to counts.
S.setupPuzzle = function(w, id, e, stations, counts)
    local spec = PUZZLES[w.classOf[id] or ""]
    if spec == nil then
        return
    end
    local mine = false
    if spec.kind == "hack" then
        for _, at in ipairs(stations) do
            if (e:GetAbsOrigin() - at):Length() <= CRAFTING_NEAR then
                mine = true
            end
        end
    end
    if mine then
        counts.own = counts.own + 1 -- the crafting station's: per player
        return
    end
    local p = { kind = spec.kind, solved = false, on = false, prog = 0, grace = 0 }
    w.puz[id] = p
    if spec.kind == "handle" then
        p.prog = handleProg(e, p)
        holdHandle(w, e)
        -- HM-118: a handle the map starts part way (a2_train_yard's levers
        -- at 350 and 1000) is that turn in the host's state from the start:
        -- it was 0 there, and the repair turned every client's lever to 0
        -- while the host's stood at 350 (HM-112). Sent at the first look,
        -- after WREADY (the app drops world reports before it).
        p.start = w.role == "host" and p.prog >= PROG_STEP
    end
    for _, out in ipairs(spec.outs) do
        hookOut(w, e, out, function(params) puzzleOutput(w, id, out, params) end)
    end
    if spec.kind == "fence" then
        S.setupFence(w, id, e, p)
    end
    counts[spec.kind] = counts[spec.kind] + 1
end

-- Sets up the puzzles once the ids are known (both roles).
local function setupPuzzles(w)
    w.puz = {}
    local stations = S.craftingStations(w)
    local counts = { hack = 0, console = 0, path = 0, handle = 0, fence = 0, own = 0 }
    for id, e in pairs(w.byId) do
        S.setupPuzzle(w, id, e, stations, counts)
    end
    emit("WPUZZLES", { { "hacks", counts.hack }, { "consoles", counts.console },
        { "paths", counts.path }, { "handles", counts.handle }, { "fences", counts.fence },
        { "per_player", counts.own } })
end
S.setupPuzzles = setupPuzzles

-- HM-47: an entity given its id after the addon became ready (the host's
-- spawn, hlamp_wid; a client's copy of it, hlamp_wspawn; one the desync
-- repair made again) gets the same doors, buttons, triggers and puzzle
-- set-up as a listed one, once per entity. Found when a crank wheel a
-- template made after a level change was shared only as a spawn: turning
-- it changed nothing in the host's state. Answers WLATE id=<id>
-- class=<c> kinds=<door,button,trigger,puzzle or ->.
S.setupLate = function(w, id, e)
    if not w.ready or w.setUp == nil or w.setUp[e] then
        return
    end
    w.setUp[e] = true
    local n = { doors = 0, buttons = 0, triggers = 0, feeds = 0 }
    S.setupKind(w, id, e, S.feedOutputs(w), n)
    local counts = { hack = 0, console = 0, path = 0, handle = 0, fence = 0, own = 0 }
    if w.puz ~= nil then
        w.puz[id] = nil
        S.setupPuzzle(w, id, e, S.craftingStations(w), counts)
    end
    local kinds = {}
    if n.doors > 0 then table.insert(kinds, "door") end
    if n.buttons > 0 then table.insert(kinds, "button") end
    if n.triggers > 0 then table.insert(kinds, "trigger") end
    if w.puz ~= nil and w.puz[id] ~= nil then table.insert(kinds, "puzzle") end
    if #kinds > 0 then
        emit("WLATE", { { "id", id }, { "class", w.classOf[id] or "-" },
            { "kinds", table.concat(kinds, ",") } })
    end
end

-- Turns a handle to `v` (0 to 1) in this game, as a hand would: the handle
-- itself, then its Position output, which drives what it moves (a roller
-- door's SetPosition).
local function turnHandle(e, v, act)
    -- Never quite 1: at 1 the cycle wraps to 0 (HM-33 runs).
    fire(e, "SetCompletionValue", string.format("%.3f", math.min(v, HANDLE_MAX)))
    S.fireOut(e, "Position", act, string.format("%.3f", v))
end

-- Applies the host's state of a puzzle here, only where ours differs.
local function applyPuzzle(w, id, e, flags, count, force)
    local p = w.puz[id]
    if SOLVED_OUT[p.kind] ~= nil and has(flags, WF_SOLVED) and not p.solved then
        p.solved = true
        if p.kind == "handle" then
            p.prog = 1
            p.grace = Time() + PROG_GRACE
            turnHandle(e, 1, nil)
        end
        S.fireOut(e, SOLVED_OUT[p.kind], nil, nil)
        if p.kind == "hack" then
            p.stopped = stopPlug(e)
        end
    end
    if p.kind == "fence" and (force or has(flags, WF_ON) ~= p.on) then
        -- HM-92: the host's fence state; the input that gives it from
        -- either state.
        p.on = has(flags, WF_ON)
        p.drift = nil
        fire(e, p.on and "Enable" or "Disable")
    end
    if p.kind == "path" and has(flags, WF_ON) ~= p.on then
        p.on = has(flags, WF_ON)
        S.fireOut(e, p.on and "OnPowerOn" or "OnPowerOff", nil, nil)
    end
    -- HM-118: done or not. A handle still turns once done (a wheel springs
    -- back, the lift settles or is let down), and the host's turn is the
    -- state either way: before, a done handle kept the 1 its solve gave it
    -- here while the host's ran back (the lift's 900, the shotgun bar's
    -- wheel's 2 to 7), and the repair could not put it right.
    if p.kind == "handle" then
        holdHandle(w, e)
        local v = math.max(0, math.min(1000, count or 0)) / 1000
        if not force and p.want ~= nil and Time() < (p.wantUntil or 0) then
            -- A client keeps the turn its player made until the host's state
            -- has it: the host's game turns there in steps, and its earlier
            -- steps must not turn ours back.
            if math.abs(v - p.want) <= PROG_STEP then
                p.want = nil
            end
            return
        end
        p.want = nil
        if force or math.abs(v - (p.prog or 0)) > PROG_STEP / 2 then
            p.prog = v
            p.grace = Time() + PROG_GRACE
            p.turns = (p.turns or 0) + 1
            p.lastTurn = string.format("%.3f%s@%.1f", v, force and "f" or "", Time())
            turnHandle(e, v, nil)
        end
    end
end
S.applyPuzzle = applyPuzzle

-- One look at a handle: its turn, reported when our game turned it (the
-- host: every change; a client: a change it didn't replay). HM-118: done
-- or not, since a done handle still turns (its return to completion).
local function puzzleLook(w, id, e, p)
    if p.kind == "fence" then
        S.fenceLook(w, id, e, p)
        return
    end
    if p.kind ~= "handle" then
        return
    end
    if p.start then
        p.start = nil
        emit("WPROG", { { "id", id }, { "value", math.floor((p.prog or 0) * 1000 + 0.5) }, { "by", "world" } })
    end
    local v = handleProg(e, p)
    if math.abs(v - (p.prog or 0)) < PROG_STEP then
        return
    end
    if Time() < (p.grace or 0) then
        return -- a replayed turn still on its way
    end
    p.prog = v
    local who = puzzleBy(w, id, e, nil)
    if who ~= "player" then
        holdHandle(w, e) -- a client's copy moved by itself: its return back on?
    end
    if w.role == "client" and who == "player" then
        p.want, p.wantUntil = v, Time() + PROG_WAIT
    end
    emit("WPROG", { { "id", id }, { "value", math.floor(v * 1000 + 0.5) }, { "by", who } })
end
S.puzzleLook = puzzleLook

-- Host: a client's request on a puzzle, done in our game as the player
-- would: a solve fires the output (and stops a plug, whose own hack never
-- ran here); a turn turns the handle. HM-110: that player's stand-in is
-- the activator.
local function puzzleRequest(w, id, e, what, arg, slot)
    local p = w.puz[id]
    if what == "progress" then
        local v = math.max(0, math.min(1000, tonumber(arg) or 0)) / 1000
        turnHandle(e, v, S.standIn(slot))
        return
    end
    S.fireFor(w, e, arg, slot)
    if p.kind == "hack" and arg == "OnHackSuccess" then
        p.stopped = stopPlug(e)
    end
end
S.puzzleRequest = puzzleRequest
end -- puzzles

S.pressOutput = pressOutput
S.applyDoor = applyDoor
S.applyPress = applyPress
S.doorLook = doorLook
S.touchLook = touchLook
S.touchRequest = touchRequest

-- hlamp_wset <id> <flags> <hp|-> <count> <x y z pitch yaw roll|-> [force]:
-- the host's state for an entity, replayed here. It becomes the entity's
-- known state, so it is not reported back. `count` is a button's presses
-- (each new one replayed once), the transform where a door stopped (HM-30).
-- With `force` (HM-41: local drift, or a refused request) every part is
-- applied again, since the game may differ from the state last recorded.
Convars:RegisterCommand("hlamp_wset", function(_, idText, flagsText, hpText, countText, ...)
    local w = W()
    local id = tonumber(idText)
    local flags = tonumber(flagsText) or 0
    local hp = tonumber(hpText)
    local count = tonumber(countText) or 0
    if id == nil then
        return
    end
    local more = { ... }
    local rest, forceText = nil, more[1]
    if more[1] ~= nil and more[1] ~= "-" then
        rest = { tonumber(more[1]), tonumber(more[2]), tonumber(more[3]),
            tonumber(more[4]), tonumber(more[5]), tonumber(more[6]) }
        if rest[6] == nil then
            rest = nil
        end
        forceText = more[7]
    else
        forceText = more[2]
    end
    local old = w.known[id] or { flags = 0 }
    local force = forceText == "force"
    w.known[id] = { flags = flags, hp = hp }
    local e = w.byId[id]
    if not valid(e) then
        if has(flags, WF_REMOVED) and w.weapon ~= nil and w.weapon[id] ~= nil then
            -- HM-111: a found weapon our game lost by itself (drift), which
            -- someone took meanwhile: ours too, as if it had still been here.
            if w.weaponWait ~= nil then
                w.weaponWait[id] = nil
            end
            S.weaponFromHost(w, id)
        end
        return
    end
    w.replaying = true
    local ok, err = pcall(function()
        -- With force (HM-40's repair) an entity the host has gone is removed
        -- even if this game was told so before and kept it.
        if w.role == "client" and has(flags, WF_BROKEN) and not has(old.flags, WF_BROKEN)
            and S.isNade(w.classOf[id]) then
            S.nadeBoom(w, id, e, rest) -- HM-113: the host's grenade exploded
            if not has(flags, WF_REMOVED) then
                w.gone[id] = true
                w.byId[id] = nil
                if w.prop ~= nil then
                    w.prop[id] = nil
                end
                UTIL_Remove(e)
                return
            end
        end
        if has(flags, WF_REMOVED) and (force or not has(old.flags, WF_REMOVED)) then
            w.gone[id] = true
            w.byId[id] = nil
            if w.npc[id] ~= nil or (w.npcDead ~= nil and w.npcDead[id]) then
                -- the host's enemy died (HM-32), unless its health did;
                -- HM-97: a citizen still alive was removed by the map
                S.npcDie(w, id, true)
                -- HM-35: it drops what it carried. HM-113: but what the
                -- host's world has no id for (what a template's enemy
                -- carries) goes: the host's enemy's own, let go, is shared.
                S.dropKids(w, e)
            end
            S.weaponFromHost(w, id) -- HM-91: someone took it; ours too
            UTIL_Remove(e)
            return
        end
        if has(flags, WF_BROKEN) and not has(old.flags, WF_BROKEN) then
            -- A window (func_shatterglass) ignores Break: it is shattered.
            fire(e, w.classOf[id] == "func_shatterglass" and "Shatter" or "Break")
            if w.prop ~= nil and w.prop[id] ~= nil then
                -- A prop breaks here too (its pieces are this game's own);
                -- what is left of it is gone.
                w.gone[id] = true
                w.byId[id] = nil
                w.prop[id] = nil
                return
            end
        end
        if w.door[id] ~= nil then
            S.applyDoor(w, id, e, flags, old.flags, rest, force)
        else
            if force or has(flags, WF_OPEN) ~= has(old.flags, WF_OPEN) then
                fire(e, has(flags, WF_OPEN) and "Open" or "Close")
            end
            if force or has(flags, WF_LOCKED) ~= has(old.flags, WF_LOCKED) then
                fire(e, has(flags, WF_LOCKED) and "Lock" or "Unlock")
            end
        end
        if w.press[id] ~= nil then
            S.applyPress(w, id, e, count, force)
        end
        if w.puz ~= nil and w.puz[id] ~= nil then
            S.applyPuzzle(w, id, e, flags, count, force) -- HM-33
        end
        if hp ~= nil and w.npc[id] ~= nil and w.role == "client" then
            S.npcHealth(w, id, hp) -- kept above the host's (HM-32)
        elseif w.npcDead ~= nil and w.npcDead[id] then
            -- Its death showed already (HM-53): the copy waits, padded, for
            -- the host's removal.
        elseif hp ~= nil and health(e) ~= hp then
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
-- A prop (HM-31) another game simulates is frozen here and placed; its
-- velocity <vx vy vz> is kept for a hand-over (our player takes it).
Convars:RegisterCommand("hlamp_wmove", function(_, idText, x, y, z, p, yw, r, vx, vy, vz)
    local w = W()
    local id = tonumber(idText)
    local e = w.byId[id]
    local t = { tonumber(x), tonumber(y), tonumber(z), tonumber(p), tonumber(yw), tonumber(r) }
    if not valid(e) or t[6] == nil then
        return
    end
    if w.role == "client" then
        -- HM-105: still in the enemy's hand in both games: the host's
        -- hand's motion. Otherwise the host's enemy let go of it (HM-77).
        if S.carryFollow(w, id, e, t) then
            w.pos[id] = t
            return
        end
        S.loosenCarried(w, id) -- HM-77: the host's enemy let go of it
    end
    local pr = w.prop and w.prop[id]
    if pr ~= nil and (pr.mode == "mine" or pr.riding) then
        return -- ours to move, or riding a hand
    end
    if pr ~= nil and w.role == "client" and S.stillTied(pr) then
        -- HM-79: a client's copy still held by its constraints is never
        -- frozen and dragged (a nail locked to its hanging board fought
        -- the board's constraints and flung itself away). HM-107: it plays
        -- the host's samples with motion on (a carousel turning, a sign
        -- swinging), set at each and put to sleep there (S.tieFollow).
        -- A sample further off than its constraints let it go is of a prop
        -- that came loose in the host's game before its LOOSE reached us
        -- (S.tieReach): left until hlamp_wloose unties ours.
        if S.tieReach(e, pr, t) then
            w.replaying = true
            S.tieFollow(w, e, pr, t)
            w.replaying = false
            w.pos[id] = t
        end
        return
    end
    w.replaying = true
    local ok, err = pcall(function()
        if pr ~= nil then
            S.followProp(e, pr, t, { tonumber(vx) or 0, tonumber(vy) or 0, tonumber(vz) or 0 })
        else
            e:SetAbsOrigin(Vector(t[1], t[2], t[3]))
            e:SetAngles(t[4], t[5], t[6])
        end
    end)
    w.replaying = false
    if not ok then
        emit("ERROR", { { "where", "wmove" }, { "what", err } })
    end
    w.pos[id] = t
end, "HLA-MP: place an entity where the host has it", 0)

-- HM-47: an entity of our own game with this class and name, within
-- 16 units of t (as the list's matching, docs/research/chapter.md), that
-- has no id yet; or nil.
S.ownUnbound = function(w, class, name, t)
    local ok, list = pcall(Entities.FindAllByName, Entities, name)
    if not ok or list == nil then
        return nil
    end
    local at = Vector(t[1] or 0, t[2] or 0, t[3] or 0)
    for _, e in ipairs(list) do
        if valid(e) and w.idOf[e] == nil and not w.stripped[e] and e:GetClassname() == class
            and (e:GetAbsOrigin() - at):Length() <= 16 then
            return e
        end
    end
    return nil
end

-- HM-116: a client's copy e of a puzzle or button the host's template made
-- (named `name`) gets that template's wiring from S.MAP_KEYS.wires, which
-- S.fireOut fires. A copy has none of the map's connections: a2_drainage's
-- interactive_wheel2, made when the host's relay_install_wheel2 ran its
-- template, turned in the client's game but left its door
-- (2678_4876_verticaldoor_movelinear) shut. Answers WWIRED id=<id>
-- name=<name> wires=<n> when it has any.
S.wireUp = function(w, id, e, name)
    if name == nil or name == "-" or S.MAP_KEYS.wires == nil then
        return
    end
    local map = mapName()
    if S.wireRows == nil or S.wireRows.map ~= map then
        S.wireRows = { map = map, rows = S.keyLines(S.MAP_KEYS.wires[map]) }
    end
    local r = S.wireRows.rows[name]
    if r == nil then
        return
    end
    local wires = {}
    for i = 2, #r do
        local o, target, input, param, delay =
            string.match(r[i], "^([^,]+),([^,]+),([^,]+),([^,]+),([^,]+)$")
        if o ~= nil then
            table.insert(wires, { out = o, target = target, input = input,
                param = param, delay = tonumber(delay) or 0 })
        end
    end
    if #wires == 0 then
        return
    end
    w.wired = w.wired or {}
    w.wired[e] = wires
    emit("WWIRED", { { "id", id }, { "name", name, 128 }, { "wires", #wires } })
end

-- Fires output `out` of e in this game, from activator act with value v
-- (a string, or nil), as the addon replays a puzzle's or button's output:
-- the entity's own connections, and, for a client's copy of a template's
-- entity (S.wireUp), the template's wiring it lacks. A wire with no param
-- passes the output's value, as the map's connection would (a wheel's
-- Position to its door's SetPosition).
S.fireOut = function(e, out, act, v)
    e:FireOutput(out, act, e, v, 0)
    S.fireWires(e, out, act, v)
end

-- HM-117: a puzzle's solved outputs, whose wiring a copy fires once: the
-- addon's replay (S.fireOut) and the copy's own output, played by our
-- player's hand (puzzleOutput), may both come for the same solve.
S.WIRE_ONCE = { OnHackSuccess = true, OnCompleted = true, OnCompletionA = true }

-- Fires the template's wiring (S.wireUp) of output `out` of a client's copy
-- e, if it has any: what the map's connections would do in the host's game.
S.fireWires = function(e, out, act, v)
    local w = W()
    local wires = w ~= nil and w.wired ~= nil and w.wired[e] or nil
    if wires == nil then
        return
    end
    if S.WIRE_ONCE[out] then
        w.wiredOnce = w.wiredOnce or {}
        local done = w.wiredOnce[e] or {}
        if done[out] then
            return
        end
        done[out] = true
        w.wiredOnce[e] = done
    end
    for _, a in ipairs(wires) do
        if a.out == out then
            local p = (a.param == "-") and (v or "") or S.cueParam(a.param)
            if a.target == "!self" then
                pcall(DoEntFireByInstanceHandle, e, a.input, p, a.delay, act, e)
            elseif a.target == "!activator" then
                if valid(act) then
                    pcall(DoEntFireByInstanceHandle, act, a.input, p, a.delay, act, e)
                end
            else
                pcall(DoEntFire, a.target, a.input, p, a.delay, act, e)
            end
        end
    end
end

-- Makes entity `id` of `class` here (the host's spawn, or HM-40's repair of
-- one this game lost): its model and name when known, at transform t. A
-- client's copy of an enemy sleeps, hidden, drawn by a puppet (HM-32).
-- Returns the entity, or nil.
local function spawnAs(w, id, class, model, t, name)
    -- HM-47: a client whose own game already made it (its template ran
    -- before its list, the host's after) binds that one, which has the
    -- map's wiring (a crank wheel's Position drives its roller door), rather
    -- than making a second, unwired copy. Not an enemy: a client's own
    -- enemies never think (HM-32).
    if w.role == "client" and name ~= nil and name ~= "-" and S.ownUnbound ~= nil
        and not (S.kindOf ~= nil and S.kindOf(class) ~= nil) then
        local own = S.ownUnbound(w, class, name, t)
        if own ~= nil then
            assign(w, own, id)
            w.known[id] = { flags = 0 }
            emit("WBOUND", { { "id", id }, { "class", class }, { "name", name, 128 } })
            return own
        end
    end
    local kv = {
        origin = string.format("%s %s %s", t[1] or 0, t[2] or 0, t[3] or 0),
        angles = string.format("%s %s %s", t[4] or 0, t[5] or 0, t[6] or 0),
    }
    if model ~= nil and model ~= "-" then
        kv.model = model
    end
    if name ~= nil and name ~= "-" then
        kv.targetname = name
    end
    if class == "item_item_crate" then
        -- HM-48: a crate with no ItemClass deletes itself as it spawns. Its
        -- map's contents when the map names it, else an ammo clip.
        local c = S.keyLines(S.MAP_KEYS.crates[mapName()])[name or ""]
        kv.itemclass = c and c[2] or "item_hlvr_clip_energygun"
        kv.itemcount = c and c[3] or "1"
        kv.crateappearance = c and c[4] or "2"
        kv.ammobalancing_removable = c and c[5] or "1"
    end
    if w.role == "client" and S.kindOf ~= nil and S.kindOf(class) ~= nil then
        kv.sleepstate = "3"
        kv.rendermode = "10"
    end
    -- HM-121: a prop_dynamic_override reads back as prop_dynamic, and a
    -- prop_dynamic of a physics model removes itself within 0.2 s (Lamar's
    -- choreo_bread and choreo_bottle, a template's prop_dynamic_override;
    -- HM-120's slat blinds): made as the override, which stays.
    local made = class == "prop_dynamic" and "prop_dynamic_override" or class
    w.replaying = true
    local ok, e = pcall(SpawnEntityFromTableSynchronous, made, kv)
    w.replaying = false
    if ok and valid(e) then
        if w.role == "client" and S.guarded(e) then
            S.guard(e)
        end
        assign(w, e, id)
        w.known[id] = { flags = 0 }
        if w.role == "client" then
            S.wireUp(w, id, e, name)
        end
        if w.role == "client" and S.isNade(class) and w.prop ~= nil and w.prop[id] ~= nil then
            -- HM-113: a grenade the host's enemy let go waits frozen where
            -- it was let go for the host's motion (falling by itself, it
            -- left the host's path before the first sample came). A grenade
            -- has no DisableMotion: its body went on falling under the
            -- samples and showed through between them (a run saw two of 57
            -- samples on the floor 500 units off the path), so it is held
            -- on a still anchor of ours, as an enemy holds the one it
            -- carries, and placed there.
            S.setMotion(e, false)
            pcall(S.nadeHold, e)
            w.prop[id].frozen = true
            w.prop[id].nade = true
            w.prop[id].placedAt = Time()
        end
        return e
    end
    return nil
end

-- hlamp_wspawn <id> <class> <model|-> <x y z pitch yaw roll> <name|->: makes
-- an entity the host's game made. Answers WSPAWNED id=<id> ok=<0|1>.
Convars:RegisterCommand("hlamp_wspawn", function(_, idText, class, model, x, y, z, p, yw, r, name)
    local w = W()
    local id = tonumber(idText)
    if id == nil or class == nil then
        return
    end
    local t = { tonumber(x) or 0, tonumber(y) or 0, tonumber(z) or 0,
        tonumber(p) or 0, tonumber(yw) or 0, tonumber(r) or 0 }
    local e = spawnAs(w, id, class, model, t, name)
    emit("WSPAWNED", { { "id", id }, { "ok", valid(e) and 1 or 0 } })
end, "HLA-MP: make an entity the host's game made", 0)

-- hlamp_wdo <id> remove | fire <output> [slot] | damage <n> | progress
-- <thousandths>: the host
-- applies a client's request in its own game. Not a replay: what changes is
-- reported as usual, and goes to everyone. A door's OnOpen or OnClose is
-- done with its Open or Close input (a locked door stays shut); a touch on
-- a trigger is checked first (touchRequest); anything else fires the output
-- with the asking player's stand-in as its activator (HM-30, HM-110).
Convars:RegisterCommand("hlamp_wdo", function(_, idText, what, arg, slotText, a5, a6)
    local w = W()
    local id = tonumber(idText)
    local e = w.byId[id]
    if not valid(e) then
        return
    end
    local ok, err = pcall(function()
        if what == "remove" and w.role == "host" and S.WEAPON[w.classOf[id] or ""] ~= nil then
            S.weaponByClient(w, id, e) -- HM-91: a client's player picked it up
        elseif what == "remove" and w.prop ~= nil and w.prop[id] ~= nil then
            -- A prop a player broke or took (HM-31): broken here too, and
            -- removed if it doesn't break.
            fire(e, "Break")
            w.breakWait[id] = Time() + 0.5
        elseif what == "remove" then
            UTIL_Remove(e)
        elseif what == "fire" and arg ~= nil and w.door[id] ~= nil then
            if arg == "OnOpen" then
                fire(e, "Open")
            elseif arg == "OnClose" then
                fire(e, "Close")
            end
            w.door[id].cause = Time()
        elseif what == "fire" and arg ~= nil and TOUCH[w.classOf[id] or ""]
            and (arg == "OnStartTouch" or arg == "OnEndTouch"
                or (w.classOf[id] == "trigger_look" and (arg == "OnTrigger" or arg == "OnTimeout"))) then
            S.touchRequest(w, id, e, arg, tonumber(slotText))
        elseif what == "fire" and arg == "OnBreak" and w.classOf[id] == "func_shatterglass" then
            fire(e, "Shatter") -- HM-69: a client's player broke this window
        elseif what == "fire" and arg ~= nil and w.press[id] == arg then
            -- A client's press waits a moment: if the host's button is
            -- pressed meanwhile (or just was), it is the same press, done
            -- once (two players pressing at once).
            w.pressWait[id] = { out = arg, asked = Time(), due = Time() + PRESS_MERGE,
                slot = tonumber(slotText) }
        elseif (what == "fire" or what == "progress") and arg ~= nil
            and w.puz ~= nil and w.puz[id] ~= nil then
            S.puzzleRequest(w, id, e, what, arg, tonumber(slotText)) -- HM-33
        elseif what == "fire" and arg ~= nil then
            S.fireFor(w, e, arg, tonumber(slotText)) -- HM-110: its stand-in the activator
        elseif what == "damage" and w.npc[id] ~= nil then
            S.npcDamage(w, id, e, tonumber(arg) or 0) -- HM-32, HM-56
        elseif what == "swing" and arg ~= nil and w.prop ~= nil and w.prop[id] ~= nil then
            S.swingRequest(w, id, e, arg) -- HM-74
        elseif what == "shot" and w.npc[id] ~= nil then
            -- HM-53: shot <n> <part> <x,y,z> <dx,dy,dz>
            S.npcShot(w, id, e, tonumber(arg) or 0, slotText, a5, a6)
        elseif what == "damage" then
            local n = tonumber(arg) or 0
            local hp = health(e)
            if hp ~= nil then
                e:SetHealth(hp - n)
                if hp - n <= 0 and w.prop ~= nil and w.prop[id] ~= nil then
                    fire(e, "Break") -- SetHealth alone breaks nothing
                end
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
    local d = w.door[id]
    emit("WINFO", {
        { "id", id },
        { "valid", valid(e) and 1 or 0 },
        { "known", k.flags },
        { "hp", valid(e) and (health(e) or "-") or "-" },
        { "class", w.classOf[id] or "-" },
        -- HM-63: removed at map load by rule 4 (a client's makers,
        -- templates, autosaves and random pickers).
        { "stripped", w.stripped[id] and 1 or 0 },
        -- HM-51: story cues reported (host) or played (client) on it.
        { "cues", (w.cueN and w.cueN[id]) or 0 },
        -- HM-69: this game's window broke (its own OnBroken fired).
        { "shattered", (w.shattered and w.shattered[id]) and 1 or 0 },
        -- HM-70: who its break was told as made by, and the activator's class.
        { "shatterby", (w.shatterBy and w.shatterBy[id]) or "-" },
        { "door", d and (d.inner .. (d.locked and "+locked" or "")) or "-" },
        { "at", valid(e) and fmt(transformOf(e)) or "none" },
        { "count", w.count[id] or "-" },
        { "opens", d and (d.opens or 0) or "-" },
        { "mode", (w.prop and w.prop[id]) and w.prop[id].mode or "-" },
        { "frozen", (w.prop and w.prop[id] and w.prop[id].frozen) and 1 or 0 },
        { "rest", (w.prop and w.prop[id]) and fmt(w.prop[id].rest) or "none" },
        { "fixes", (w.prop and w.prop[id]) and w.prop[id].fixes or "-" },
        { "moving", (w.prop and w.prop[id] and w.prop[id].moving) and 1 or 0 },
        { "held", (w.prop and w.prop[id] and w.prop[id].held) and 1 or 0 },
        -- HM-44: still held by a constraint (left to this game's physics).
        { "tied", (w.prop and w.prop[id] and S.stillTied(w.prop[id])) and 1 or 0 },
        -- HM-74: who swings a tied prop now (ours, other or -), and how
        -- often it was set back at the host's rest.
        { "swing", (w.prop and w.prop[id] and w.prop[id].swingBy) or "-" },
        { "tfix", (w.prop and w.prop[id] and w.prop[id].tieFixes) or 0 },
        -- HM-131: a client's tied copy held at the host's rest, motion off,
        -- and how often a held copy was found off it all the same.
        { "thold", (w.prop and w.prop[id] and w.prop[id].tieHeld) and 1 or 0 },
        { "tslip", (w.prop and w.prop[id] and w.prop[id].tieSlips) or 0 },
        -- HM-77: held by an enemy (or its puppet), and parked by this
        -- game (frozen at its rest: it crept off it).
        { "carried", (valid(e) and S.carrier(e) ~= nil) and 1 or 0 },
        { "parked", (w.prop and w.prop[id] and w.prop[id].parked) and 1 or 0 },
        -- HM-33: a puzzle's local state, and a model's animation (what a
        -- puzzle opened: a locker, a powered door).
        { "puz", (w.puz and w.puz[id]) and w.puz[id].kind or "-" },
        { "solved", (w.puz and w.puz[id] and w.puz[id].solved) and 1 or 0 },
        { "on", (w.puz and w.puz[id] and w.puz[id].on) and 1 or 0 },
        -- HM-118: a handle's turn as its game shows it now, not the last
        -- one recorded (a done handle recorded 1 in both games while one
        -- had run back, so the chapter run's compare never saw it).
        -- HM-119: and every prop_animinteractable's, puzzle or not.
        { "prog", S.winfoProg(w, id, e) },
        { "stopped", (w.puz and w.puz[id] and w.puz[id].stopped) and 1 or 0 },
        { "turns", (w.puz and w.puz[id]) and ((w.puz[id].turns or 0) .. "," .. (w.puz[id].lastTurn or "-")) or "-" },
        { "seq", valid(e) and (function()
            local ok, s = pcall(function() return e:GetSequence() end)
            return ok and s ~= nil and tostring(s) or "-"
        end)() or "-", 64 },
    })
end, "HLA-MP: print what the addon knows of an entity", 0)

---------------------------------------------------------------------------
-- The desync repair (HM-40; docs/projects/P-1.md, "Finding and repairing
-- desyncs"). When the host's digest comes, a client's app asks how every
-- shared entity looks in this game now, read from the game, not from what
-- the host said: there or gone, a door open, shut or on its way, a puzzle,
-- a wheel's turn, a button's presses, where a prop rests. The app holds each
-- look against the host's state and has what differs put back.

-- One entity's look, as the WOBS fields.
local function obsOf(w, id)
    local e = w.byId[id]
    if not valid(e) then
        return { { "id", id }, { "ok", 0 } }
    end
    local d = w.door[id]
    local door = "-"
    if d ~= nil then
        if (d.still or 0) < DOOR_STILL then
            door = "m"
        else
            door = ((d.away or 0) > DOOR_AWAY) and "1" or "0"
        end
    end
    local pz = w.puz and w.puz[id]
    local pr = w.prop and w.prop[id]
    local at = "none"
    if pr ~= nil and pr.mode == "host" and not pr.held and not pr.riding
        and not (S.stillTied(pr) and (pr.swingAt ~= nil
            or (pr.followT ~= nil and Time() - pr.followT < 2 * FOLLOW_WAIT))) then
        -- (HM-44: a copy still hanging on its constraints is left out only
        -- while it swings or plays the host's samples, until it settles.
        -- HM-104: settled, its place is compared like any prop's, never
        -- within a 10-degree slack of the host's rest.)
        at = fmt(transformOf(e))
    end
    return {
        { "id", id },
        { "ok", 1 },
        { "door", door },
        { "solved", pz and (pz.solved and 1 or 0) or "-" },
        { "on", pz and (pz.on and 1 or 0) or "-" },
        -- HM-118: the turn the handle shows now.
        { "prog", (pz and pz.kind == "handle") and math.floor(S.handleProg(e, pz) * 1000 + 0.5) or "-" },
        { "count", w.press[id] and (w.count[id] or 0) or "-" },
        { "at", at },
    }
end

local function obsText(fields)
    local parts = {}
    for _, f in ipairs(fields) do
        table.insert(parts, tostring(f[2]))
    end
    return table.concat(parts, " ")
end

-- hlamp_wobs [all]: one WOBS line per shared entity whose look changed
-- since the last pass (every one with `all`), one WUNKNOWN line per entity
-- of a shared class this game made that has no id (made by a script here;
-- each is reported once), then WOBSEND count=<lines> unknown=<n>.
Convars:RegisterCommand("hlamp_wobs", function(_, all)
    local w = W()
    if not w.ready then
        return
    end
    local lines, unknown = 0, 0
    for id, _ in pairs(w.classOf) do
        local fields = obsOf(w, id)
        local text = obsText(fields)
        if all == "all" or w.obsSent[id] ~= text then
            w.obsSent[id] = text
            emit("WOBS", fields)
            lines = lines + 1
        end
    end
    if w.role == "client" then
        local e = Entities:First()
        while e ~= nil do
            if not w.seen[e] then
                w.seen[e] = true
                -- HM-113: what an enemy's copy carries, and an item's own
                -- parts (a grenade's handle), are each game's own while
                -- carried: not reported.
                if listable(e) and w.idOf[e] == nil and not S.enemyItem(e) then
                    unknown = unknown + 1
                    local name = e:GetName()
                    local model = e:GetModelName()
                    emit("WUNKNOWN", {
                        { "i", e:GetEntityIndex() },
                        { "class", e:GetClassname() },
                        { "name", (name ~= nil and name ~= "") and name or "-", 128 },
                        { "model", (model ~= nil and model ~= "") and model or "-", 160 },
                        { "by", (S.byPlayer ~= nil and S.byPlayer(e)) and "player" or "world" },
                    })
                end
            end
            e = Entities:Next(e)
        end
    end
    emit("WOBSEND", { { "count", lines }, { "unknown", unknown } })
end, "HLA-MP: how the shared entities look in this game (desync repair)", 0)

-- hlamp_wrevive <id> [x y z pitch yaw roll]: this game lost shared entity
-- id that the host's still has; make it again (class, model and name it had
-- here) at that transform, or where it last was, with the host's id.
-- HM-82: [class model name] after the transform: what the host's world
-- knows of an id this game never had (a leftover of the matching): our own
-- unbound one near there is bound, else one is made when the model is known.
-- Answers WREVIVED id=<id> ok=<0|1>.
Convars:RegisterCommand("hlamp_wrevive", function(_, idText, x, y, z, p, yw, r, hClass, hModel, hName)
    local w = W()
    local id = tonumber(idText)
    if id == nil then
        return
    end
    if valid(w.byId[id]) then
        emit("WREVIVED", { { "id", id }, { "ok", 1 }, { "why", "there" } })
        return
    end
    local class, model, name = w.classOf[id], w.modelOf[id], w.nameOf[id]
    local t = { tonumber(x), tonumber(y), tonumber(z), tonumber(p), tonumber(yw), tonumber(r) }
    if t[6] == nil then
        t = w.pos[id]
    end
    if class == nil and hClass ~= nil and hClass ~= "-" and t ~= nil then
        class = hClass
        model = (hModel ~= nil and hModel ~= "-") and hModel or nil
        name = (hName ~= nil and hName ~= "-") and hName or nil
        if model == nil and string.sub(class, 1, 5) == "prop_" then
            -- A prop can't be made without its model: only bound.
            local own = name and S.ownUnbound(w, class, name, t)
            if own ~= nil then
                assign(w, own, id)
                w.known[id] = { flags = 0 }
                emit("WBOUND", { { "id", id }, { "class", class }, { "name", name, 128 } })
            end
            emit("WREVIVED", { { "id", id }, { "ok", own ~= nil and 1 or 0 },
                { "why", own ~= nil and "bound" or "unknown" } })
            return
        end
    end
    if class == nil or t == nil then
        emit("WREVIVED", { { "id", id }, { "ok", 0 }, { "why", "unknown" } })
        return
    end
    local e = spawnAs(w, id, class, model, t, name)
    if valid(e) then
        w.gone[id] = nil
        w.obsSent[id] = nil
    end
    emit("WREVIVED", { { "id", id }, { "ok", valid(e) and 1 or 0 }, { "class", class } })
end, "HLA-MP: make a shared entity this game lost again", 0)

-- hlamp_wkill <index>: removes an entity this game made that the host's
-- world doesn't have (from WUNKNOWN). Never one with an id.
Convars:RegisterCommand("hlamp_wkill", function(_, indexText)
    local w = W()
    local i = tonumber(indexText)
    local e = i and EntIndexToHScript(i)
    if valid(e) and w.idOf[e] == nil then
        UTIL_Remove(e)
    end
end, "HLA-MP: remove an entity the host's world doesn't have", 0)

-- hlamp_wdesync <id> open | close | move <dx dy dz> | remove: changes a
-- shared entity in this game behind the sync's back, for HM-40's check:
-- the addon keeps quiet about it (no report, no put-back of its own), so
-- only the desync repair can bring it back. HM-92: <id|name> on | off
-- turns a Combine fence so (and the addon's own record of it, which is all
-- VScript can know of a fence). hlamp_wdesync 0 spawn <class>
-- <model> <x y z>: makes an entity of a shared class without an id.
Convars:RegisterCommand("hlamp_wdesync", function(_, idText, what, a, b, c, d, f)
    local w = W()
    local id = tonumber(idText)
    if what == "spawn" then
        local ok, e = pcall(SpawnEntityFromTableSynchronous, a or "prop_physics", {
            model = (b ~= nil and b ~= "-") and b or nil,
            origin = string.format("%s %s %s", c or 0, d or 0, f or 0),
        })
        emit("WDESYNC", { { "id", 0 }, { "what", "spawn" }, { "ok", (ok and valid(e)) and 1 or 0 },
            { "i", (ok and valid(e)) and e:GetEntityIndex() or "-" } })
        return
    end
    id = id or S.idOrName(w, idText)
    local e = w.byId[id]
    if not valid(e) then
        emit("WDESYNC", { { "id", id or "-" }, { "what", what or "-" }, { "ok", 0 } })
        return
    end
    local done = 1
    if (what == "open" or what == "close") and w.door[id] ~= nil then
        w.door[id].grace = Time() + 1e6 -- unseen by doorLook's reports
        fire(e, "Unlock")
        fire(e, what == "open" and "Open" or "Close")
    elseif what == "move" then
        local t = transformOf(e)
        t = { t[1] + (tonumber(a) or 0), t[2] + (tonumber(b) or 0), t[3] + (tonumber(c) or 0), t[4], t[5], t[6] }
        local pr = w.prop and w.prop[id]
        if pr ~= nil then
            -- Kept there, as if its own rest: propsLook leaves it.
            S.setMotion(e, false)
            pr.rest, pr.frozen, pr.parked, pr.fixes = t, true, true, REST_FIXES
        end
        e:SetAbsOrigin(Vector(t[1], t[2], t[3]))
        e:SetAngles(t[4], t[5], t[6])
        w.pos[id] = t
    elseif (what == "on" or what == "off") and w.puz and w.puz[id] and w.puz[id].kind == "fence" then
        local p = w.puz[id]
        fire(e, what == "on" and "Enable" or "Disable")
        p.on = what == "on"
        p.sent = p.on -- the host: not reported
        p.drift = nil -- a client: not reported as drift
    elseif what == "remove" then
        w.gone[id] = true -- not reported: lost without a word
        w.byId[id] = nil
        UTIL_Remove(e)
    else
        done = 0
    end
    emit("WDESYNC", { { "id", id }, { "what", what or "-" }, { "ok", done } })
end, "HLA-MP: change an entity here behind the sync's back (checks only)", 0)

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
    local spots = { { at = player:EyePosition() } }
    local okA, avatar = pcall(function() return player:GetHMDAvatar() end)
    if okA and valid(avatar) then
        for i = 0, 1 do
            local okH, hand = pcall(function() return avatar:GetVRHand(i) end)
            if okH and valid(hand) then
                table.insert(spots, { at = hand:GetAbsOrigin(), hand = i })
            end
        end
    end
    local best, bestD, bestHand = nil, GRAB_RANGE, nil
    for _, spot in ipairs(spots) do
        local at = spot.at
        local ok, list = pcall(Entities.FindAllByClassnameWithin, Entities, class, at, GRAB_RANGE)
        if ok and list then
            for _, e in ipairs(list) do
                local okN, n = pcall(function() return e:GetName() end)
                if name == nil or name == "" or (okN and n == name) then
                    local d = (e:GetAbsOrigin() - at):Length()
                    if d <= bestD and S.world.idOf[e] then
                        best, bestD, bestHand = e, d, spot.hand
                    end
                end
            end
        end
    end
    return best, bestHand
end
S.grabbed = grabbed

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

-- HM-70: our player's last shot (the game's player_shoot_weapon event).
-- (Fields of S, not locals: the main chunk is near Lua's 200 locals.)
S.SHOT_WINDOW = 0.5 -- seconds from a shot to the window it broke
S.SHOT_SIGHT = 4096 -- units: as far as a client's shot reaches (the host's REACH_SHOT)

S.onShoot = function()
    S.shotAt = Time()
end

-- Whether window e broke just after our player fired, in plain sight of
-- its eyes or a hand (a gun is held out from the head): nothing solid in
-- the way to the window's middle (a trace passes through the pane).
S.shotNear = function(e)
    if S.shotAt == nil or Time() - S.shotAt > S.SHOT_WINDOW then
        return false
    end
    local player = localPlayer()
    if player == nil or not valid(e) then
        return false
    end
    local c = e:GetCenter()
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
    for _, at in ipairs(spots) do
        if (c - at):Length() <= S.SHOT_SIGHT then
            local tr = { startpos = at, endpos = c, mask = 1174421507, ignore = player } -- MASK_SHOT
            pcall(TraceLine, tr)
            if not tr.hit or tr.enthit == e or byPlayer(tr.enthit) then
                return true
            end
        end
    end
    return false
end

-- A client listens for the player's pickups, throws and breaks, and hooks
-- the damage outputs of its entities that have health. Done once per list.
local function watchCauses(w)
    for _, h in ipairs(S.listeners or {}) do
        pcall(StopListeningToGameEvent, h)
    end
    S.listeners = {}
    for ev, fn in pairs({ item_pickup = onPickup, item_released = onRelease, break_prop = onBreak,
        player_shoot_weapon = S.onShoot }) do
        local ok, h = pcall(ListenToGameEvent, ev, fn, nil)
        if ok and h ~= nil then
            table.insert(S.listeners, h)
        end
    end
    local hooked = 0
    for id, e in pairs(w.byId) do
        local hp = health(e)
        local class = w.classOf[id] or ""
        -- HM-48: a func_physbox has no health, yet our player can break it.
        if (hp ~= nil and hp > 0) or class == "func_physbox" then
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
    local ok, err = pcall(function() S.fireOut(e, out, act, nil) end)
    if not ok then
        emit("ERROR", { { "where", "wtest" }, { "what", err } })
    end
end, "HLA-MP: fire an entity's output as the player or the world (checks)", 0)

-- hlamp_wout <id|name> <output>: HM-93, for routes without VR (no hands):
-- our player sets off the entity's output, as a hand would (a training's
-- OnComplete, a headset's OnPutOnHeadset, OnHandsUp). The host (or a game
-- in no session) fires it here, our player the activator; an entity that
-- isn't shared is found by name. A client asks the host, as its player's
-- doing is asked (WEVENT by=player): the host's game runs it for this
-- player's stand-in (HM-110) and what it changes comes back as state; a
-- client's own game doesn't run it (rule 4). Answers WOUT id= out= ok=.
Convars:RegisterCommand("hlamp_wout", function(_, what, out)
    local w = S.world
    local id = tonumber(what)
    local e = nil
    if w ~= nil and id ~= nil then
        e = w.byId[id]
    elseif w ~= nil and what ~= nil then
        for i, n in pairs(w.nameOf) do
            if n == what and valid(w.byId[i]) then
                id, e = i, w.byId[i]
            end
        end
    end
    local client = w ~= nil and w.role == "client"
    if not valid(e) and not client and id == nil and what ~= nil then
        e = Entities:FindByName(nil, what)
    end
    local answer = function(ok)
        emit("WOUT", { { "id", id or what or "-", 64 }, { "out", out or "-", 64 }, { "ok", ok } })
    end
    if not valid(e) or out == nil or string.match(out, "^On[%w_]+$") == nil then
        answer(0)
        return
    end
    if client then
        if id == nil or not w.ready then
            answer(0)
            return
        end
        emit("WEVENT", { { "id", id }, { "out", out }, { "by", "player" } })
    else
        local ok, err = pcall(function() e:FireOutput(out, localPlayer(), e, nil, 0) end)
        if not ok then
            emit("ERROR", { { "where", "wout" }, { "what", err } })
            answer(0)
            return
        end
    end
    answer(1)
end, "HLA-MP: set off an entity's output as our player (routes without VR)", 0)

-- hlamp_wnamed <name>: answers WNAMED name=<name> valid=<0|1> at=<t|none>
-- seq=<sequence|-> for the first entity of that name, listed or not: what a
-- puzzle opened (a locker, a door, a wall taken away) (HM-33, checks).
Convars:RegisterCommand("hlamp_wnamed", function(_, name)
    local e = name and Entities:FindByName(nil, name) or nil
    local seq = "-"
    if valid(e) then
        local ok, s = pcall(function() return e:GetSequence() end)
        if ok and s ~= nil then
            seq = tostring(s)
        end
    end
    emit("WNAMED", {
        { "name", name or "-", 128 },
        { "valid", valid(e) and 1 or 0 },
        { "at", valid(e) and fmt(transformOf(e)) or "none" },
        { "seq", seq, 64 },
    })
end, "HLA-MP: where an entity of this name is and what it plays (checks)", 0)

-- hlamp_wturn <id> <0..1> player|world: turns a wheel or handle in this
-- game as a hand would (its turn, and the Position output that moves what
-- it drives) (HM-33). For checks: without VR no hand can turn one.
Convars:RegisterCommand("hlamp_wturn", function(_, idText, valueText, who)
    local w = W()
    local e = w.byId[tonumber(idText)]
    local v = tonumber(valueText)
    if not valid(e) or v == nil then
        return
    end
    local act = (who == "player") and localPlayer() or nil
    local ok, err = pcall(function()
        fire(e, "SetCompletionValue", string.format("%.3f", math.min(v, 0.999)))
        S.fireOut(e, "Position", act, string.format("%.3f", v))
    end)
    if not ok then
        emit("ERROR", { { "where", "wturn" }, { "what", err } })
    end
end, "HLA-MP: turn a wheel or handle as the player or the world (checks)", 0)

---------------------------------------------------------------------------
-- Physics props (HM-31). Each shared prop has a mode in this game:
--   mine   - this game simulates it: its moves are reported (WMOVE, each
--            look while held or thrown, else 10 a second) and once it has
--            settled where it rests (WREST);
--   host   - (a client) the host's game simulates it: here it rests with
--            motion on, asleep; while the host moves it, it is frozen and
--            follows hlamp_wmove;
--   player - another player's game simulates it: frozen here, following
--            hlamp_wmove, or riding that player's avatar hand (hlamp_wride).
-- The app sets the mode with hlamp_wown, with the exact rest once settled.
-- Our player taking a prop (pickup, glove pull or catch, a push by hand or
-- body) makes it mine at once (VR can't wait) and says WCLAIM; the app asks
-- the host, and if another player was first, hlamp_wown takes it back.
-- A prop that starts moving here by itself (pushed by a frozen copy, or
-- settling) is frozen at once and waits for the host's samples; none within
-- FOLLOW_WAIT and it goes back to its rest. A prop at rest that drifted is
-- put back while asleep (an asleep prop moved stays where it is put).

local function setMotion(e, on)
    local ok = pcall(function()
        if on then
            e:EnableMotion()
        else
            e:DisableMotion()
        end
    end)
    if not ok then
        fire(e, on and "EnableMotion" or "DisableMotion")
    end
end
S.setMotion = setMotion

-- Angles first, then the origin (HM-28: a prop released at its resting
-- angles settles without a jump).
local function setAt(e, t)
    e:SetAngles(t[4], t[5], t[6])
    e:SetAbsOrigin(Vector(t[1], t[2], t[3]))
end

-- A prop's forward and up axes from pitch, yaw and roll (Source's order).
local function axes(t)
    local p, y, r = math.rad(t[4]), math.rad(t[5]), math.rad(t[6])
    local sp, cp, sy, cy, sr, cr = math.sin(p), math.cos(p), math.sin(y), math.cos(y), math.sin(r), math.cos(r)
    return { cp * cy, cp * sy, -sp }, { cr * sp * cy + sr * sy, cr * sp * sy - sr * cy, cr * cp }
end

-- How far apart two orientations are, in degrees. Comparing the three
-- angles one by one is wrong near pitch 90, where the game may give the
-- same turn as another yaw and roll.
local function turnApart(a, b)
    local fa, ua = axes(a)
    local fb, ub = axes(b)
    local worst = 0
    for _, pair in ipairs({ { fa, fb }, { ua, ub } }) do
        local u, v = pair[1], pair[2]
        local dot = u[1] * v[1] + u[2] * v[2] + u[3] * v[3]
        worst = math.max(worst, math.deg(math.acos(math.max(-1, math.min(1, dot)))))
    end
    return worst
end

local function offRest(t, r)
    if t == nil or r == nil then
        return false
    end
    local d = math.sqrt((t[1] - r[1]) ^ 2 + (t[2] - r[2]) ^ 2 + (t[3] - r[3]) ^ 2)
    if d > REST_TOL then
        return true
    end
    return turnApart(t, r) > REST_ANG
end

-- HM-50: whether the host's new rest r is a creep from the last one t (a
-- leaning prop sliding slowly in the host's game), not a real move: within
-- 8 units and 30 degrees.
S.creptTo = function(t, r)
    if t == nil or r == nil then
        return false
    end
    local d = math.sqrt((t[1] - r[1]) ^ 2 + (t[2] - r[2]) ^ 2 + (t[3] - r[3]) ^ 2)
    return d <= 8 and turnApart(t, r) <= 30
end

local function still(a, b)
    if a == nil or b == nil then
        return false
    end
    for k = 1, 3 do
        if math.abs(a[k] - b[k]) > STILL_STEP then
            return false
        end
    end
    for k = 4, 6 do
        if math.abs(wrap(a[k] - b[k])) > STILL_STEP * 2 then
            return false
        end
    end
    return true
end

local function newProp(w, id, e, mode)
    local t = transformOf(e)
    w.prop[id] = {
        mode = mode,
        frozen = false,   -- motion disabled by us
        rest = t,         -- where it rests (the host's, once given)
        fixes = 0,        -- times put back at this rest
        prev = t, prevT = Time(),
        vel = { 0, 0, 0 },
        moving = false, lastMove = 0,
        held = false,     -- our player holds it
        releasedAt = nil, -- our player let go of it (thrown or dropped)
        taken = false,    -- our player took it (claimed) and it hasn't rested since
        sent = nil, sentT = 0,
        placedAt = 0,     -- last sample placed (frozen copies)
        grace = 0,
        riding = false,
        holdSent = false,
        backs = 0,        -- times put back at this rest after no samples came
        parked = false,   -- kept frozen at its rest (it kept moving by itself)
        ties = S.tiesOf ~= nil and S.tiesOf(w, e) or nil, -- HM-44: constraints holding it
    }
end
S.newProp = newProp

local function unride(e, p)
    pcall(function() e:SetParent(nil, "") end)
    p.riding = false
    p.placedAt = Time()
end

-- Our player took prop id: this game simulates it from now on. A take
-- by hand (held, pulled, caught) counts as our player's doing for a while
-- (CAUSE_WINDOW). A take by propsLook (`moved`: it started moving next to
-- our player, or while our player's hit or throw still counted) starts no
-- new window. HM-42: it did, so a prop the host refused and put back that
-- kept wobbling here was taken again and again, each take renewing the
-- window, long after our player had walked away.
-- HM-77: motion back on for a prop this game simulates and had parked
-- (frozen at its rest because it crept off it), put back once more to
-- settle by itself.
S.unparkMine = function(e, p, now)
    p.parked = false
    p.fixes = 0
    if p.frozen then
        p.frozen = false
        setMotion(e, true)
    end
    p.grace = now + GRACE
end

local function takeProp(w, id, moved)
    local p = w.prop and w.prop[id]
    local e = w.byId[id]
    if p == nil or not valid(e) then
        return nil
    end
    if not moved then
        w.cause[id] = Time()
    end
    if p.parked and p.mode == "mine" then
        S.unparkMine(e, p, Time())
    end
    if p.enableAt ~= nil then
        -- it was about to be let go at its rest: let go now
        p.enableAt = nil
        setMotion(e, true)
    end
    if p.mode ~= "mine" then
        if p.riding then
            unride(e, p)
        end
        if p.tieHeld then
            -- HM-131: a tied copy held at the host's rest: ours to move now.
            p.tieHeld = false
            setMotion(e, true)
        end
        if p.frozen then
            setMotion(e, true)
            p.frozen = false
            -- It goes on as it went (the owner's last speed, clamped).
            local v = p.vel
            local sp = math.sqrt(v[1] ^ 2 + v[2] ^ 2 + v[3] ^ 2)
            if sp > THROW_MAX then
                v = { v[1] * THROW_MAX / sp, v[2] * THROW_MAX / sp, v[3] * THROW_MAX / sp }
            end
            if sp > 0 then
                pcall(function() e:ApplyAbsVelocityImpulse(Vector(v[1], v[2], v[3])) end)
            end
        end
        p.mode = "mine"
    end
    p.moving = true
    p.lastMove = Time()
    if not p.taken then
        p.taken = true
        emit("WCLAIM", { { "id", id } })
    end
    return p
end

local function letGo(w, id)
    local p = w.prop and w.prop[id]
    if p == nil then
        return
    end
    S.tieHand(p, false) -- HM-72
    p.held = false
    -- A throw is the player's from the moment it is let go (HM-56: what
    -- it strikes next is followed from then).
    w.cause[id] = Time()
    if S.thrownStart ~= nil then
        local v = p.vel
        S.thrownStart(w, id, (p.mode == "mine" and v ~= nil) and Vector(v[1], v[2], v[3]) or nil)
    end
    if p.mode == "mine" then
        p.releasedAt = Time()
        p.moving = true
        p.lastMove = Time()
    end
    if p.holdSent then
        p.holdSent = false
        emit("WHOLD", { { "id", id }, { "hand", "-" }, { "at", "none" } })
    end
end

S.letGo = letGo

local function idOfIndex(index)
    if index == nil then
        return nil
    end
    local ok, e = pcall(EntIndexToHScript, index)
    if not ok or not valid(e) then
        return nil
    end
    return S.world.idOf[e]
end

local function onPropPickup(data)
    local w = S.world
    local e, hand = S.grabbed(data and data.item, data and data.item_name)
    local id = e and w.idOf[e]
    local p = id and takeProp(w, id)
    if p ~= nil then
        p.held = true
        p.releasedAt = nil
        if hand ~= nil then
            p.holdSent = true
            emit("WHOLD", { { "id", id }, { "hand", hand }, { "at", fmt(transformOf(e)) } })
        end
        S.tieHand(p, true) -- HM-72
    end
end

local function onPropRelease(data)
    local w = S.world
    local e = S.grabbed(data and data.item, data and data.item_name)
    local id = e and w.idOf[e]
    if id ~= nil then
        letGo(w, id)
    end
end

-- A glove pull or catch, or a no-VR `Use` pickup (it lets go at once).
local function onPropTaken(data)
    local w = S.world
    local id = idOfIndex(data and data.entindex)
    local p = id and takeProp(w, id)
    if p ~= nil and not p.held then
        p.releasedAt = Time()
    end
end

-- The host's prop broke: every game breaks it (its pieces are each game's).
local function onHostBreak(data)
    local w = S.world
    local id = idOfIndex(data and data.entindex)
    if id ~= nil and w.prop ~= nil and w.prop[id] ~= nil and w.role == "host" then
        emit("WEVENT", { { "id", id }, { "out", "OnBreak" }, { "by", "world" } })
    end
end

local function setupProps(w)
    w.prop = {}
    S.listTies(w)
    local n, tied = 0, 0
    for id, e in pairs(w.byId) do
        if prefixed(w.classOf[id] or "", MOVING) and valid(e) and not S.parented(e) then
            newProp(w, id, e, w.role == "host" and "mine" or "host")
            n = n + 1
            if w.prop[id].ties ~= nil then
                tied = tied + 1
            end
        end
    end
    for _, h in ipairs(S.propListeners or {}) do
        pcall(StopListeningToGameEvent, h)
    end
    S.propListeners = {}
    local events = {
        item_pickup = onPropPickup, item_released = onPropRelease,
        physgun_pickup = onPropTaken, grabbity_glove_pull = onPropTaken,
        grabbity_glove_catch = onPropTaken,
    }
    if w.role == "host" then
        events.break_prop = onHostBreak
    end
    for ev, fn in pairs(events) do
        local ok, h = pcall(ListenToGameEvent, ev, fn, nil)
        if ok and h ~= nil then
            table.insert(S.propListeners, h)
        end
    end
    emit("WPROPS", { { "count", n }, { "events", #S.propListeners }, { "tied", tied } })
end
S.setupProps = setupProps

-- A frozen copy placed at another game's sample.
S.followProp = function(e, p, t, v)
    p.parked = false
    p.enableAt = nil
    if not p.frozen then
        setMotion(e, false)
        p.frozen = true
    end
    setAt(e, t)
    p.vel = v
    p.placedAt = Time()
    p.prev = t
    p.prevT = Time()
end

-- Back to its rest with motion on (no samples came for a frozen copy).
-- One that keeps moving by itself here (it can't rest where the host's
-- does) is kept frozen at its rest after REST_FIXES tries.
local function putBack(e, p, now)
    if p.rest ~= nil then
        setAt(e, p.rest)
    end
    p.backs = p.backs + 1
    if p.backs > REST_FIXES then
        p.parked = true
        return
    end
    setMotion(e, true)
    -- HM-101: let go asleep, as a rest is set: woken, a copy in a pile
    -- knocks its neighbours (each then frozen and put back in turn).
    fire(e, "Sleep")
    p.frozen = false
    p.grace = now + GRACE
end

-- Whether our player's body or hands are within reach of t.
local function nearPlayer(t)
    local player = localPlayer()
    if player == nil then
        return false
    end
    local at = Vector(t[1], t[2], t[3])
    local spots = { player:GetAbsOrigin(), player:EyePosition() }
    local okA, avatar = pcall(function() return player:GetHMDAvatar() end)
    if okA and valid(avatar) then
        for i = 0, 1 do
            local okH, hand = pcall(function() return avatar:GetVRHand(i) end)
            if okH and valid(hand) then
                table.insert(spots, hand:GetAbsOrigin())
            end
        end
    end
    for _, s in ipairs(spots) do
        if (s - at):Length() <= BODY_REACH then
            return true
        end
    end
    return false
end

-- HM-62 (client): whether one of the host's enemies' puppets touches prop
-- e: the prop's box, grown by PUP_TOUCH, meets the puppet's box. A puppet
-- is moved by setting its place, so it can shove a prop the host's enemy
-- never touched; such a shove is this game's own drift, even next to our
-- player, and is never taken as our player's push.
-- (Fields, not locals: the main chunk may hold at most 200 locals.)
S.nearPuppet = function(w, e)
    local PUP_TOUCH = 12
    if w.npc == nil or next(w.npc) == nil or not valid(e) then
        return false
    end
    -- The prop's box may be turned: a cube around its middle as big as its
    -- longest half side covers it however it lies.
    local okA, c = pcall(function() return e:GetCenter() end)
    local okB, mins = pcall(function() return e:GetBoundingMins() end)
    local okR, maxs = pcall(function() return e:GetBoundingMaxs() end)
    if not (okA and okB and okR) then
        return false
    end
    local r = math.max(math.abs(mins.x), math.abs(mins.y), math.abs(mins.z), math.abs(maxs.x), math.abs(maxs.y),
        math.abs(maxs.z))
    local amin = c - Vector(r, r, r)
    local amax = c + Vector(r, r, r)
    for _, n in pairs(w.npc) do
        local pup = n.puppet
        if valid(pup) then
            local okC, bmin = pcall(function() return pup:GetAbsOrigin() + pup:GetBoundingMins() end)
            local okD, bmax = pcall(function() return pup:GetAbsOrigin() + pup:GetBoundingMaxs() end)
            if okC and okD
                and amin.x - PUP_TOUCH <= bmax.x and amax.x + PUP_TOUCH >= bmin.x
                and amin.y - PUP_TOUCH <= bmax.y and amax.y + PUP_TOUCH >= bmin.y
                and amin.z - PUP_TOUCH <= bmax.z and amax.z + PUP_TOUCH >= bmin.z then
                return true
            end
        end
    end
    return false
end

-- HM-101 (client): whether our player's own body or hands touch prop e:
-- the prop's box (a cube around its middle, as in S.nearPuppet) grown by
-- S.TOUCH_ROOM meets our player's hull, or a small box at a VR hand. Only
-- contact counts; a prop that merely starts moving near our player (once
-- within 72 units, BODY_REACH) is not taken as its push.
S.TOUCH_ROOM = 4  -- units between the prop's box and our player's body that still count as touching
S.HAND_BOX = 4    -- half size of the box at a VR hand
S.HURT_QUIET = 2  -- seconds after an enemy hit our player in which nothing it touches is its push
S.touchesUs = function(e)
    local player = localPlayer()
    if player == nil or not valid(e) then
        return false
    end
    local okA, c = pcall(function() return e:GetCenter() end)
    local okB, mins = pcall(function() return e:GetBoundingMins() end)
    local okR, maxs = pcall(function() return e:GetBoundingMaxs() end)
    if not (okA and okB and okR) then
        return false
    end
    local r = math.max(math.abs(mins.x), math.abs(mins.y), math.abs(mins.z), math.abs(maxs.x), math.abs(maxs.y),
        math.abs(maxs.z)) + S.TOUCH_ROOM
    local boxes = {}
    local okP, pmin = pcall(function() return player:GetAbsOrigin() + player:GetBoundingMins() end)
    local okQ, pmax = pcall(function() return player:GetAbsOrigin() + player:GetBoundingMaxs() end)
    if okP and okQ then
        table.insert(boxes, { pmin, pmax })
    end
    local okV, avatar = pcall(function() return player:GetHMDAvatar() end)
    if okV and valid(avatar) then
        local hb = Vector(S.HAND_BOX, S.HAND_BOX, S.HAND_BOX)
        for i = 0, 1 do
            local okH, hand = pcall(function() return avatar:GetVRHand(i) end)
            if okH and valid(hand) then
                local h = hand:GetAbsOrigin()
                table.insert(boxes, { h - hb, h + hb })
            end
        end
    end
    for _, b in ipairs(boxes) do
        local bmin, bmax = b[1], b[2]
        if c.x - r <= bmax.x and c.x + r >= bmin.x and c.y - r <= bmax.y and c.y + r >= bmin.y
            and c.z - r <= bmax.z and c.z + r >= bmin.z then
            return true
        end
    end
    return false
end

-- HM-101 (client): what started a resting copy of a host-owned prop moving
-- here, by explicit causes only. Returns the cause and whether it is our
-- player's push (to be claimed):
-- - "player": our player held, pulled, caught, hit or threw it lately
--   (S.causedBy, from its own input);
-- - "touch": our player's body or hands touch it (S.touchesUs), while it
--   is up, not just moved by HLA-MP, not hit by an enemy lately, and no
--   enemy's puppet touches the prop;
-- - anything else is this game's own drift: "moved" (our player was just
--   teleported: a checkpoint, a respawn), "down" (our player is down),
--   "hurt" (an enemy hit our player lately: the attack, not our push),
--   "puppet" (an enemy's puppet touches the prop) or "world" (nothing of
--   ours touches it).
S.stirCause = function(w, id, e)
    if S.causedBy(id) then
        return "player", true
    end
    if S.justMoved() then
        return "moved", false
    end
    if S.downAt ~= nil then
        return "down", false
    end
    if S.hurtAt ~= nil and Time() - S.hurtAt < S.HURT_QUIET then
        return "hurt", false
    end
    if S.nearPuppet(w, e) then
        return "puppet", false
    end
    if S.touchesUs(e) then
        return "touch", true
    end
    return "world", false
end

-- HM-101 (client): logs what this game decided about a local move of a
-- prop it doesn't own: WSTIR id=<id> by=<cause> did=<claim|frozen|back|
-- parked|swing> at=<where it was>. Counted per cause in w.stirs.
S.stir = function(w, id, by, did, t)
    w.stirs = w.stirs or {}
    w.stirs[by] = (w.stirs[by] or 0) + 1
    emit("WSTIR", { { "id", id }, { "by", by }, { "did", did }, { "at", t and fmt(t) or "-" } })
end

-- A copy set at its rest can wake and slide a little (on a slope it may
-- start sliding when its motion is turned back on). That is only settling:
-- it is put back at the rest once still, and never becomes a new rest.
local function drifting(p, t, now)
    if p.held or p.taken or p.rest == nil or p.restSetAt == nil or now - p.restSetAt > DRIFT_TIME then
        return false
    end
    local r = p.rest
    return math.sqrt((t[1] - r[1]) ^ 2 + (t[2] - r[2]) ^ 2 + (t[3] - r[3]) ^ 2) <= DRIFT_UNITS
end

-- HM-44: props held by a constraint. a2_pistol's nailed boards hang on
-- phys_genericconstraints (board to wall, nail to board); a nail or board
-- frozen, set 0.2 units off and let go breaks them (seen in a plain game),
-- and their OnBreak outputs drop or break the board in that game only. So
-- while a prop's constraints hold, no game freezes, parks or puts it back
-- frozen. HM-107: its motion is still the host's: the host sends it while
-- it moves (S.tiedStream) and a client's copy is set at each sample with
-- motion on (S.tieFollow), then at the rest. Once they are gone (the board fell or was
-- pulled off) it is an ordinary prop again. HM-79: a client's copy is
-- broken loose only when the host says its prop came loose (LOOSE in its
-- state, hlamp_wloose); a host's rest far from where a tied copy hangs
-- puts the copy back there on its constraints, never breaks them.
-- (Fields, not locals: the main chunk may hold at most 200 locals.)
S.TIE_CLASSES = {
    "phys_genericconstraint", "phys_constraint", "phys_hinge", "phys_ballsocket",
    "phys_slideconstraint", "phys_lengthconstraint", "phys_pulleyconstraint",
    "phys_ragdollconstraint", "phys_spring",
}
S.TIE_MARGIN = 2 -- units outside a prop's box a constraint may be and still hold it
-- HM-104: no slack for a tied prop's rest: a host's own is sent whenever it
-- settles anywhere else, and a client's copy is set at the host's whenever
-- it is off it (REST_TOL, REST_ANG), as any prop's.

-- The constraints of this map, once a map (setupProps).
S.listTies = function(w)
    w.tieList = {}
    for _, class in ipairs(S.TIE_CLASSES) do
        local ok, found = pcall(function() return Entities:FindAllByClassname(class) end)
        if ok and found ~= nil then
            for _, c in ipairs(found) do
                table.insert(w.tieList, c)
            end
        end
    end
end

-- The constraints whose place is in or next to e's box (in e's own frame,
-- so a long board's box fits it however it hangs), or nil.
S.tiesOf = function(w, e)
    if w.tieList == nil or #w.tieList == 0 or not valid(e) then
        return nil
    end
    local okB, mins = pcall(function() return e:GetBoundingMins() end)
    local okR, maxs = pcall(function() return e:GetBoundingMaxs() end)
    if not (okB and okR) then
        return nil
    end
    local t = transformOf(e)
    if t == nil then
        return nil
    end
    -- e's axes: forward, left (up x forward) and up.
    local f, u = axes(t)
    local lf = { u[2] * f[3] - u[3] * f[2], u[3] * f[1] - u[1] * f[3], u[1] * f[2] - u[2] * f[1] }
    local m = S.TIE_MARGIN
    local ties = nil
    for _, c in ipairs(w.tieList) do
        if valid(c) then
            local o = c:GetAbsOrigin()
            local d = { o.x - t[1], o.y - t[2], o.z - t[3] }
            local l = {
                x = d[1] * f[1] + d[2] * f[2] + d[3] * f[3],
                y = d[1] * lf[1] + d[2] * lf[2] + d[3] * lf[3],
                z = d[1] * u[1] + d[2] * u[2] + d[3] * u[3],
            }
            if l.x >= mins.x - m and l.x <= maxs.x + m
                and l.y >= mins.y - m and l.y <= maxs.y + m
                and l.z >= mins.z - m and l.z <= maxs.z + m then
                ties = ties or {}
                table.insert(ties, c)
            end
        end
    end
    return ties
end

-- Whether prop record p is still held: any of its constraints left (a
-- broken constraint is removed). Once none is, it never is again.
-- HM-79: constraints gone by themselves (not S.untie) mark p.cameLoose,
-- which the game that decides reports (WLOOSE, propsLook).
S.stillTied = function(p)
    if p.ties == nil then
        return false
    end
    for _, c in ipairs(p.ties) do
        if valid(c) then
            return true
        end
    end
    p.ties = nil
    p.cameLoose = true
    return false
end

-- HM-63: a client's tied copy whose host's prop came loose (the host's
-- break-or-fall pick dropped it, or the host's board was pulled off; HM-79:
-- only on the host's word, hlamp_wloose, never from where it rests): its
-- constraints are broken here too, before it is set where the host's is,
-- so it doesn't hang on (or get torn apart by) constraints the host's game
-- no longer has. Break fires their OnBreak wiring here as in the host's
-- game (the nail pops, relay_removed_board).
-- HM-72: emits WUNTIE id=<id> ties=<n broken>.
S.untie = function(p, id)
    local n = 0
    for _, c in ipairs(p.ties or {}) do
        if valid(c) then
            fire(c, "Break")
            n = n + 1
        end
    end
    p.ties = nil
    emit("WUNTIE", { { "id", id or "-" }, { "ties", n } })
end

-- HM-74: a tied prop that swings on its constraints (a hinged lid, a
-- hanging sign) and settles somewhere new. Its pose is the host's state
-- like any prop's; only freezing it is left out (HM-44). The swing is
-- along its constraints, so setting a copy there holds.
-- - Host: the new pose is its rest (WREST ... tied=1), for everyone.
-- - Client, swung by our player (held, hit or thrown lately, or our
--   player's body within reach and no enemy's puppet touching it): asked of
--   the host (WSWING id=<id> at=<t>), which sets its own there.
-- - Client, swung by anything else (a puppet's shove, an avatar, a prop):
--   set back at the host's rest every time it settles off it (HM-131: no
--   REST_FIXES cap), then held there with motion off (S.tieKeep).
-- Returns where the prop is now. While it moves, p.swingAt is when it last
-- moved and p.swingBy who moved it ("ours" or "other"), from its first move.
S.tiedLook = function(w, id, e, p, t, isStill, now)
    if w.role == "client" and p.followT ~= nil and now - p.followT < FOLLOW_WAIT then
        -- HM-107: moved by the host's samples (S.tieFollow), not swung here.
        p.swingAt, p.swingBy, p.swingCause = nil, nil, nil
        return t
    end
    if not isStill then
        p.swingAt = now
        -- Our player's push counts whenever it comes while the prop moves.
        if p.swingBy ~= "ours" then
            -- HM-101: by explicit causes only (S.stirCause), never by distance.
            local by, ours = S.stirCause(w, id, e)
            p.swingBy = ours and "ours" or (p.swingBy or "other")
            p.swingCause = ours and by or (p.swingCause or by)
        end
        return t
    end
    if p.swingAt == nil or now - p.swingAt < SETTLE then
        return t
    end
    local by = p.swingBy
    local cause = p.swingCause or "world"
    p.swingAt, p.swingBy, p.swingCause = nil, nil, nil
    if w.role ~= "client" and p.tieSent ~= nil then
        -- HM-107: its motion went out (S.tiedStream): where it settled is
        -- the rest whenever it isn't exactly the last one, for everyone.
        p.tieSent = nil
        if p.mode == "mine" and (p.rest == nil or fmt(t) ~= fmt(p.rest)) then
            p.rest = t
            p.fixes = 0
            emit("WREST", { { "id", id }, { "at", fmt(t) }, { "tied", 1 } })
        end
        return t
    end
    if w.role ~= "client" then
        -- HM-104: where the host's own settled is the rest whenever it
        -- isn't exactly the last one sent (after quantising), never
        -- within a slack of it: a locker door that swung on 9.7 degrees
        -- past its rest sent nothing, and every client's stayed behind.
        if p.mode == "mine" and (p.rest == nil or fmt(t) ~= fmt(p.rest)) then
            p.rest = t
            p.fixes = 0
            emit("WREST", { { "id", id }, { "at", fmt(t) }, { "tied", 1 } })
        end
        return t
    end
    -- HM-104: a client's copy is at the host's rest only when it is
    -- there (REST_TOL, REST_ANG), never within a 10-degree slack of it.
    if p.rest == nil or not offRest(t, p.rest) then
        return t
    end
    if by == "ours" then
        -- Taken as the new rest here until the host answers (its rest, or
        -- its state again if it refuses).
        p.rest = t
        p.tieFixes = 0
        w.swings = (w.swings or 0) + 1
        S.stir(w, id, cause, "swing", t)
        emit("WSWING", { { "id", id }, { "at", fmt(t) } })
    else
        -- HM-131: every time, no REST_FIXES cap: S.tieKeep then holds it
        -- there with its motion off, so nothing pulls it off again.
        p.tieFixes = (p.tieFixes or 0) + 1
        S.stir(w, id, cause, "back", t)
        w.replaying = true
        pcall(function() setAt(e, p.rest) end)
        w.replaying = false
        fire(e, "Sleep") -- HM-104: stays there, as in S.swingTo
        w.corrected = w.corrected + 1
        w.swungBack = (w.swungBack or 0) + 1
        return p.rest
    end
    return t
end

-- HM-74 (host): hlamp_wdo <id> swing <x,y,z,p,y,r>: a client's player
-- swung its copy of tied prop id there. Ours is set there too (motion on)
-- and that is the new rest, for everyone (WREST tied=1). A prop that is no
-- longer tied here, or is held or moving, is left: its own rest follows.
-- Answers WSWUNG id=<id> ok=<0|1>.
S.swingRequest = function(w, id, e, text)
    local p = w.prop[id]
    local r = {}
    for v in string.gmatch(text, "[^,]+") do
        table.insert(r, tonumber(v))
    end
    local ok = #r == 6 and S.stillTied(p) and p.mode == "mine"
        and not (p.held or p.taken or p.frozen or p.riding)
    if ok then
        w.replaying = true
        pcall(function() setAt(e, r) end)
        w.replaying = false
        p.rest = r
        p.fixes = 0
        p.swingAt, p.swingBy = nil, nil
        p.prev = r
        emit("WREST", { { "id", id }, { "at", fmt(r) }, { "tied", 1 } })
    end
    emit("WSWUNG", { { "id", id }, { "ok", ok and 1 or 0 } })
end

-- HM-74: a client's tied copy set at the host's pose r (a swing the host's
-- game had, or the desync repair): motion stays on, nothing frozen.
S.swingTo = function(w, e, p, r)
    w.replaying = true
    pcall(function() setAt(e, r) end)
    w.replaying = false
    -- HM-104: put to sleep there, as a sample is (S.tieFollow): awake, a
    -- padlock set at the host's rest sagged 2.4 degrees off it again on
    -- this game's constraint, every repair.
    fire(e, "Sleep")
    p.prev = r
    p.prevT = Time()
    p.rest = r
    p.swingAt, p.swingBy = nil, nil
    p.tieFixes = 0
end

-- HM-131 (client): a host-owned tied prop at rest is not simulated here
-- (P-1's ownership rule). Set back at the host's rest and put to sleep, a
-- copy still sagged on this game's constraint, which pulls it every frame:
-- 0.1 to 0.7 units or degrees off for a nail, a picture or a fridge door,
-- and REST_FIXES set-backs a rest ran out. So once it is still, it is held
-- at the host's rest with its motion off (the constraint can't pull it):
-- - set there once each new rest (S.swingTo keeps it held and sets it at
--   the next rest; nothing else moves it);
-- - motion on again when the host's samples start (S.tieFollow), when our
--   player takes it (takeProp: a grab, a glove pull, a hit), when our
--   player's hands come within reach (so a hand can push it, HM-74's
--   WSWING), when the host says it came loose (hlamp_wloose) or when its
--   constraints are gone here;
-- - held again at the rest once it is still and none of those holds.
-- p.tieHeld says it is held; p.tieSlips counts the times a held copy was
-- found off its rest all the same (a bug: something turned its motion on)
-- and set back. Returns where the prop is now.
S.tieHold = function(w, e, p, r)
    w.replaying = true
    pcall(function()
        setMotion(e, false)
        setAt(e, r)
    end)
    w.replaying = false
    p.tieHeld = true
    p.prev = r
    p.prevT = Time()
end

S.tieLetGo = function(e, p)
    if p.tieHeld then
        p.tieHeld = false
        setMotion(e, true)
        fire(e, "Sleep") -- not moving until something moves it
    end
end

-- Whether our player's hands are within reach of t (BODY_REACH). Not the
-- body: a player standing by a picture on a wall doesn't push it.
S.handsNear = function(t)
    local player = localPlayer()
    if player == nil then
        return false
    end
    local okA, avatar = pcall(function() return player:GetHMDAvatar() end)
    if not okA or not valid(avatar) then
        return false
    end
    local at = Vector(t[1], t[2], t[3])
    for i = 0, 1 do
        local okH, hand = pcall(function() return avatar:GetVRHand(i) end)
        if okH and valid(hand) and (hand:GetAbsOrigin() - at):Length() <= BODY_REACH then
            return true
        end
    end
    return false
end

S.tieKeep = function(w, e, p, t, isStill, now)
    if p.rest == nil then
        return t
    end
    if (p.followT ~= nil and now - p.followT < FOLLOW_WAIT) or S.handsNear(t) then
        S.tieLetGo(e, p)
        return t
    end
    if not p.tieHeld then
        if isStill and p.swingAt == nil then
            S.tieHold(w, e, p, p.rest)
            return p.rest
        end
        return t
    end
    if offRest(t, p.rest) then
        p.tieSlips = (p.tieSlips or 0) + 1
        S.tieHold(w, e, p, p.rest)
        w.corrected = w.corrected + 1
        return p.rest
    end
    return t
end

-- HM-107 (host): a tied prop that keeps moving on its constraints (the
-- playground carousel a phys_thruster turns, a swinging sign, a lid mid
-- swing) is the host's motion like any moving prop's: sent every
-- PROP_SLOW once it is a step (MOVE_STEP, TURN_STEP) from the last pose
-- sent, or from its rest, and every KEEP_SENT while it keeps moving. A
-- sway within a step of its rest sends nothing. p.tieSent is the last
-- pose sent until it settles (S.tiedLook, or no step for FOLLOW_WAIT);
-- then where it settled is the rest whenever it isn't exactly the last.
S.tiedStream = function(p, id, t, dt, isStill, now, moves)
    if dt > 0 and dt < 0.2 and p.prev ~= nil then
        p.vel = { (t[1] - p.prev[1]) / dt, (t[2] - p.prev[2]) / dt, (t[3] - p.prev[3]) / dt }
    else
        p.vel = { 0, 0, 0 }
    end
    if p.tieSent ~= nil and isStill and now - p.sentT >= FOLLOW_WAIT then
        -- No step for FOLLOW_WAIT: settled. S.tiedLook does this for a
        -- swing; this is for a slow creep (under 6 degrees a second each
        -- look is still, so it never counted as a swing): a1_intro_world_2's
        -- carousel, slowing down, crept 30 degrees past its rest and
        -- stayed there with no new rest sent.
        p.tieSent = nil
        if p.rest == nil or fmt(t) ~= fmt(p.rest) then
            p.rest = t
            p.fixes = 0
            emit("WREST", { { "id", id }, { "at", fmt(t) }, { "tied", 1 } })
        end
        return
    end
    -- HM-104: a creep under a step (MOVE_STEP, TURN_STEP) sends no sample,
    -- so it never settles above; once it has been still FOLLOW_WAIT off its
    -- rest (REST_TOL, REST_ANG), where it is is the rest.
    if not isStill then
        p.tieStillT = nil
    elseif p.tieSent == nil then
        p.tieStillT = p.tieStillT or now
        if now - p.tieStillT >= FOLLOW_WAIT and p.rest ~= nil and offRest(t, p.rest) then
            p.rest = t
            p.fixes = 0
            emit("WREST", { { "id", id }, { "at", fmt(t) }, { "tied", 1 } })
            return
        end
    end
    if now - p.sentT < PROP_SLOW - PROP_FAST / 2 then
        return
    end
    if moved(t, p.tieSent or p.rest)
        or (p.tieSent ~= nil and not isStill and now - p.sentT >= S.KEEP_SENT) then
        p.tieSent = t
        p.sentT = now
        table.insert(moves, string.format("%d:%s,%.0f,%.0f,%.0f,0", id, fmt(t),
            p.vel[1], p.vel[2], p.vel[3]))
    end
end

-- HM-107 (client): the host's sample of a prop our game still holds on its
-- constraints. Set there with motion on, never frozen (frozen and dragged,
-- a nail locked to its hanging board fought the board's constraints and
-- flung itself away, HM-79), and put to sleep there so its own speed
-- doesn't carry it on: the host's samples move it, not this game's
-- physics. The pose is the host's along the same constraints, so they
-- hold. Its swing isn't ours to report while samples come (S.tiedLook).
S.tieFollow = function(w, e, p, t)
    if p.frozen or p.tieHeld then
        -- HM-131: a copy held at its rest plays the samples with motion on.
        setMotion(e, true)
        p.frozen = false
        p.tieHeld = false
    end
    p.parked = false
    p.enableAt = nil
    pcall(function() setAt(e, t) end)
    fire(e, "Sleep")
    local now = Time()
    p.followT = now
    p.swingAt, p.swingBy, p.swingCause = nil, nil, nil
    p.prev = t
    p.prevT = now
end

-- HM-107: whether the host's sample t is where tied copy e could be on its
-- constraints: within the prop's own size (its box's diagonal, plus
-- S.TIE_MARGIN each way) of its rest, as its constraints are in or next to
-- its box. A carousel turns in place and a lid swings within its size; a
-- nail that fell off its board is soon further.
S.tieReach = function(e, p, t)
    if p.rest == nil then
        return true
    end
    if p.tieSize == nil then
        local ok, size = pcall(function()
            local a, b = e:GetBoundingMins(), e:GetBoundingMaxs()
            return math.sqrt((b.x - a.x) ^ 2 + (b.y - a.y) ^ 2 + (b.z - a.z) ^ 2)
        end)
        p.tieSize = (ok and size or 0) + 2 * S.TIE_MARGIN
    end
    local r = p.rest
    return math.sqrt((t[1] - r[1]) ^ 2 + (t[2] - r[2]) ^ 2 + (t[3] - r[3]) ^ 2) <= p.tieSize
end

-- HM-76: seconds after which a moving prop is sent again even if it moved
-- less than a step (half of FOLLOW_WAIT). (A field: the main chunk may hold
-- at most 200 locals.)
S.KEEP_SENT = 0.5

-- HM-75: a prop this game simulates that fell out of the world (through
-- the floor: a2_hideout's headcrab landed on a piece of debris lying a
-- unit deep in the floor, and it dropped through into the void) is put
-- back at its last rest, asleep, and that rest is sent again, so every
-- game has it there. It counts as fallen once it is falling (FALL_SPEED
-- units a second down), FALL_DEPTH units below its rest, and a trace
-- straight down from it meets nothing at all: nothing would ever catch
-- it. A prop that falls somewhere real always has something below it.
-- Looked at every FALL_LOOK seconds a prop is falling.
S.FALL_DEPTH = 64
S.FALL_SPEED = 100
S.FALL_LOOK = 0.25
S.FALL_TRACE = 32768
S.fellOut = function(w, id, e, p, t, now)
    if p.rest == nil or p.vel == nil or p.vel[3] > -S.FALL_SPEED
        or t[3] > p.rest[3] - S.FALL_DEPTH or now < (p.fallLook or 0) then
        return false
    end
    p.fallLook = now + S.FALL_LOOK
    local at = Vector(t[1], t[2], t[3])
    local tr = { startpos = at, endpos = at - Vector(0, 0, S.FALL_TRACE), mask = 1174421507, ignore = e } -- MASK_SHOT
    local ok = pcall(TraceLine, tr)
    -- Only a trace that ran and went all the way counts (one that could
    -- not run says nothing).
    if not ok or tr.hit or tr.fraction == nil or tr.fraction < 0.999 then
        return false
    end
    setMotion(e, false)
    w.replaying = true
    pcall(function() setAt(e, p.rest) end)
    w.replaying = false
    p.enableAt = now + 2 * PROP_FAST -- motion back on there, asleep
    p.moving = false
    p.releasedAt = nil
    p.vel = { 0, 0, 0 }
    p.fixes = 0
    p.sent = p.rest
    p.sentT = now
    w.fell = (w.fell or 0) + 1
    -- A last sample at the rest, still, so a copy playing back the fall
    -- ends there (the rest itself is no news: it is the one it had).
    emit("WMOVE", { { "list", string.format("%d:%s,0,0,0,0", id, fmt(p.rest)), 4000 } })
    emit("WFELL", { { "id", id }, { "at", fmt(t) }, { "rest", fmt(p.rest) } })
    emit("WREST", { { "id", id }, { "at", fmt(p.rest) } })
    return true
end

-- HM-77 (host): a prop an enemy held and has let go (it died, or its
-- animation dropped it) is a shared prop from now on: moving, so it is
-- sent as it falls and its rest goes out once it settles.
S.carriedTick = function(w, now)
    for id, e in pairs(w.carried) do
        if not valid(e) or w.byId[id] ~= e then
            w.carried[id] = nil
        elseif S.carrier(e) == nil and not S.parented(e) then
            w.carried[id] = nil
            if w.riders ~= nil then
                w.riders[id] = nil -- HM-108: let go, a shared prop now
            end
            if w.prop[id] == nil then
                newProp(w, id, e, "mine")
                local p = w.prop[id]
                p.moving = true
                p.lastMove = now
                p.releasedAt = now
                w.dropped = (w.dropped or 0) + 1
            end
        end
    end
end

-- HM-105 (host): a prop an enemy holds moves with the enemy's hand as it
-- idles (a2_headcrabs_tunnel's leaning zombie's bottle turned up to 10
-- degrees), and that motion is the host's like any moving prop's (P-1: the
-- host's state): sent every PROP_SLOW once it is CARRY_MOVE units or
-- CARRY_TURN degrees from the last pose sent, and every CARRY_KEEP seconds
-- even when still, so a client whose ids came later has it too. A
-- client's copy, in the puppet's hand, is set at each sample as its app
-- plays them back (hlamp_wmove, S.carryFollow). The steps are well under
-- the chapter run's 1 unit or degree (LATE_SAME), so a pose between
-- samples is never further off than that.
S.CARRY_MOVE = 0.25
S.CARRY_TURN = 0.25
S.CARRY_KEEP = 1.0
S.carriedStream = function(w, now, moves)
    w.carrySent = w.carrySent or {}
    for id, s in pairs(w.carrySent) do
        if w.carried[id] == nil then
            w.carrySent[id] = nil -- let go: a shared prop now (S.carriedTick)
        end
    end
    for id, _ in pairs(w.riderSent or {}) do
        if w.carried[id] == nil then
            w.riderSent[id] = nil -- HM-108: let go, or gone
        end
    end
    for id, e in pairs(w.carried) do
        local s = w.carrySent[id]
        if w.riders ~= nil and w.riders[id] then
            S.riderSample(w, id, e, now, moves) -- HM-108
        elseif s == nil or now - s.at >= PROP_SLOW - PROP_FAST / 2 then
            local t = transformOf(e)
            if t ~= nil and (s == nil or now - s.at >= S.CARRY_KEEP
                or math.sqrt((t[1] - s.t[1]) ^ 2 + (t[2] - s.t[2]) ^ 2 + (t[3] - s.t[3]) ^ 2) > S.CARRY_MOVE
                or turnApart(t, s.t) > S.CARRY_TURN) then
                w.carrySent[id] = { t = t, at = now }
                table.insert(moves, string.format("%d:%s,0,0,0,0", id, fmt(t)))
            end
        end
    end
end

-- HM-108 (host): a prop riding something (S.rides). Each client's copy
-- stands alone, a host prop like any other: it plays these samples back
-- and, with none for FOLLOW_WAIT, goes back to its rest. So the motion is
-- sent as HM-105's is (every PROP_SLOW once CARRY_MOVE or CARRY_TURN from
-- the last sample), and once it has gone SETTLE without one, its pose
-- there is its rest (WREST, as a settled prop's) whenever it is off the
-- last rest sent: never a keep-alive sample, which would wake the copy.
S.riderSample = function(w, id, e, now, moves)
    w.riderSent = w.riderSent or {}
    local s = w.riderSent[id]
    local t = transformOf(e)
    if t == nil then
        return
    end
    if s == nil or (now - s.at >= PROP_SLOW - PROP_FAST / 2
        and (math.sqrt((t[1] - s.t[1]) ^ 2 + (t[2] - s.t[2]) ^ 2 + (t[3] - s.t[3]) ^ 2) > S.CARRY_MOVE
            or turnApart(t, s.t) > S.CARRY_TURN)) then
        -- (The first look sends one too: it may have moved since its
        -- WSPAWN, before its id came back. No rest is sent yet.)
        w.riderSent[id] = { t = t, at = now, rest = s and s.rest }
        table.insert(moves, string.format("%d:%s,0,0,0,0", id, fmt(t)))
    elseif now - s.at >= SETTLE and (s.rest == nil or offRest(t, s.rest)) then
        s.t = t
        s.at = now
        s.rest = t
        -- A last sample there, then the rest (as S.fellOut does).
        emit("WMOVE", { { "list", string.format("%d:%s,0,0,0,0", id, fmt(t)), 4000 } })
        emit("WREST", { { "id", id }, { "at", fmt(t) } })
    end
end

-- HM-105 (client): the host's sample of a prop this game still has in an
-- enemy's puppet's hand: set there (the puppet keeps holding it, so
-- between samples it stays with the puppet). True when it was; false when
-- it isn't held here any more (the enemy died), or the sample is further
-- than CARRY_REACH from where it was handed to the puppet: the host's
-- enemy let go of it and it is falling (S.loosenCarried then).
S.CARRY_REACH = 16
S.carryFollow = function(w, id, e, t)
    if w.carried == nil or w.carried[id] ~= e or S.carrier(e) == nil then
        return false
    end
    w.carryHome = w.carryHome or {}
    local home = w.carryHome[id] or transformOf(e)
    if home == nil then
        return false
    end
    w.carryHome[id] = home
    if math.sqrt((t[1] - home[1]) ^ 2 + (t[2] - home[2]) ^ 2 + (t[3] - home[3]) ^ 2) > S.CARRY_REACH then
        return false
    end
    w.replaying = true
    local ok, err = pcall(function()
        e:SetAbsAngles(t[4], t[5], t[6])
        e:SetAbsOrigin(Vector(t[1], t[2], t[3]))
    end)
    w.replaying = false
    if not ok then
        emit("ERROR", { { "where", "carry" }, { "what", err } })
    end
    return true
end

-- HM-77 (client): the host's word on prop id that this game still has in
-- an enemy's hand (the host's enemy let go of it): ours is let go too and
-- is a shared prop from now on, the host's.
S.loosenCarried = function(w, id)
    local e = w.carried and w.carried[id]
    if e == nil or w.prop == nil or w.prop[id] ~= nil then
        return
    end
    w.carried[id] = nil
    if not valid(e) or w.byId[id] ~= e then
        return
    end
    if S.parented(e) then
        local t = transformOf(e)
        pcall(function()
            e:SetParent(nil, "")
            setAt(e, t)
        end)
    end
    newProp(w, id, e, "host")
end

-- One look at the props (every PROP_FAST seconds).
local function propsLook(w, now)
    local moves = {}
    if w.role == "host" and w.carried ~= nil then
        S.carriedTick(w, now)
        S.carriedStream(w, now, moves) -- HM-105
    end
    for id, due in pairs(w.placeLater or {}) do
        -- hlamp_wplace (checks): motion back on where it was set.
        if now >= due then
            w.placeLater[id] = nil
            local e = w.byId[id]
            if valid(e) then
                setMotion(e, true)
            end
        end
    end
    for id, p in pairs(w.prop) do
        local e = w.byId[id]
        if valid(e) and p.enableAt ~= nil and now >= p.enableAt then
            -- Set at its rest a moment ago while frozen: let it go there,
            -- asleep (woken, a prop creeps where the owner's had settled).
            p.enableAt = nil
            setAt(e, p.rest)
            if p.nade then
                -- HM-113: a grenade's copy stays frozen at the host's places
                -- (let go, it rolled off a rail's rest by itself).
                setMotion(e, false)
                p.frozen = true
                p.placedAt = now
            elseif not p.frozen then
                setMotion(e, true)
                fire(e, "Sleep")
            end
        end
        if valid(e) then
            local t = transformOf(e)
            local dt = now - (p.prevT or now)
            local isStill = still(t, p.prev)
            local tied = S.stillTied(p)
            -- HM-79: its constraints broke here. The host's game says so
            -- for everyone; a client only for a prop it simulates (its
            -- player pulled it off). Every client's copy is broken loose
            -- on that word alone.
            if p.cameLoose and not p.looseSent then
                p.looseSent = true
                if w.role ~= "client" or p.mode == "mine" then
                    emit("WLOOSE", { { "id", id } })
                end
            end
            if p.tieHeld and not tied then
                -- HM-131: its constraints went here (map logic broke them):
                -- an ordinary prop again, with its motion.
                S.tieLetGo(e, p)
            end
            if tied and not (p.held or p.taken or p.frozen or p.riding) then
                -- HM-44: held by its constraints, never frozen. HM-74:
                -- where it settles is the host's (S.tiedLook). HM-107:
                -- and so is its motion while it moves (S.tiedStream); a
                -- client's copy plays the host's samples (S.tieFollow).
                -- HM-131: and a client's copy at rest is held at the
                -- host's rest with its motion off (S.tieKeep).
                p.moving = false
                t = S.tiedLook(w, id, e, p, t, isStill, now)
                if w.role == "host" and p.mode == "mine" then
                    S.tiedStream(p, id, t, dt, isStill, now, moves)
                elseif w.role == "client" and p.mode ~= "mine" then
                    t = S.tieKeep(w, e, p, t, isStill, now)
                end
            elseif p.mode == "mine" then
                -- HM-77: a prop this game parked (it wouldn't stay at its
                -- rest) gets its motion back when our player comes near or
                -- moves it.
                if p.parked and (nearPlayer(t) or S.causedBy(id)) then
                    S.unparkMine(e, p, now)
                end
                -- Velocity from this look and the one before (never across
                -- a gap: looks are PROP_FAST apart).
                if dt > 0 and dt < 0.2 and p.prev ~= nil then
                    p.vel = { (t[1] - p.prev[1]) / dt, (t[2] - p.prev[2]) / dt, (t[3] - p.prev[3]) / dt }
                else
                    p.vel = { 0, 0, 0 }
                end
                if not isStill and now >= p.grace and not (not p.moving and drifting(p, t, now)) then
                    p.moving = true
                    p.lastMove = now
                end
                local fell = p.moving and not (p.held or p.taken) and S.fellOut(w, id, e, p, t, now)
                if fell then
                    t = p.rest -- HM-75: back where it rested, for everyone
                end
                local fast = p.held or p.taken
                -- HM-76: half a look early counts: looks come a little
                -- under PROP_FAST apart, so three of them fell short of
                -- PROP_SLOW and a prop went out every fourth look (7.5 a
                -- second, under the 100 ms a copy plays behind).
                local due = fast or now - p.sentT >= PROP_SLOW - PROP_FAST / 2
                -- HM-76: a prop that keeps moving a little (afloat, rocking
                -- within a step of the last sample) is still sent every
                -- KEEP_SENT: a copy that hears nothing for FOLLOW_WAIT goes
                -- back to its old rest and its own physics, and a lost
                -- sample can't leave it apart for long.
                if p.moving and due and (moved(t, p.sent) or now - p.sentT >= S.KEEP_SENT) then
                    p.sent = t
                    p.sentT = now
                    table.insert(moves, string.format("%d:%s,%.0f,%.0f,%.0f,%d", id, fmt(t),
                        p.vel[1], p.vel[2], p.vel[3], fast and 1 or 0))
                end
                if fell then
                    -- HM-75: put back and sent (S.fellOut)
                elseif p.moving and not p.held and now >= p.grace then
                    local settled = isStill and now - p.lastMove >= SETTLE
                    local late = p.releasedAt ~= nil and now - p.releasedAt >= SETTLE_MAX
                    if settled or late then
                        p.moving = false
                        p.releasedAt = nil
                        p.rest = t
                        p.fixes = 0
                        emit("WREST", { { "id", id }, { "at", fmt(t) } })
                    end
                elseif not p.moving and isStill and now >= p.grace and p.fixes < REST_FIXES
                    and offRest(t, p.rest) then
                    -- Settled a little off its exact rest: put it back asleep.
                    setMotion(e, false)
                    setAt(e, p.rest)
                    p.enableAt = now + 2 * PROP_FAST
                    p.fixes = p.fixes + 1
                    w.corrected = w.corrected + 1
                    t = p.rest
                elseif not p.moving and isStill and now >= p.grace and p.rest ~= nil
                    and offRest(t, p.rest) and p.mode == "mine" then
                    if w.role == "host" and S.creptTo(p.rest, t) and not nearPlayer(t) then
                        -- HM-77: put back REST_FIXES times and it still
                        -- creeps off (a bottle on its end rocks, a can
                        -- rolls in place): re-rested each time, it went out
                        -- 2 or 3 times a second for minutes and was always
                        -- a few degrees from every copy's last rest. Kept
                        -- frozen at its rest (parked), the same in every
                        -- game, until our player comes near or takes it.
                        setMotion(e, false)
                        setAt(e, p.rest)
                        p.enableAt = nil
                        p.frozen = true
                        p.parked = true
                        p.placedAt = now
                        w.corrected = w.corrected + 1
                        w.hostParked = (w.hostParked or 0) + 1
                        t = p.rest
                    else
                        -- It won't stay at that rest here (something else in
                        -- this game holds it off): where it stays is the new one.
                        p.rest = t
                        p.fixes = 0
                        emit("WREST", { { "id", id }, { "at", fmt(t) } })
                    end
                end
            elseif not p.riding then
                if p.frozen then
                    -- HM-113: a grenade's copy (p.nade) has no rest to go back
                    -- to (only where it was let go): it stays at its last
                    -- sample until the host's rest or explosion comes.
                    if p.mode == "host" and not p.parked and not p.nade and now - p.placedAt > FOLLOW_WAIT then
                        S.stir(w, id, "wait", "back", t) -- HM-101
                        putBack(e, p, now) -- no samples came
                        t = transformOf(e)
                    elseif p.parked and S.touchesUs(e) then
                        -- Our player touches it: motion back on, so its
                        -- push moves it (and is claimed). HM-101: only on
                        -- touch; unparked whenever our player was within 72
                        -- units, a2_pistol's crafting-room pile was frozen,
                        -- put back and woken again every second while the
                        -- players stood by it.
                        p.parked = false
                        p.frozen = false
                        setMotion(e, true)
                        p.grace = now + GRACE
                    end
                elseif now < p.grace then
                    -- settling by itself after being set at its rest
                elseif not isStill and drifting(p, t, now) and not S.causedBy(id) then
                    -- settling after its rest was set: put back once still
                elseif not isStill then
                    -- HM-101: claimed only for an explicit cause of our
                    -- player's (its input, or its body or hands touching
                    -- the prop while it is up); anything else is drift.
                    -- HM-62: a puppet touching it: the puppet's shove.
                    -- HM-59: knocked as our player landed from a teleport.
                    local by, ours = S.stirCause(w, id, e)
                    if by == "puppet" then
                        w.pupHeld = w.pupHeld + 1
                    end
                    if ours then
                        if by == "touch" then
                            w.taken = w.taken + 1
                        end
                        S.stir(w, id, by, "claim", t)
                        takeProp(w, id, true)
                        p.releasedAt = Time()
                    else
                        -- Not ours to move: frozen at once and put back at
                        -- its rest on this beat (not at the next digest);
                        -- the host's samples move it if the host's prop
                        -- really moved.
                        S.stir(w, id, by, "frozen", t)
                        setMotion(e, false)
                        p.frozen = true
                        p.placedAt = now
                        w.pushed = w.pushed + 1
                        if p.rest ~= nil then
                            setAt(e, p.rest)
                            t = p.rest
                        end
                    end
                elseif p.fixes < REST_FIXES and offRest(t, p.rest) then
                    setMotion(e, false)
                    setAt(e, p.rest)
                    p.enableAt = now + 2 * PROP_FAST
                    p.fixes = p.fixes + 1
                    w.corrected = w.corrected + 1
                    t = p.rest
                elseif offRest(t, p.rest) and not S.touchesUs(e) then
                    -- It won't stay at the host's rest in this game: kept
                    -- frozen there (parked) until the host moves it or our
                    -- player touches it (HM-101: not merely near).
                    setMotion(e, false)
                    setAt(e, p.rest)
                    p.frozen = true
                    p.parked = true
                    p.placedAt = now
                    w.corrected = w.corrected + 1
                    t = p.rest
                end
            end
            p.prev = t
            p.prevT = now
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
S.propsLook = propsLook

local function sixNumbers(a, i)
    local t = {}
    for k = 0, 5 do
        t[k + 1] = tonumber(a[i + k])
    end
    if t[6] == nil then
        return nil
    end
    return t
end

-- hlamp_wown <id> <mine|host|player> [x y z pitch yaw roll]: who simulates
-- the prop now, and its exact rest once it settled (set here, with motion
-- on, whoever had it).
Convars:RegisterCommand("hlamp_wown", function(_, idText, mode, ...)
    local w = W()
    local id = tonumber(idText)
    if w.role == "client" and id ~= nil then
        S.loosenCarried(w, id) -- HM-77: the host's enemy let go of it
    end
    local p = w.prop and w.prop[id]
    local e = w.byId[id]
    if p == nil or not valid(e) or (mode ~= "mine" and mode ~= "host" and mode ~= "player") then
        return
    end
    local rest = sixNumbers({ ... }, 1)
    -- HM-74: "tied" after the rest: the host's prop still hangs on its
    -- constraints there (it swung, it didn't come loose).
    local hostTied = select(7, ...) == "tied"
    local now = Time()
    local old = p.mode
    p.mode = mode
    w.replaying = true
    local ok, err = pcall(function()
        if rest ~= nil then
            if p.riding then
                unride(e, p)
            end
            -- HM-50: a copy that wouldn't stay at the host's last rest here
            -- (put back, or parked), given a new rest close by: the host's
            -- prop creeps (leaning, sliding slowly), re-rested every second
            -- or two. Let go at each one, this game's physics tips it its
            -- own way before the next. Kept parked at the new rest instead,
            -- until the host moves it or our player comes near.
            local creep = w.role == "client" and mode ~= "mine" and not p.riding
                and (p.parked or p.fixes > 0) and p.rest ~= nil
                and not S.stillTied(p) and S.creptTo(p.rest, rest)
            p.rest = rest
            p.fixes = 0
            p.backs = 0
            p.parked = false
            local here = transformOf(e)
            if creep and not S.touchesUs(e) then
                setMotion(e, false)
                setAt(e, rest)
                p.enableAt = nil
                p.frozen = true
                p.parked = true
                p.fixes = REST_FIXES
                p.placedAt = now
                p.moving = false
                p.held = false
                p.releasedAt = nil
                p.taken = false
                p.prev = rest
                p.prevT = now
                w.corrected = w.corrected + 1
                return
            end
            local swung = false
            -- HM-107: a copy that played the host's samples is set at the
            -- rest they ended in exactly, never left a step off it.
            local followed = p.followT ~= nil
            p.followT = nil
            if w.role == "client" and mode ~= "mine" and not p.frozen and S.stillTied(p)
                and (followed or here == nil or p.tieHeld or offRest(here, rest)) then
                -- (HM-131: a held copy is set at each new rest exactly.)
                -- HM-74: the host's swung on its constraints (a lid
                -- opened, hostTied): ours is set there too, motion on.
                -- HM-79: without "tied" too: only the host's LOOSE
                -- (hlamp_wloose) breaks ours loose, so a copy knocked off
                -- here is put back on its constraints.
                S.swingTo(w, e, p, rest)
                swung = true
            end
            p.tieFixes = 0
            p.swingAt, p.swingBy = nil, nil
            if not p.frozen and S.stillTied(p) and (swung or (here ~= nil and not offRest(here, rest))) then
                -- HM-44: hanging on its constraints where the host's does:
                -- freezing it breaks them. Left as it is (HM-104: set
                -- there exactly above when it was off at all).
                p.enableAt = nil
            elseif not p.frozen and here ~= nil and not offRest(here, rest) then
                -- Already there (the owner's own copy): set it exactly but
                -- leave its motion alone, so it stays asleep. Turning motion
                -- on again wakes it, and on a slope it slides.
                setAt(e, rest)
            else
                -- Frozen first: that drops any speed it still had (a prop
                -- rested late may still roll), so it stays where it is set.
                -- Frozen, set, and let go a moment later: a place set in the
                -- frame motion comes back on is lost (the physics keeps the
                -- frozen place).
                setMotion(e, false)
                setAt(e, rest)
                p.enableAt = now + 2 * PROP_FAST
            end
            p.frozen = false
            p.moving = false
            p.held = false
            p.releasedAt = nil
            p.taken = false
            p.grace = now + GRACE
            p.restSetAt = now
            p.prev = rest
            p.prevT = now
        elseif mode == "mine" then
            -- our claim was granted: nothing changes here
        elseif old == "mine" then
            -- Another player had it first: we drop it and follow them.
            p.held = false
            p.taken = false
            p.moving = false
            p.releasedAt = nil
            setMotion(e, false)
            p.frozen = true
            p.placedAt = now
            if p.holdSent then
                p.holdSent = false
            end
            w.lost = w.lost + 1
        elseif mode == "player" and not p.frozen then
            setMotion(e, false)
            p.frozen = true
            p.placedAt = now
        end
    end)
    w.replaying = false
    if not ok then
        emit("ERROR", { { "where", "wown" }, { "what", err } })
    end
end, "HLA-MP: who simulates a prop, and where it rests", 0)

-- hlamp_wpark <id> <x y z pitch yaw roll>: HM-40's repair of a prop that
-- is somewhere else here than at the host's rest: frozen at the rest (as a
-- prop that won't stay at the host's rest in this game is, propsLook) until
-- the host moves it or our player comes near, so a prop the host's game
-- holds up (a board nailed in place) doesn't fall again here.
Convars:RegisterCommand("hlamp_wpark", function(_, idText, ...)
    local w = W()
    local id = tonumber(idText)
    if w.role == "client" and id ~= nil then
        S.loosenCarried(w, id) -- HM-77: the host's enemy let go of it
    end
    local p = w.prop and w.prop[id]
    local e = w.byId[id]
    local rest = sixNumbers({ ... }, 1)
    if p == nil or not valid(e) or rest == nil or p.mode == "mine" then
        return
    end
    if not p.frozen and not p.tieHeld and S.stillTied(p) and not offRest(transformOf(e), rest) then
        -- HM-44: still hanging on its constraints where the host's rests
        -- (HM-104: there, not within a slack of it): left as it is.
        -- (HM-131: a held copy goes on to S.swingTo, set there exactly.)
        p.rest = rest
        return
    end
    if S.stillTied(p) then
        -- HM-74: the host's still hangs on its constraints, swung
        -- elsewhere ("tied"): ours is set there, motion on, never frozen.
        -- HM-79: the same without "tied": a copy knocked off its place
        -- here is put back on its constraints. Only the host's LOOSE
        -- (hlamp_wloose, sent first) breaks it loose.
        if p.frozen then
            setMotion(e, true)
            p.frozen = false
        end
        S.swingTo(w, e, p, rest)
        p.parked = false
        w.pos[id] = rest
        return
    end
    w.replaying = true
    pcall(function()
        if p.riding then
            unride(e, p)
        end
        setMotion(e, false)
        setAt(e, rest)
    end)
    w.replaying = false
    p.rest, p.frozen, p.parked, p.moving, p.held = rest, true, true, false, false
    p.enableAt = nil
    p.fixes, p.placedAt = REST_FIXES, Time()
    w.pos[id] = rest
end, "HLA-MP: keep a prop frozen at the host's rest (desync repair)", 0)

-- hlamp_wloose <id> (client, HM-79): the host's prop came loose from its
-- constraints (LOOSE in its state): ours is broken loose too (S.untie, its
-- OnBreak wiring runs as in the host's game). The only thing that unties a
-- client's copy.
Convars:RegisterCommand("hlamp_wloose", function(_, idText)
    local w = W()
    local id = tonumber(idText)
    local p = w.prop and id and w.prop[id]
    if w.role == "client" and p ~= nil and S.stillTied(p) then
        if valid(w.byId[id]) then
            S.tieLetGo(w.byId[id], p) -- HM-131: loose, it falls as the host's did
        end
        S.untie(p, id)
    end
end, "HLA-MP: break our copy of a prop loose (the host's came loose)", 0)

-- hlamp_wride <id> <slot> <hand> <x y z pitch yaw roll> | <id> -: a prop
-- held by another player rides that player's avatar hand (0 left, 1
-- right) at this place in it, or stops riding.
Convars:RegisterCommand("hlamp_wride", function(_, idText, slotText, handText, ...)
    local w = W()
    local id = tonumber(idText)
    local p = w.prop and w.prop[id]
    local e = w.byId[id]
    if p == nil or not valid(e) then
        return
    end
    local off = sixNumbers({ ... }, 1)
    local ok, err = pcall(function()
        if slotText == "-" then
            if p.riding then
                unride(e, p)
            end
            return
        end
        local av = S.slots[tonumber(slotText)]
        local hand = av and ((tonumber(handText) == 0) and av.left or av.right)
        if not valid(hand) or off == nil then
            return
        end
        if not p.frozen then
            setMotion(e, false)
            p.frozen = true
        end
        e:SetParent(hand, "")
        e:SetLocalOrigin(Vector(off[1], off[2], off[3]))
        e:SetLocalAngles(off[4], off[5], off[6])
        p.riding = true
    end)
    if not ok then
        emit("ERROR", { { "where", "wride" }, { "what", err } })
    end
end, "HLA-MP: a held prop rides its holder's avatar hand", 0)

-- Checks without VR stand in for the hands (hlamp-bot pair --props):
-- hlamp_wgrab <id|name>: our player picks the prop up (holds it).
-- hlamp_wthrow <id|name> <vx vy vz>: our player lets go of it at that speed.
-- hlamp_wpush <id|name> <vx vy vz>: the prop is knocked here, by nobody.
-- hlamp_wbreak <id> player|world: the prop breaks here.
-- (HM-72: each takes a name too, as hlamp_wdamage, for routes.)
-- HM-76: or @x,y,z: the shared prop nearest that point, within 32 units
-- (for routes: props have no names, and ids differ from run to run).
S.idOrName = function(w, idText)
    local id = tonumber(idText)
    if id == nil and idText ~= nil and string.sub(idText, 1, 1) == "@" then
        local c = {}
        for v in string.gmatch(string.sub(idText, 2), "[^,]+") do
            table.insert(c, tonumber(v))
        end
        if #c ~= 3 then
            return nil
        end
        local best = 32
        for pid, _ in pairs(w.prop or {}) do
            local e = w.byId[pid]
            if valid(e) then
                local d = (e:GetAbsOrigin() - Vector(c[1], c[2], c[3])):Length()
                if d <= best then
                    best, id = d, pid
                end
            end
        end
        return id
    end
    if id == nil and idText ~= nil then
        local named = Entities:FindByName(nil, idText)
        id = named and w.idOf[named]
    end
    return id
end

Convars:RegisterCommand("hlamp_wgrab", function(_, idText)
    local w = W()
    local p = takeProp(w, S.idOrName(w, idText))
    if p ~= nil then
        p.held = true
        p.releasedAt = nil
        S.tieHand(p, true) -- HM-72
    end
end, "HLA-MP: our player picks a prop up (checks)", 0)

Convars:RegisterCommand("hlamp_wthrow", function(_, idText, vx, vy, vz)
    local w = W()
    local id = S.idOrName(w, idText)
    local p = w.prop and w.prop[id]
    local e = w.byId[id]
    if p == nil or not valid(e) or p.mode ~= "mine" then
        return
    end
    letGo(w, id)
    -- A resting map prop may sleep with motion off; a hand would wake it.
    setMotion(e, true)
    pcall(function()
        e:ApplyAbsVelocityImpulse(Vector(tonumber(vx) or 0, tonumber(vy) or 0, tonumber(vz) or 0))
    end)
end, "HLA-MP: our player throws a prop it holds (checks)", 0)

-- HM-56: hlamp_wthrowat <prop id> <enemy id> <speed> <dist>: our player
-- throws a prop it holds at enemy id's puppet (checks). The prop is put
-- between the puppet's middle and our player, at most dist units from the
-- puppet and at least 48 from our player (a spot off to the side may have
-- no floor), and let go at the puppet's middle at that speed, a little
-- upward for the drop. Answers WTHROWN.
Convars:RegisterCommand("hlamp_wthrowat", function(_, idText, npcText, speedText, distText)
    local w = W()
    local id = tonumber(idText) or -1
    local p = w.prop and w.prop[id]
    local e = w.byId[id]
    local n = w.npc[tonumber(npcText) or -1]
    -- HM-70: or any listed entity (a window), when it is no enemy.
    local te = (n ~= nil and n.puppet) or w.byId[tonumber(npcText) or -1]
    local pl = localPlayer()
    local pre = valid(e) and e:GetCenter() or nil
    local from, tgt = nil, nil
    local function answer(ok, why, mass)
        local function at(v)
            return v and string.format("%.0f,%.0f,%.0f", v.x, v.y, v.z) or "-"
        end
        emit("WTHROWN", { { "id", id }, { "npc", npcText or "-" }, { "ok", ok and 1 or 0 }, { "why", why },
            { "mass", mass or "-" }, { "pre", at(pre) }, { "from", at(from) }, { "to", at(tgt) },
            { "now", at(valid(e) and e:GetCenter() or nil) } })
    end
    local why = (p == nil and "no_prop") or (not valid(e) and "prop_gone") or (p.mode ~= "mine" and "not_ours_" .. tostring(p.mode))
        or (not valid(te) and (n == nil and "no_enemy" or "no_puppet")) or (pl == nil and "no_player") or nil
    if why ~= nil then
        answer(false, why)
        return
    end
    local speed = tonumber(speedText) or 800
    local dist = tonumber(distText) or 120
    tgt = te:GetCenter()
    local eye = pl:EyePosition()
    local flat = Vector(eye.x - tgt.x, eye.y - tgt.y, 0)
    local apart = flat:Length()
    if apart < 1 then
        flat = Vector(1, 0, 0)
    end
    flat = flat:Normalized()
    from = tgt + flat * math.max(40, math.min(dist, apart - 48))
    -- Set there frozen; let go a moment later (a moving physics body
    -- doesn't follow SetAbsOrigin at once: the throw went from where it
    -- was).
    setMotion(e, false)
    e:SetAbsOrigin(from + (e:GetAbsOrigin() - e:GetCenter()))
    local dir = (tgt - from):Normalized()
    local lift = 386 * (dist / speed) * 0.5
    S.throwLater = { id = id, vel = dir * speed + Vector(0, 0, lift), due = Time() + 0.1 }
    local okM, mass = pcall(function() return e:GetMass() end)
    answer(true, "thrown", okM and mass and string.format("%.0f", mass) or nil)
end, "HLA-MP: throw a held prop at an enemy's puppet (checks)", 0)

Convars:RegisterCommand("hlamp_wpush", function(_, idText, vx, vy, vz, who)
    local w = W()
    local id = S.idOrName(w, idText)
    local e = id and w.byId[id]
    local p = id and w.prop and w.prop[id]
    if valid(e) and not (p and p.frozen) then
        if who == "player" then
            w.cause[id] = Time() -- HM-74: our player's push
        end
        setMotion(e, true)
        pcall(function()
            e:ApplyAbsVelocityImpulse(Vector(tonumber(vx) or 0, tonumber(vy) or 0, tonumber(vz) or 0))
        end)
    end
end, "HLA-MP: knock a prop, as nobody (checks)", 0)

Convars:RegisterCommand("hlamp_wbreak", function(_, idText, who)
    local w = W()
    local id = tonumber(idText)
    local e = w.byId[id]
    if not valid(e) then
        return
    end
    if who == "player" then
        w.cause[id] = Time()
    end
    fire(e, "Break")
end, "HLA-MP: break a prop, as the player or the world (checks)", 0)

-- HM-70: checks on windows the client's player breaks (no gun fires in a
-- game without a headset). hlamp_wpanespot <id> <dist>: a place to stand
-- about dist units from window id (func_shatterglass) with floor under it
-- and the window in plain sight from eye height. Answers WPANESPOT
-- id=<id> ok=<0|1> stand=<x,y,z> center=<x,y,z>.
Convars:RegisterCommand("hlamp_wpanespot", function(_, idText, distText)
    local w = W()
    local id = tonumber(idText) or -1
    local e = w.byId[id]
    local dist = tonumber(distText) or 200
    local MASK = 1174421507 -- MASK_SHOT
    if not valid(e) then
        emit("WPANESPOT", { { "id", id }, { "ok", 0 }, { "stand", "none" }, { "center", "none" } })
        return
    end
    local c = e:GetCenter()
    local pl = localPlayer()
    local stand = nil
    local nOut, nFloor, seen = 0, 0, "-"
    for k = 0, 15 do
        local a = k * math.pi / 8
        local p = c + Vector(math.cos(a), math.sin(a), 0) * dist
        -- The way out from the window to p is clear (the window itself
        -- aside), and there is floor under p, 24 to 120 units down.
        local out = { startpos = c, endpos = p, mask = MASK, ignore = e }
        pcall(TraceLine, out)
        local down = { startpos = p, endpos = p - Vector(0, 0, 120), mask = MASK, ignore = pl }
        pcall(TraceLine, down)
        if out.hit then
            nOut = nOut + 1
        elseif not (down.hit and down.fraction > 0.2) then
            nFloor = nFloor + 1
        end
        if not out.hit and down.hit and down.fraction > 0.2 then
            local feet = down.pos
            local eye = feet + Vector(0, 0, 64)
            local see = { startpos = eye, endpos = c, mask = MASK, ignore = pl }
            pcall(TraceLine, see)
            -- A trace may pass through the pane: nothing in the way to its
            -- middle is enough.
            if not see.hit or see.enthit == e then
                stand = feet
                break
            end
            seen = (see.hit and valid(see.enthit) and see.enthit:GetClassname()) or (see.hit and "hit") or "nothing"
        end
    end
    emit("WPANESPOT", { { "id", id }, { "ok", stand and 1 or 0 },
        { "stand", stand and vec3(stand) or "none" }, { "center", vec3(c) },
        { "why", "out" .. nOut .. "/floor" .. nFloor .. "/saw_" .. seen } })
end, "HLA-MP: a place to stand in sight of a window (checks)", 0)

-- hlamp_wshootat <id>: our player shoots window id (checks). No gun fires
-- in a game without a headset, and the game's damage doesn't break a
-- window: this counts as our player's shot (player_shoot_weapon) and sends
-- the window `Hit`, which breaks it at a point as a bullet does, naming no
-- cause (HM-70's probe). Answers WSHOTAT id=<id> ent=<what a ray from the
-- eyes to its middle met first> ok=<0|1>.
Convars:RegisterCommand("hlamp_wshootat", function(_, idText)
    local w = W()
    local id = tonumber(idText) or -1
    local e = w.byId[id]
    local pl = localPlayer()
    if not valid(e) or pl == nil then
        emit("WSHOTAT", { { "id", id }, { "ent", "none" }, { "ok", 0 } })
        return
    end
    local from = pl:EyePosition()
    local tr = { startpos = from, endpos = e:GetCenter(), mask = 1174421507, ignore = pl }
    pcall(TraceLine, tr)
    local clear = not tr.hit or tr.enthit == e
    local what = clear and "window" or ((valid(tr.enthit) and tr.enthit:GetClassname()) or "world")
    if clear then
        S.onShoot()
        fire(e, "Hit")
    end
    emit("WSHOTAT", { { "id", id }, { "ent", what }, { "ok", clear and 1 or 0 }, { "from", vec3(from) } })
end, "HLA-MP: shoot a window, as our player (checks)", 0)

-- hlamp_wprops: answers WPROPSINFO with counts, for checks.
Convars:RegisterCommand("hlamp_wprops", function()
    local w = W()
    local n, mine, frozen = 0, 0, 0
    for _, p in pairs(w.prop or {}) do
        n = n + 1
        if p.mode == "mine" then
            mine = mine + 1
        end
        if p.frozen then
            frozen = frozen + 1
        end
    end
    -- HM-101: the client's local moves of props it doesn't own, by cause.
    local stirs = {}
    for by, k in pairs(w.stirs or {}) do
        table.insert(stirs, by .. ":" .. k)
    end
    table.sort(stirs)
    emit("WPROPSINFO", { { "props", n }, { "mine", mine }, { "frozen", frozen },
        { "pushed", w.pushed }, { "corrected", w.corrected }, { "lost", w.lost },
        { "taken", w.taken }, { "pupheld", w.pupHeld }, { "pupsolid", w.pupSolid },
        { "stirs", #stirs > 0 and table.concat(stirs, ",") or "-" } })
end, "HLA-MP: count the props by mode (checks)", 0)

-- HM-62: hlamp_wplace <id> <x> <y> <z>: sets a prop there, upright and
-- still, and lets it fall asleep a moment later, as nobody (checks; on the
-- host, whose game owns the props, so the move is shared). HM-75: the id
-- may be a name or @x,y,z, as for hlamp_wpush (routes).
Convars:RegisterCommand("hlamp_wplace", function(_, idText, x, y, z)
    local w = W()
    local id = S.idOrName(w, idText)
    local e = id and w.byId[id]
    local p = w.prop and w.prop[id]
    local ok = valid(e) and p ~= nil and p.mode == "mine" and tonumber(z) ~= nil
    if ok then
        setMotion(e, false)
        local a = e:GetAnglesAsVector()
        setAt(e, { tonumber(x), tonumber(y), tonumber(z), 0, a.y, 0 })
        w.placeLater = w.placeLater or {}
        w.placeLater[id] = Time() + 0.1
    end
    emit("WPLACED", { { "id", id or "-" }, { "ok", ok and 1 or 0 } })
end, "HLA-MP: set a prop somewhere, as nobody (checks)", 0)

-- HM-62: hlamp_wpupsolid 1|0|auto (client): the puppets' collision. 1:
-- solid (HM-53: shots meet their hitboxes, and they can shove props). 0:
-- DisableCollision (props and shots pass through). auto: off, and on only
-- while our player is within PUP_NEAR of the puppet or a hand (or, without
-- hands, the eyes) points at it. Answers WPUPSOLID.
Convars:RegisterCommand("hlamp_wpupsolid", function(_, mode)
    local w = W()
    if mode == "1" or mode == "0" or mode == "auto" then
        w.pupSolid = mode -- the puppets follow at the next look
    end
    emit("WPUPSOLID", { { "mode", w.pupSolid } })
end, "HLA-MP: the puppets' collision (checks)", 0)

---------------------------------------------------------------------------
-- Enemies (HM-32; docs/projects/P-1.md, "Enemies"; the measurements are in
-- docs/research/enemies.md, "As built (HM-32)"). Enemies think only in the
-- host's game.
--
-- Host: every NPC_POLL seconds each enemy's place and what it is doing (an
-- animation code, A_* below, from its animgraph parameters and its speed)
-- go out as WNPC lines, while it moves or changes and at least every
-- NPC_KEEP seconds. Its health and death go as state (WHP, WGONE). When the
-- nearest player to an enemy is another player's avatar, the host's addon
-- sends the enemy after it (an aiscripted_schedule to a target kept at the
-- avatar's feet: the host's AI knows only its own player) and, within
-- reach, plays its attack and reports the hit (WNPCHIT): that player's game
-- owns its health.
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
        grenade = { first = 4, every = 12, from = 120, hold = 1.5 },
        head = "eyes", body = "chest",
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
    {
        prefix = "npc_zombie", reach = 72, dmg = 10, attack = "b_melee",
        -- HM-53: the attachments that mark its head and body, and the skill
        -- value the game scales a head shot by.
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
    -- docs/research/enemies.md, "Armored, poison and fast headcrabs").
    {
        prefix = "npc_headcrab_armored", reach = 96, dmg = 5, attack = "b_ranged_attack",
        -- params and anims: the classic's, set below.
    },
    {
        prefix = "npc_headcrab", reach = 96, dmg = 5, attack = "b_ranged_attack",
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
            local ok, c = pcall(SpawnEntityFromTableSynchronous, "prop_dynamic", {
                model = m,
                origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
                solid = "0",
            })
            if ok and valid(c) and tint ~= nil then
                pcall(function()
                    c:SetRenderColor(tonumber(string.sub(tint, 1, 2), 16), tonumber(string.sub(tint, 3, 4), 16),
                        tonumber(string.sub(tint, 5, 6), 16))
                end)
            end
            if ok and valid(c) then
                pcall(function() c:FollowEntity(e, true) end)
            end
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
local function newNpc(w, id, e)
    local kind = kindOf(w.classOf[id])
    if kind == nil then
        return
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
    pcall(function() e:SetRenderAlpha(0) end)
    local p = e:GetAbsOrigin()
    local a = e:GetAnglesAsVector()
    -- HM-120: a scene kind's puppet is a prop_dynamic_override: a
    -- prop_dynamic of a1_intro_world's slat blinds removed itself within
    -- 0.2 s, whatever its key values (probes s84, s85).
    local ok, pup = pcall(SpawnEntityFromTableSynchronous, kind.scene and "prop_dynamic_override" or "prop_dynamic", {
        targetname = "hlamp_pup_" .. id,
        model = e:GetModelName(),
        origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
        angles = string.format("%.3f %.3f %.3f", a.x, a.y, a.z),
        solid = "2", -- HM-53: its hitboxes take this player's shots
        health = tostring(HP_PAD),
        DefaultAnim = kind.anims[A_IDLE],
    })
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
        local okG, g = pcall(SpawnEntityFromTableSynchronous, "prop_physics", {
            targetname = "hlamp_gib_" .. id,
            model = n.kind.pieceDir .. m .. ".vmdl",
            origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
            angles = string.format("%.3f %.3f %.3f", a.x, a.y + k * 45, a.z),
        })
        if okG and valid(g) then
            pcall(function() g:ApplyAbsVelocityImpulse(out * 120) end)
        end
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
    end
    w.renames[id] = { due = now + RENAME_BACK, name = own }
    c.sentAt = target:GetAbsOrigin()
    c.next = now + CHASE_EVERY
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
        local f = avatarFeet(slot)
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
        if n.kind.passive or (valid(e) and S.scripted ~= nil and S.scripted(e)) then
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
                    t:SetAbsOrigin(goal)
                    c.dist = flatDist(feet[best], at)
                    -- HM-96: a ranged kind shoots only with nothing in the
                    -- world between it and the avatar; until then it goes
                    -- after it.
                    local inReach = c.dist <= n.kind.reach
                    if inReach and n.kind.ranged then
                        inReach = S.clearShot(e, feet[best])
                    end
                    if inReach and n.kind.ranged and valid(c.sched) then
                        -- In reach: it stops where it is to shoot.
                        UTIL_Remove(c.sched)
                        c.sched = nil
                        c.sentAt = nil
                    end
                    if not inReach then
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
    end
    if w.role == "host" then
        S.shotTick(w)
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
            scale = cvar("sk_npc_chest", 1)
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
    end

    -- Host, every look: a killing blow the game dropped is dealt again.
    S.shotTick = function(w)
        for _, n in pairs(w.npc) do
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
        answer(what, what == "puppet", { { "from", vec3(from) }, { "to", vec3(target) },
            { "at", vec3(tr.pos) }, { "org", vec3(n.puppet:GetAbsOrigin()) } })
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
    local MIN_MASS = 5           -- a lighter thing hurts nobody (not measured: a guess)
    S.THROWN_SAME = 0.5          -- seconds: the puppet's own damage output is the same hit
    -- The damage an enemy takes in one game from a prop striking it at a
    -- speed (s42, s43: a drum of 25 and a container of 38 hit cleanly the
    -- same): the first row at or under the speed. 100 and 500 kill a zombie
    -- (45) or a headcrab (20).
    local DAMAGE = { { 1100, 500 }, { 680, 100 }, { 600, 5 } }

    local function damageFor(speed)
        for _, row in ipairs(DAMAGE) do
            if speed >= row[1] then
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

    local function struck(w, nid, n, speed, now)
        local dmg = damageFor(speed)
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
            at = e:GetCenter(), t = Time(), v = vel }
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
                if f.v ~= nil then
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
                                struck(w, nid, n, sp, now)
                            end
                        end
                    end
                end
                f.at, f.t, f.v = c, now, v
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
            if valid(e) and not (e == n.copy and n.merged) then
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
    local before = health(player)
    local info = CreateDamageInfo(by, by, Vector(0, 0, 0), player:GetAbsOrigin(), amount, nade and 64 or 4)
    local ok, err = pcall(function() player:TakeDamage(info) end)
    DestroyDamageInfo(info)
    w.hurts = w.hurts + 1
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
        { "attacks", n and (n.attacks or 0) or "-" },
        { "hits", n and n.hits or "-" },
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
-- game, as the map's own makers would (checks, on the host).
Convars:RegisterCommand("hlamp_wnpcspawn", function(_, class, x, y, z, yaw, name)
    local ok, e = pcall(SpawnEntityFromTableSynchronous, class or "npc_zombie", {
        origin = string.format("%s %s %s", x or 0, y or 0, z or 0),
        angles = "0 " .. (yaw or 0) .. " 0",
        targetname = name or "check_enemy",
    })
    emit("WNPCSPAWNED", { { "ok", (ok and valid(e)) and 1 or 0 }, { "i", (ok and valid(e)) and e:GetEntityIndex() or "-" } })
end, "HLA-MP: make an enemy (checks)", 0)

-- hlamp_whealth: answers WHEALTH hp=<our player's health> hurts=<n>.
Convars:RegisterCommand("hlamp_whealth", function()
    local p = localPlayer()
    emit("WHEALTH", { { "hp", p and (health(p) or "-") or "-" }, { "hurts", W().hurts } })
end, "HLA-MP: print our player's health (checks)", 0)

-- One look at the listed entities: gone and health (props: propsLook).
---------------------------------------------------------------------------
-- Story cues (HM-51; docs/projects/P-1.md, "Story cues";
-- docs/research/chapter.md, "Story cues").
--
-- A client's game doesn't run the story (rule 4), so a scene, sound, music
-- cue, radio line, fade, moving part or teleport that only the host's logic
-- starts would play in the host's game only, and one a client's own map
-- logic starts (its trigger fired at load before rule 4 turned it off)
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
S.CUE_OWN = { "item_healthcharger", "trigger_detect_bullet_fire", "trigger_player_out_of_ammo",
    "trigger_xen_flora_intercept", "trigger_resource_analyzer", "item_hlvr_" }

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
function S.cueKind(kind, input)
    if kind == "mover" or kind == "teleport" then
        return "state"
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
Convars:RegisterCommand("hlamp_wact", function(_, input, param, delayText)
    local p = Entities:GetLocalPlayer()
    if not valid(p) or input == nil or S.ACT_NEVER[string.lower(input)] then
        emit("WACTED", { { "in", input or "-" }, { "ok", 0 } })
        return
    end
    local d = (tonumber(delayText) or 0) / 1000
    local ok = pcall(DoEntFireByInstanceHandle, p, input, S.cueParam(param), d, p, p)
    emit("WACTED", { { "in", input }, { "p", param or "-", 200 }, { "ok", ok and 1 or 0 } })
end, "HLA-MP: apply a trigger's output to our player", 0)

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
            -- A client's copy of an enemy reports hits as WHIT (HM-32).
            if hp ~= w.hp[id] and not (w.role == "client" and w.npc[id] ~= nil) then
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

---------------------------------------------------------------------------
-- Level changes, checkpoints and respawn (HM-34; docs/projects/P-1.md,
-- "Level changes, checkpoints and respawn").
--
-- The app turns on `buddha 1` in every game, so a player's health stops at
-- 1 instead of dying (a death would load a save in that game). This addon
-- says DOWN when its player is at 1 or less, and the app answers with
-- hlamp_respawn: full health, at the last checkpoint or next to another
-- player. Nobody's game loads anything.

local DOWN_AT = 1        -- health at or under this is "down"
local DOWN_AGAIN = 3.0   -- seconds before DOWN is said again while still down
local LEVEL_LOOK = 0.5   -- seconds between looks for our player in a level change (client)

-- Our player's feet and facing (yaw only), as a transform.
local function feet()
    local p = localPlayer()
    if p == nil then
        return nil
    end
    local o = p:GetAbsOrigin()
    local yaw = 0
    local okA, ang = pcall(function() return p:EyeAngles() end)
    if okA and ang ~= nil then
        yaw = ang.y
    end
    local okV, avatar = pcall(function() return p:GetHMDAvatar() end)
    if okV and valid(avatar) then
        yaw = avatar:GetAnglesAsVector().y
    end
    return { o.x, o.y, o.z, 0, yaw, 0 }
end

-- Puts our player's feet at (x, y, z) facing yaw. In VR the play space
-- (the HMD anchor) moves by the same amount, so the player stays where they
-- stand in their room; without VR the player entity moves.
local function teleport(x, y, z, yaw)
    local p = localPlayer()
    if p == nil then
        return false
    end
    local to = Vector(x, y, z)
    S.movedAt = Time() -- HM-59
    local okV, avatar = pcall(function() return p:GetHMDAvatar() end)
    if okV and valid(avatar) then
        local okA, anchor = pcall(function() return p:GetHMDAnchor() end)
        if okA and valid(anchor) then
            anchor:SetAbsOrigin(anchor:GetAbsOrigin() + (to - p:GetAbsOrigin()))
            return true
        end
    end
    p:SetAbsOrigin(to)
    if yaw ~= nil then
        pcall(function() p:SetAngles(0, yaw, 0) end)
    end
    pcall(function() p:SetVelocity(Vector(0, 0, 0)) end)
    return true
end

-- hlamp_spot <why>: answers SPOT why=<why> at=<our player's feet>. The
-- host's app asks it when its game autosaves: that is the checkpoint.
Convars:RegisterCommand("hlamp_spot", function(_, why)
    emit("SPOT", { { "why", why or "-" }, { "map", mapName() }, { "at", fmt(feet()) } })
end, "HLA-MP: where our player stands", 0)

-- hlamp_tp <x> <y> <z> <yaw> <why>: moves our player (a checkpoint, or
-- arriving near the host). Answers TP.
Convars:RegisterCommand("hlamp_tp", function(_, x, y, z, yaw, why)
    local ok = teleport(tonumber(x) or 0, tonumber(y) or 0, tonumber(z) or 0, tonumber(yaw))
    emit("TP", { { "why", why or "-" }, { "ok", ok and 1 or 0 }, { "at", fmt(feet()) } })
end, "HLA-MP: move our player", 0)

-- hlamp_follow <x> <y> <z> <yaw> <map> <landmark>: the host's game is
-- changing level from where its player stood at (x, y, z). Our player goes
-- there and our game changes level the same way: by firing ChangeLevel on
-- our own level change trigger there (it is disabled, rule 4, and a
-- disabled trigger refuses the console's `changelevel`, but still takes
-- the input), or, with no trigger there, by the console's `changelevel`.
-- Answers FOLLOW how=trigger|console.
--
-- HM-115: the host's player isn't always in the trigger: map logic can
-- fire it (a relay), and a2_drainage's to_trainyard was fired with the
-- player at its landmark, about 160 units outside its box. With no trigger
-- around the place, the trigger nearest the landmark (by name) is the one,
-- else the nearest to the place. The console's `changelevel` is only for a
-- map with no level change trigger at all: a disabled trigger refuses it,
-- and the game reads a landmark starting with @ as broken map options, so
-- the level change never finishes (the map timeout, then a load from
-- scratch that loses what the level change carries). The helpers are
-- inside the command: the main chunk is at Lua's limit of 200 locals.
Convars:RegisterCommand("hlamp_follow", function(_, x, y, z, yaw, map, landmark)
    local at = Vector(tonumber(x) or 0, tonumber(y) or 0, tonumber(z) or 0)
    -- How far point p is outside trigger e's box (turned with it).
    local function boxGap(e, p)
        local ok, gap = pcall(function()
            local l = e:TransformPointWorldToEntity(p)
            local lo, hi = e:GetBoundingMins(), e:GetBoundingMaxs()
            local dx = math.max(lo.x - l.x, 0, l.x - hi.x)
            local dy = math.max(lo.y - l.y, 0, l.y - hi.y)
            local dz = math.max(lo.z - l.z, 0, l.z - hi.z)
            return math.sqrt(dx * dx + dy * dy + dz * dz)
        end)
        return ok and gap or math.huge
    end
    local all = Entities:FindAllByClassname("trigger_changelevel")
    local trigger = nil
    for _, e in ipairs(all) do
        if within(e, at + Vector(0, 0, 8), 16) then
            trigger = e
            break
        end
    end
    if trigger == nil then
        local from = at
        if landmark ~= nil and landmark ~= "" and landmark ~= "-" then
            local m = Entities:FindByName(nil, landmark)
            if m ~= nil then
                from = m:GetAbsOrigin()
            end
        end
        local bestGap = math.huge
        for _, e in ipairs(all) do
            local g = boxGap(e, from)
            if g < bestGap then
                trigger, bestGap = e, g
            end
        end
    end
    S.atLevel = trigger -- not a wait: we are leaving
    teleport(at.x, at.y, at.z, tonumber(yaw))
    if trigger ~= nil then
        -- The player must be the activator: fired without one, the
        -- trigger fades and pauses but never changes level (HM-34 runs).
        local p = localPlayer()
        pcall(DoEntFireByInstanceHandle, trigger, "ChangeLevel", "", 0, p, p)
        local name = trigger:GetName()
        emit("FOLLOW", { { "how", "trigger" }, { "name", (name ~= nil and name ~= "") and name or "-", 128 } })
    elseif map ~= nil and map ~= "" then
        if landmark == nil or landmark == "-" then
            landmark = ""
        end
        SendToConsole("changelevel " .. map .. " " .. landmark)
        emit("FOLLOW", { { "how", "console" }, { "name", map } })
    end
end, "HLA-MP: follow the host's level change", 0)

-- hlamp_mapcmd <map>: HM-90, a client: the host's map logic loaded <map>
-- with a `map` command (a point_clientcommand, as at the end of
-- a1_intro_world). The game turns that into a level change with a landmark
-- it makes up (<from>_to_<map>) and keeps the addon; the console's `map`
-- loads the map without the addon, and its `changelevel` refuses that
-- landmark. So our game sends the same command the same way: through the
-- map's own point_clientcommand (HM-90 runs: one the script makes loads the
-- map from scratch, without the addon, as the console does), our player the
-- activator. Answers FOLLOW how=map, or how=none with no such entity.
Convars:RegisterCommand("hlamp_mapcmd", function(_, map)
    if map == nil or map == "" then
        return
    end
    local p = localPlayer()
    local e = Entities:FindByClassname(nil, "point_clientcommand")
    if e ~= nil then
        pcall(DoEntFireByInstanceHandle, e, "Command", "map " .. map, 0, p, p)
        local name = e:GetName()
        emit("FOLLOW", { { "how", "map" }, { "name", (name ~= nil and name ~= "") and name or "-", 128 } })
    else
        emit("FOLLOW", { { "how", "none" }, { "name", map } })
    end
end, "HLA-MP: follow the host's map logic loading a map", 0)

-- hlamp_respawn [x y z yaw]: our player was down; back to full health, and
-- moved there when given. Answers RESPAWN.
Convars:RegisterCommand("hlamp_respawn", function(_, x, y, z, yaw)
    local p = localPlayer()
    if p == nil then
        return
    end
    local moved = false
    if tonumber(x) ~= nil then
        moved = teleport(tonumber(x), tonumber(y) or 0, tonumber(z) or 0, tonumber(yaw))
    end
    local max = 100
    pcall(function() max = p:GetMaxHealth() end)
    if max == nil or max <= 0 then
        max = 100
    end
    pcall(function() p:SetHealth(max) end)
    S.downAt = nil
    emit("RESPAWN", { { "hp", health(p) or "-" }, { "moved", moved and 1 or 0 }, { "at", fmt(feet()) } })
end, "HLA-MP: bring our player back after going down", 0)

local function levelThink(now)
    local p = localPlayer()
    if p == nil then
        return
    end
    local hp = health(p)
    if hp ~= nil and hp <= DOWN_AT then
        if S.downAt == nil or now >= S.downAt + DOWN_AGAIN then
            S.downAt = now
            emit("DOWN", { { "hp", hp }, { "at", fmt(feet()) } })
        end
    elseif S.downAt ~= nil then
        S.downAt = nil
    end
    -- A client's level changes are off (rule 4): its player who walks into
    -- one waits there for the host's player. Said once per visit.
    local w = S.world
    if w == nil or not w.ready or w.role ~= "client" or now < (S.nextLevelLook or 0) then
        return
    end
    S.nextLevelLook = now + LEVEL_LOOK
    local o = p:GetAbsOrigin() + Vector(0, 0, 8)
    local inside = nil
    for _, e in ipairs(Entities:FindAllByClassname("trigger_changelevel")) do
        if within(e, o, 0) then
            inside = e
            break
        end
    end
    -- Where a map puts an arriving player can be inside a level change
    -- (the train car's): only walking into one counts.
    if w.levelLooked == nil then
        w.levelLooked = true
        S.atLevel = inside
    end
    if inside ~= nil and S.atLevel ~= inside then
        local name = inside:GetName()
        emit("WAITLEVEL", { { "name", (name ~= nil and name ~= "") and name or "-", 128 } })
    end
    S.atLevel = inside
end
S.levelThink = levelThink

---------------------------------------------------------------------------
-- Resin (HM-43; docs/projects/P-1.md, "Every player gets all the resin").
--
-- A resin item is shared like any other item (whoever stores it removes it
-- for everyone), and what it was worth goes to every player: when our
-- player stores a listed resin item in the backpack, this game says
-- WRESIN id=<id> n=<what our player's count went up by>, and the app asks
-- the host to count it once for everyone. The app gives our player what
-- others found with hlamp_resin_add <n> (the game's hlvr_addresources;
-- cheats are on, HM-34), confirmed with RESINADD; that rise is never taken
-- for a find.
--
-- Our player's count is the response criterion current_crafting_currency
-- (read with GatherCriteria; no other script call or command reads it).
-- An item stored in the backpack is gone from the game while our player
-- held it lately (WGONE by=player); the count goes up within moments of
-- that, either side. A rise with no such item (a crafting refund) and such
-- an item with no rise (thrown away, broken) are each dropped after
-- S.resin.MATCH seconds. Without VR nobody can store anything, so
-- hlamp_wresin <id> stands in: it does what storing does (our player's
-- count up by what the item is worth, the item gone, our player the cause).
---------------------------------------------------------------------------

-- Fields of one table, not locals: the main chunk may hold at most 200
-- locals at once, and it is full.
S.resin = {
    MATCH = 1.5, -- seconds a gone item and a rise wait for each other
    POLL = 0.1,
    SETTLE = 0.3, -- seconds the count stays put before a rise is matched
    -- What an item adds when hlamp_wresin stands in for storing it. Storing
    -- in VR adds what the game adds (WRESIN says what it was).
    WORTH = {
        item_hlvr_crafting_currency_small = 1,
        item_hlvr_crafting_currency_large = 5,
    },
    last = nil,     -- the count at the last look
    expect = 0,     -- given by the app, not yet seen
    expectAt = 0,   -- when the last give was sent (expect lapses after EXPECT)
    EXPECT = 3.0,
    rise = 0,       -- seen, not yet matched to an item
    riseAt = 0,
    pending = {},   -- {id, at} of our resin items gone, not yet matched
    outAt = -100,   -- when our player's count last went down
    acks = {},      -- {n, at} gives to confirm
    nextLook = 0,
}

S.resin.isResin = function(class)
    return class ~= nil and string.sub(class, 1, 27) == "item_hlvr_crafting_currency"
end

-- Our player's resin count, or nil without a player.
S.resin.count = function()
    local p = localPlayer()
    if p == nil then
        return nil
    end
    local t = {}
    local ok = pcall(function() p:GatherCriteria(t) end)
    if not ok then
        return nil
    end
    return tonumber(t.current_crafting_currency)
end

S.resinGone = function(w, id)
    if S.resin.isResin(w.classOf[id]) then
        table.insert(S.resin.pending, { id = id, at = Time() })
    end
end

-- Whether e is resin our player took out of the backpack just now (the
-- count went down within MATCH seconds and e is near our player).
S.resinFromBackpack = function(e)
    local R = S.resin
    if not R.isResin(e:GetClassname()) or Time() - R.outAt > R.MATCH then
        return false
    end
    local p = localPlayer()
    return p ~= nil and (e:GetAbsOrigin() - p:GetAbsOrigin()):Length() < 128
end

S.resinThink = function(now)
    local R = S.resin
    if now < R.nextLook then
        return
    end
    R.nextLook = now + R.POLL
    local n = R.count()
    if n == nil then
        return
    end
    if R.last ~= nil then
        local d = n - R.last
        if d > 0 then
            local mine = math.min(d, R.expect)
            R.expect = R.expect - mine
            d = d - mine
            if d > 0 then
                R.rise = R.rise + d
                R.riseAt = now
            end
        elseif d < 0 then
            R.outAt = now -- spent, or taken out of the backpack
        end
    end
    R.last = n
    if R.expect > 0 and now - R.expectAt > R.EXPECT then
        R.expect = 0 -- a give seen before our first look, or never landed
    end
    local w = S.world
    -- Matched once the count has stopped rising for SETTLE seconds (a give
    -- lands a frame or more after its command), so several items stored at
    -- once share one rise: each gets its share, the first what is left over.
    if R.rise > 0 and #R.pending > 0 and now - R.riseAt >= R.SETTLE then
        local k = #R.pending
        local each = math.floor(R.rise / k)
        local first = R.rise - each * (k - 1)
        for i = 1, k do
            local p = table.remove(R.pending, 1)
            local n = (i == 1) and first or each
            if n > 0 and w ~= nil and w.ready then
                emit("WRESIN", { { "id", p.id }, { "n", n } })
            end
        end
        R.rise = 0
    end
    if R.rise > 0 and now - R.riseAt > R.MATCH then
        R.rise = 0
    end
    while #R.pending > 0 and now - R.pending[1].at > R.MATCH do
        table.remove(R.pending, 1)
    end
    local i = 1
    while i <= #R.acks do
        local a = R.acks[i]
        if now >= a.at then
            table.remove(R.acks, i)
            emit("RESINADD", { { "n", a.n }, { "now", n } })
        else
            i = i + 1
        end
    end
end

-- hlamp_resin_add <n>: the app gives our player n resin others found.
Convars:RegisterCommand("hlamp_resin_add", function(_, n)
    n = math.floor(tonumber(n) or 0)
    if n <= 0 then
        return
    end
    local R = S.resin
    if R.last == nil then
        R.last = R.count() -- the count before the give, so its rise is seen
    end
    R.expect = R.expect + n
    R.expectAt = Time()
    SendToConsole("hlvr_addresources 0 0 0 " .. n)
    table.insert(S.resin.acks, { n = n, at = Time() + 0.3 })
end, "HLA-MP: give our player resin others found (HM-43)", 0)

-- hlamp_resinq: answers RESIN n=<our player's count> (checks).
Convars:RegisterCommand("hlamp_resinq", function()
    emit("RESIN", { { "n", S.resin.count() or "-" } })
end, "HLA-MP: print our player's resin (checks)", 0)

-- hlamp_wresin <id>: stands in for our player storing resin item id in the
-- backpack (no VR, no backpack): our player's count goes up by what the
-- item is worth and the item is gone, our player its cause.
Convars:RegisterCommand("hlamp_wresin", function(_, idText)
    local w = S.world
    local id = tonumber(idText)
    local e = w and id and w.byId[id]
    local class = id and w and w.classOf[id]
    if not valid(e) or not S.resin.isResin(class) then
        emit("WRESINSTORE", { { "id", id or "-" }, { "ok", 0 } })
        return
    end
    w.cause[id] = Time()
    local worth = S.resin.WORTH[class] or 1
    SendToConsole("hlvr_addresources 0 0 0 " .. worth)
    UTIL_Remove(e)
    -- Reported gone here, as the next look would (our player its cause),
    -- so a slow look can't lose the cause.
    local k = w.known[id] or { flags = 0 }
    w.byId[id] = nil
    w.gone[id] = true
    if not has(k.flags, WF_REMOVED) then
        w.known[id] = { flags = k.flags + WF_REMOVED, hp = k.hp }
    end
    emit("WGONE", { { "id", id }, { "by", "player" } })
    S.resinGone(w, id)
    emit("WRESINSTORE", { { "id", id }, { "ok", 1 }, { "n", worth } })
end, "HLA-MP: stand in for storing resin in the backpack (checks)", 0)

---------------------------------------------------------------------------
-- Weapons found in the world (HM-91; docs/guide.md, "What is shared").
--
-- A weapon lying in the world (the pistol in a1_intro_world_2, the shotgun
-- in a2_headcrabs_tunnel, the SMG later) is an item, shared as one: there
-- is one of it, and whoever picks it up removes it for everyone. Each
-- player's weapons are their own, so without more the others would never
-- get that weapon. Instead every player gets it when anyone picks it up,
-- and the pickup's outputs (OnPlayerPickup: Russell's nags, the shotgun
-- zombies' scene) run once, in the host's game:
--
-- - Our player picks it up (either role): the game gives the weapon and
--   fires OnPlayerPickup as in single player; it is gone by=player only on
--   an explicit sign (HM-111, S.weaponTaken: the item_pickup event, its
--   OnPlayerPickup with our player the activator, or our player gaining a
--   gun of its kind). Gone with none, it is this game's drift (by=world):
--   the host's state puts it back and nobody is given anything.
-- - Host, a client's player picked it up (hlamp_wdo <id> remove): the host
--   fires its OnPlayerPickup with that player's stand-in as the activator
--   (HM-110: the client avatar nearest it), gives
--   its own player the weapon, and removes it; its removal goes out as state.
-- - Client, the host's state says it is gone (hlamp_wset, removed): our
--   player is given the weapon unless they took it themselves.
--
-- A weapon is given with an info_hlvr_equip_player (the entity the game's
-- maps use; EquipNow, allow_removal off, so nothing is taken away), made
-- and removed at once, never shared. A client's game never plays the
-- pickup's story cues by itself (S.cueHookOwn leaves found weapons out);
-- the host's come as cues. Without VR nobody can pick anything up, so
-- hlamp_wtake <id|name> stands in for it, and hlamp_wweapons tells checks
-- what each game did.
---------------------------------------------------------------------------

-- Found weapon item class -> its info_hlvr_equip_player key.
S.WEAPON = {
    item_hlvr_weapon_energygun = "energygun",
    item_hlvr_weapon_shotgun = "shotgun",
    item_hlvr_weapon_rapidfire = "rapidfire",
}

-- This map's found weapons: id -> {class, given = nil|"own"|"client"|"host", picks}.
S.weapons = function(w)
    w.weapon = w.weapon or {}
    return w.weapon
end

-- At ready, or when the host's spawn (or a copy the desync repair made
-- again) is given its id (S.setupKind, once per entity).
S.weaponSetup = function(w, id, e)
    local list = S.weapons(w)
    if list[id] == nil then
        -- picks: the times this game ran its OnPlayerPickup (counted where
        -- it is run; the hook below leaves those runs out).
        list[id] = { class = w.classOf[id], picks = 0 }
    end
    local wp = list[id]
    wp.had = S.weaponHave(wp.class)
    wp.ours = 0 -- runs of ours the old copy's hook never saw
    if not valid(e) then
        return
    end
    -- HM-111: the game's own pickup fires OnPlayerPickup with our player
    -- as the activator: an explicit sign our player took it (on its own
    -- hook name, so the story cue's hook on the output stays).
    hookOut(w, e, "OnPlayerPickup", function(params)
        if (wp.ours or 0) > 0 then
            wp.ours = wp.ours - 1 -- one this addon ran (S.weaponPickup)
        elseif not S.world.replaying and S.byPlayer(params and params.activator) then
            w.cause[id] = Time()
        end
    end)
end

-- HM-111: how many of our player's guns of found weapon item class
-- `class` this game has (hlvr_weapon_energygun for the pistol's item).
S.weaponHave = function(class)
    local key = S.WEAPON[class or ""]
    if key == nil then
        return 0
    end
    local ok, list = pcall(Entities.FindAllByClassname, Entities, "hlvr_weapon_" .. key)
    return (ok and list) and #list or 0
end

-- Runs found weapon id's pickup outputs in this game, our player the
-- activator (the game does this itself when our player picks it up), or
-- `act` (HM-110: the stand-in of the client's player who picked it up).
S.weaponPickup = function(w, id, e, act)
    local wp = S.weapons(w)[id]
    wp.picks = wp.picks + 1
    wp.ours = (wp.ours or 0) + 1 -- the hook in S.weaponSetup leaves it out
    e:FireOutput("OnPlayerPickup", act or Entities:GetLocalPlayer(), e, nil, 0)
end

-- Gives our player the weapon of item class `class` (once per item).
S.weaponGive = function(w, id, why)
    local wp = S.weapons(w)[id]
    if wp == nil or wp.given ~= nil then
        return
    end
    wp.given = why
    local key = S.WEAPON[wp.class or ""]
    local ok, err = pcall(function()
        local kv = { equip_on_mapstart = false, allow_removal = false }
        kv[key] = true
        local q = SpawnEntityFromTableSynchronous("info_hlvr_equip_player", kv)
        w.seen[q] = true -- ours alone, never a shared spawn
        DoEntFireByInstanceHandle(q, "EquipNow", "", 0, nil, nil)
        DoEntFireByInstanceHandle(q, "Kill", "", 0.5, nil, nil)
    end)
    emit("WWEAPON", { { "id", id }, { "weapon", key or "-" }, { "why", why }, { "ok", ok and 1 or 0 } })
    if not ok then
        emit("ERROR", { { "where", "weapon" }, { "what", err } })
    end
end

-- HM-111: whether found weapon id, gone from this game, was picked up by
-- our player, from an explicit sign only: the VR item_pickup event or its
-- own OnPlayerPickup with our player the activator (both mark w.cause), or
-- our player now having one more gun of its kind than while it lay there.
-- Never from where it was: gone from beside our player by the map's logic,
-- a template, physics or a missed late join, it is this game's drift.
S.weaponTaken = function(w, id)
    local wp = w.weapon and w.weapon[id]
    if wp == nil or wp.given ~= nil then
        return false
    end
    return S.causedBy(id) or S.weaponHave(wp.class) > (wp.had or 0)
end

-- A found weapon still lying in this game: our player's guns of its kind
-- now (so a gun gained when it goes is told from one they had before).
S.weaponLook = function(w, id)
    local wp = w.weapon and w.weapon[id]
    if wp ~= nil and wp.given == nil then
        wp.had = S.weaponHave(wp.class)
    end
end

-- HM-111: a found weapon gone with no sign yet waits S.WEAPON_WAIT seconds
-- for one (the gun may be given a moment after the item goes) before it is
-- reported gone: by our player with a sign, else by the world (drift, put
-- back to the host's state). Called each look.
S.WEAPON_WAIT = 1.0
S.weaponWaits = function(w)
    for id, t in pairs(w.weaponWait or {}) do
        local taken = S.weaponTaken(w, id)
        if taken or Time() - t > S.WEAPON_WAIT then
            w.weaponWait[id] = nil
            emit("WGONE", { { "id", id }, { "by", taken and "player" or "world" } })
            if taken then
                S.weaponMine(w, id)
            end
        end
    end
end

-- Our player picked found weapon id up: the game gave it already.
S.weaponMine = function(w, id)
    local wp = w.weapon and w.weapon[id]
    if wp ~= nil and wp.given == nil then
        wp.given = "own"
        wp.picks = wp.picks + 1 -- the game ran its pickup outputs
        emit("WWEAPON", { { "id", id }, { "weapon", S.WEAPON[wp.class or ""] or "-" }, { "why", "own" },
            { "ok", 1 } })
    end
end

-- Host: a client's player picked found weapon id up.
S.weaponByClient = function(w, id, e)
    local wp = S.weapons(w)[id]
    if wp == nil then
        S.weaponSetup(w, id, e)
        wp = S.weapons(w)[id]
    end
    if wp.given == nil then
        -- HM-110: the activator is the stand-in of the client's player
        -- nearest the weapon (a removal names no slot).
        S.weaponPickup(w, id, e, S.standIn(S.nearestSlot(e)))
        S.weaponGive(w, id, "client")
    end
    UTIL_Remove(e)
end

-- Client: the host's state removes found weapon id (someone picked it up).
S.weaponFromHost = function(w, id)
    if w.role == "client" and w.weapon ~= nil and w.weapon[id] ~= nil then
        S.weaponGive(w, id, "host")
    end
end

-- hlamp_wtake <id|name>: stands in for our player picking up found weapon
-- id (no VR, no hands): the game's pickup outputs run in this game, our
-- player is given the weapon, and the item is gone, our player its cause.
-- Answers WTAKE id= ok=.
Convars:RegisterCommand("hlamp_wtake", function(_, what)
    local w = S.world
    local id = tonumber(what)
    if w ~= nil and id == nil and what ~= nil then
        for i, n in pairs(w.nameOf) do
            if n == what and w.weapon ~= nil and w.weapon[i] ~= nil and valid(w.byId[i]) then
                id = i
            end
        end
    end
    local e = w and id and w.byId[id]
    local wp = w and id and w.weapon and w.weapon[id]
    if not valid(e) or wp == nil then
        emit("WTAKE", { { "id", id or "-" }, { "ok", 0 } })
        return
    end
    w.cause[id] = Time()
    S.weaponPickup(w, id, e)
    S.weaponGive(w, id, "own")
    UTIL_Remove(e)
    -- Reported gone here, as the next look would (our player its cause).
    local k = w.known[id] or { flags = 0 }
    w.byId[id] = nil
    w.gone[id] = true
    if not has(k.flags, WF_REMOVED) then
        w.known[id] = { flags = k.flags + WF_REMOVED, hp = k.hp }
    end
    emit("WGONE", { { "id", id }, { "by", "player" } })
    emit("WTAKE", { { "id", id }, { "ok", 1 } })
end, "HLA-MP: stand in for our player picking up a found weapon (checks)", 0)

-- hlamp_wvanish <id> (HM-111, checks): removes shared entity id from this
-- game with no pickup, hit or cause, as the map's own logic would; the
-- addon finds it gone on its next look, as it would that. Answers WVANISH
-- id= ok=.
Convars:RegisterCommand("hlamp_wvanish", function(_, idText)
    local w = S.world
    local id = tonumber(idText)
    local e = w and id and w.byId[id]
    if not valid(e) then
        emit("WVANISH", { { "id", id or "-" }, { "ok", 0 } })
        return
    end
    UTIL_Remove(e)
    emit("WVANISH", { { "id", id }, { "ok", 1 } })
end, "HLA-MP: remove a shared entity as the map's logic would (checks)", 0)

-- hlamp_wweapons: answers WWEAPONS list=<id:class:given:picks,...> (checks).
Convars:RegisterCommand("hlamp_wweapons", function()
    local w = S.world
    local parts = {}
    for id, wp in pairs((w and w.weapon) or {}) do
        table.insert(parts, string.format("%d:%s:%s:%d", id, S.WEAPON[wp.class or ""] or "-",
            wp.given or "-", wp.picks))
    end
    table.sort(parts)
    emit("WWEAPONS", { { "list", #parts > 0 and table.concat(parts, ",") or "-", 400 } })
end, "HLA-MP: print this map's found weapons (checks)", 0)

emit("HELLO", { { "version", HLAMP_VERSION }, { "map", mapName() } })
