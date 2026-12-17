-- HLA-MP: the console commands, a module of hlamp_main.lua (P-5).
--
-- What it holds: the commands for checks and players (hlamp_ping,
-- hlamp_time, hlamp_testnpc, hlamp_rate, hlamp_add, hlamp_remove,
-- hlamp_pose, hlamp_gear, hlamp_dump) and hlamp_entdump for research. The systems'
-- own commands are in their modules.
--
-- hlamp_main.lua loads it with DoIncludeScript into its own scope, every
-- time hlamp_main starts (docs/research/lua-modules.md), so it sees the
-- same HLAMP table. It can't see the other files' locals: the helpers it
-- uses come through S, below, and the ones later files use are handed over
-- at its end.

local S = HLAMP
local emit = S.emit
local mapName = S.mapName
local fmt = S.fmt
local transformOf = S.transformOf
local valid = S.valid
local slotNumber = S.slotNumber
local removeAvatar = S.removeAvatar
local spawnSlot = S.spawnSlot
local partsOk = S.partsOk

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
    -- HM-268: through S.spawnReady, answered once it is made.
    S.spawnReady(class or "npc_headcrab", {
        origin = string.format("%s %s %s", at.x, at.y, at.z),
        targetname = "hlamp_testnpc",
    }, function(e)
        if e ~= nil then
            S.testNpc = e
        end
        emit("TESTNPC", { { "ok", e ~= nil and 1 or 0 } })
    end)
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

-- hlamp_tagturn <degrees>: for checks, turns every name tag this much past
-- facing our player (0 normally; 180 if the text faces away). Answers
-- TAGTURN deg=<n>.
Convars:RegisterCommand("hlamp_tagturn", function(_, deg)
    S.TAG_TURN = tonumber(deg) or 0
    emit("TAGTURN", { { "deg", S.TAG_TURN } })
end, "HLA-MP: turn the name tags past facing us (checks)", 0)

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

-- HM-357: reads five finger curls (0 to 1) from args starting at i, or "-"
-- for none (an open hand). Returns them, the next index and whether it read.
local function readFingers(args, i)
    if args[i] == "-" then
        return nil, i + 1, true
    end
    local f = {}
    for j = 0, 4 do
        local v = tonumber(args[i + j])
        if v == nil or v ~= v then
            return nil, i, false
        end
        f[j + 1] = math.max(0, math.min(1, v))
    end
    return f, i + 5, true
end

-- hlamp_gear <slot> <left: 5 numbers or -> <right: 5 numbers or ->
--            <held: kind l|r and 6 numbers, or ->
-- HM-357: sets a slot's fingers (thumb, index, middle, ring, pinky; 0 open
-- to 1 closed) and the weapon in its hand (kind as the session's codes, the
-- hand, and its place relative to that hand). The desktop app sends it when
-- they change. Silent when all is well; a broken one prints GEAR_BAD. A
-- slot with no avatar is ignored.
Convars:RegisterCommand("hlamp_gear", function(_, ...)
    local args = { ... }
    local slot = slotNumber(args[1])
    local lf, rf, held, i, ok
    if slot ~= nil then
        lf, i, ok = readFingers(args, 2)
        if ok then
            rf, i, ok = readFingers(args, i)
        end
        if ok then
            if args[i] == "-" then
                i = i + 1
            else
                local kind = tonumber(args[i])
                local hand = args[i + 1]
                local at
                at, i = readTransform(args, i + 2)
                if kind == nil or (hand ~= "l" and hand ~= "r") or at == nil then
                    ok = false
                else
                    held = { kind = kind, hand = hand, at = at }
                end
            end
        end
    end
    if slot == nil or not ok or i <= #args then
        emit("GEAR_BAD", { { "args", #args } })
        return
    end
    local gear = { lf = lf, rf = rf, held = held }
    if S.waiting[slot] ~= nil then
        S.waiting[slot].gear = gear
        return
    end
    local av = S.slots[slot]
    if av ~= nil then
        av.gear = gear
        local okD, err = pcall(S.drawGear, av)
        if not okD then
            emit("ERROR", { { "where", "gear" }, { "what", err } })
        end
    end
end, "HLA-MP: set other players' fingers and held weapons", 0)

-- hlamp_tips: HM-358: how far the fingertip calibration got: TIPS
-- state=<none|open|shut|done> left=<5 digits> right=<5 digits>, a digit per
-- finger (thumb to pinky): 1 read from the glove's tip, 0 from the
-- controller; - when that side has none. llive / rlive: 1 once that hand's
-- glove tips were seen to move (only then are they used).
Convars:RegisterCommand("hlamp_tips", function()
    local state, l, r, ll, rl = S.tipsState()
    emit("TIPS", { { "state", state }, { "left", l }, { "right", r }, { "llive", ll }, { "rlive", rl } })
end, "HLA-MP: how our fingers are read (checks)", 0)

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
            { "lfing", S.fmtFingers(av.gear and av.gear.lf) },
            { "rfing", S.fmtFingers(av.gear and av.gear.rf) },
            { "held", S.fmtHeld(av.gear and av.gear.held) },
            { "gun", valid(av.gun) and av.gun:GetModelName() or "none" },
            { "gunat", fmt(transformOf(av.gun)) },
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

S.vec3 = vec3
