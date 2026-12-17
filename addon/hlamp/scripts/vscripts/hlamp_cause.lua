-- HLA-MP: who caused it, a module of hlamp_main.lua (P-5).
--
-- What it holds: who caused a change (HM-41): whether an entity is the
-- local player or one of its things (byPlayer), what the player picked up,
-- let go or broke, and the client's watch that marks changes the player
-- caused (watchCauses), and the console commands that act as the player
-- or the world (hlamp_wtest, hlamp_wout, hlamp_wnamed, hlamp_wturn). It
-- hands localPlayer on to the modules after it.
--
-- hlamp_main.lua loads it near its end with DoIncludeScript into its own
-- scope, every time hlamp_main starts (docs/research/lua-modules.md), so it
-- sees the same HLAMP table. It can't see hlamp_main.lua's locals: the
-- helpers it uses come through S, below.

local S = HLAMP
local emit = S.emit
local valid = S.valid
local fire = S.fire
local fmt = S.fmt
local health = S.health
local transformOf = S.transformOf
local W = S.W
local DAMAGE_OUTPUTS = S.DAMAGE_OUTPUTS
local CAUSE_WINDOW = S.CAUSE_WINDOW
local GRAB_RANGE = S.GRAB_RANGE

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
                if name == nil or name == "" or (okN and S.cueBase(n) == name) then -- HM-355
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

-- For the modules loaded after this one.
S.localPlayer = localPlayer
