-- HLA-MP: doors, buttons and triggers, a module of hlamp_main.lua (P-5).
--
-- What it holds: doors, buttons and triggers (HM-30): which entities are
-- doors, buttons and triggers, what each one's outputs say happened, how a
-- door's state, a button's presses and a trigger's touch are put right in
-- the other game, the trigger stand-ins, and the helpers the later modules
-- share (hookOut, by, within, playerPoints).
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
local WF_OPEN = S.WF_OPEN
local WF_LOCKED = S.WF_LOCKED
local WF_MOVING = S.WF_MOVING
local RANDOM_LOGIC = S.RANDOM_LOGIC
local wordSet = S.wordSet
local CAUSE_WINDOW = S.CAUSE_WINDOW
local DOORS = S.DOORS
local PRESS = S.PRESS
local TOUCH = S.TOUCH
local DOOR_OUTPUTS = S.DOOR_OUTPUTS
local DOOR_STEP = S.DOOR_STEP
local DOOR_AWAY = S.DOOR_AWAY
local DOOR_STILL = S.DOOR_STILL
local DOOR_GRACE = S.DOOR_GRACE
local DOOR_NEAR = S.DOOR_NEAR
local DOOR_PLACE = S.DOOR_PLACE
local DOOR_ANSWER = S.DOOR_ANSWER
local PRESS_ECHO = S.PRESS_ECHO
local TOUCH_WAIT = S.TOUCH_WAIT
local TOUCH_ROOM = S.TRIGGER_ROOM
local has = S.has
local prefixed = S.prefixed
local fire = S.fire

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

-- HM-366: a trigger output that fires a point_teleport aimed at !player (a
-- zombie clip's teleport_player_away_from_zombie) is a row act whose input
-- is S.TELEPORT_ACT and whose param is the teleport's name. When the host's
-- game fires such a trigger for a client's player, its own teleport is
-- renamed until the queued Teleport has missed it (an input is delivered
-- by name, so a queued one misses a renamed entity), so the host's player
-- stays put; the client's game fires its own copy of the teleport, whose
-- !player is its own player (hlamp_wact).
S.TELEPORT_ACT = "HLAMP_Teleport"
S.HELD_SUFFIX = "_hlamp_held"
S.HELD_EXTRA = 0.25 -- seconds past the output's delay before the name is given back

-- Host: renames each teleport named `name` until `delay` seconds (plus
-- S.HELD_EXTRA) from now; S.heldThink gives the names back.
S.holdTeleport = function(w, name, delay)
    if name == nil or name == "" or name == "-" then
        return
    end
    w.heldTeleports = w.heldTeleports or {}
    local list = {}
    local okF, found = pcall(Entities.FindAllByName, Entities, name)
    if okF and type(found) == "table" then
        list = found
    end
    local due = Time() + (delay or 0) + S.HELD_EXTRA
    for _, t in ipairs(list) do
        if valid(t) and pcall(function() t:SetEntityName(name .. S.HELD_SUFFIX) end) then
            table.insert(w.heldTeleports, { e = t, name = name, due = due })
        end
    end
    -- Already held (two touches close together): keep it held until the later one.
    for _, h in ipairs(w.heldTeleports) do
        if h.name == name and h.due < due then
            h.due = due
        end
    end
end

-- Host, each tick: gives held teleports their names back once due.
S.heldThink = function(w, now)
    local held = w.heldTeleports
    if held == nil or #held == 0 then
        return
    end
    for i = #held, 1, -1 do
        local h = held[i]
        if not valid(h.e) then
            table.remove(held, i)
        elseif now >= h.due then
            pcall(function() h.e:SetEntityName(h.name) end)
            table.remove(held, i)
        end
    end
end

-- Host: fires output `out` of e for the client's player in `slot`, its
-- stand-in the activator; a trigger's outputs aimed at !activator go to
-- that client's game too (WACT), and a teleport aimed at !player moves only
-- that client's player (HM-366: S.TELEPORT_ACT).
S.fireFor = function(w, e, out, slot)
    local row = TOUCH[e:GetClassname()] and S.triggerRow(e)
    if type(row) == "table" then
        for _, a in ipairs(row) do
            if a.out == out and a.input == S.TELEPORT_ACT then
                S.holdTeleport(w, a.param, a.delay)
            end
        end
    end
    e:FireOutput(out, S.standIn(slot), e, nil, 0)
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
    for _, o in ipairs(feed[S.cueBase(e:GetName())] or {}) do -- HM-355: a cue's base name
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
            dir = 0, inner = "closed", locked = false, sent = 0, sentAt = t, sentSide = 0 }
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

-- HM-360: which way a door turned from where it stood closed: 1 when its
-- yaw grew (it turned counter-clockwise, seen from above), 2 when it
-- shrank, 0 when it hasn't turned enough to tell (or turns about another
-- axis). Doors that open either way pick a side from where the player
-- stands; a plain Open in the other game picked its own (the door the
-- tester pushed open inward swung outward there, then snapped back).
local DOOR_SIDE_MIN = 0.25
local function doorSide(d, t)
    if t == nil or d.base == nil then
        return 0
    end
    local turn = wrap(t[5] - d.base[5])
    if turn > DOOR_SIDE_MIN then
        return 1
    elseif turn < -DOOR_SIDE_MIN then
        return 2
    end
    return 0
end

-- HM-360: opens door e (id) turning to `side` (doorSide's numbers). A
-- door's origin is its hinge, so a yaw that grows moves the leaf's centre
-- towards the hinge-to-centre line turned 90 degrees counter-clockwise;
-- the door is opened away from a helper placed on the other side
-- (OpenAwayFrom, as the maps' own logic does). With no side, or a door
-- whose centre can't be read, it is a plain Open.
local function openToward(w, id, e, side)
    if side ~= 1 and side ~= 2 then
        fire(e, "Open")
        return
    end
    local ok, o, c = pcall(function() return e:GetAbsOrigin(), e:GetCenter() end)
    local lx, ly = 0, 0
    if ok and o ~= nil and c ~= nil then
        lx, ly = c.x - o.x, c.y - o.y
    end
    local len = math.sqrt(lx * lx + ly * ly)
    if len < 1 then
        fire(e, "Open")
        return
    end
    -- Measured where it stands closed: a door already ajar is turned back
    -- (sides are told from the closed door).
    local d = w.door[id]
    local t = transformOf(e)
    if d ~= nil and d.base ~= nil and t ~= nil then
        local a = math.rad(-wrap(t[5] - d.base[5]))
        lx, ly = lx * math.cos(a) - ly * math.sin(a), lx * math.sin(a) + ly * math.cos(a)
    end
    -- The leaf's way for a growing yaw, as a unit vector.
    local nx, ny = -ly / len, lx / len
    local k = (side == 1) and -64 or 64
    c = Vector(o.x + lx, o.y + ly, c.z)
    local name = "hlamp_door_away_" .. id
    w.doorAway = w.doorAway or {}
    local h = w.doorAway[id]
    if not valid(h) then
        h = SpawnEntityFromTableSynchronous("info_target", { targetname = name, origin = "0 0 0" })
        w.doorAway[id] = h
    end
    if not valid(h) then
        fire(e, "Open")
        return
    end
    h:SetAbsOrigin(Vector(c.x + nx * k, c.y + ny * k, c.z))
    fire(e, "OpenAwayFrom", name)
end
S.doorSide = doorSide
S.openToward = openToward

-- Applies the host's door state in a client's game, so it converges from
-- any start: Unlock and Open when the host's is open or opening (a door
-- that opened isn't locked), Close when closed or closing, Lock when the
-- host's is locked. An Open or Close is fired only when the door isn't
-- already that way (the game ignores it anyway: docs/research/chapter.md),
-- or with `force`. Where the host's door stopped is placed by doorLook once
-- ours has settled too. HM-360: `side` (the state's count for a door) is
-- which way the host's door turned, and ours opens that way too.
local function applyDoor(w, id, e, flags, old, rest, force, side)
    local d = w.door[id]
    local open = has(flags, WF_OPEN)
    if side ~= nil then
        d.side = side
    end
    if open then
        if force or not (d.inner == "open" or d.inner == "opening") then
            fire(e, "Unlock")
            openToward(w, id, e, d.side)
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
    -- HM-360: which way it turned, sent with every report.
    local side = doorSide(d, t)
    if w.role == "host" then
        if flags ~= d.sent or side ~= d.sentSide or (settled and apart(t, d.sentAt) > DOOR_PLACE) then
            d.sent, d.sentAt, d.sentSide = flags, t, side
            emit("WDOOR", { { "id", id }, { "flags", flags },
                { "at", settled and fmt(t) or "none" }, { "by", who and "player" or "world" },
                { "side", side } })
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
                { "by", who and "player" or "world" }, { "side", side } })
        elseif now - d.asked > DOOR_ANSWER then
            -- The host never changed its door (locked there, or refused):
            -- ours goes back to the host's.
            emit("WBACK", { { "id", id }, { "why", "no_answer" } })
            applyDoor(w, id, e, known, known, d.rest, true, nil)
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

S.pressOutput = pressOutput
S.applyDoor = applyDoor
S.applyPress = applyPress
S.doorLook = doorLook
S.touchLook = touchLook
S.touchRequest = touchRequest

-- For the modules loaded after this one.
S.hookOut = hookOut
S.within = within
S.by = by
S.playerPoints = playerPoints
