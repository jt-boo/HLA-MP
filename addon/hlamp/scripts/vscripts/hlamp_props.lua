-- HLA-MP: physics props, a module of hlamp_main.lua (P-5).
--
-- What it holds: physics props (HM-31): each shared prop's mode (mine,
-- host or player), claims, moves and rests, drift put back, props riding
-- an avatar hand, thrown, pushed and broken props, glass, and their console
-- commands (hlamp_wown, hlamp_wpark, hlamp_wride, hlamp_wgrab, hlamp_wthrow,
-- hlamp_wpush, hlamp_wbreak, hlamp_wprops, hlamp_wplace, hlamp_wpupsolid,
-- ...). It hands setAt on to the modules after it.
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
local transformOf = S.transformOf
local wrap = S.wrap
local vec3 = S.vec3
local prefixed = S.prefixed
local W = S.W
local localPlayer = S.localPlayer
local moved = S.moved
local PROP_FAST = S.PROP_FAST
local PROP_SLOW = S.PROP_SLOW
local MOVING = S.MOVING
local MOVES_PER_LINE = S.MOVES_PER_LINE
local FOLLOW_WAIT = S.FOLLOW_WAIT
local GRACE = S.GRACE
local SETTLE = S.SETTLE
local SETTLE_MAX = S.SETTLE_MAX
local STILL_STEP = S.STILL_STEP
local REST_TOL = S.REST_TOL
local REST_ANG = S.REST_ANG
local REST_HOLD = S.REST_HOLD
local REST_FIXES = S.REST_FIXES
local DRIFT_TIME = S.DRIFT_TIME
local DRIFT_UNITS = S.DRIFT_UNITS
local BODY_REACH = S.BODY_REACH
local THROW_MAX = S.THROW_MAX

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

-- HM-376: off its rest by more than REST_HOLD (units or degrees), the
-- closer hold for a prop no constraint holds, in every game.
local function offHold(t, r)
    if t == nil or r == nil then
        return false
    end
    local d = math.sqrt((t[1] - r[1]) ^ 2 + (t[2] - r[2]) ^ 2 + (t[3] - r[3]) ^ 2)
    return d > REST_HOLD or turnApart(t, r) > REST_HOLD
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
    p.holdHand, p.holdOff = nil, nil -- HM-358
    if p.holdSent then
        p.holdSent = false
        emit("WHOLD", { { "id", id }, { "hand", "-" }, { "at", "none" } })
    end
end

S.letGo = letGo

-- HM-358: where a held prop sits in our player's hand, measured against the
-- hand as the POSE line reports it (the glove the game draws), both read at
-- the same moment: WHOLD id hand at=<the prop> hat=<the hand>. Measured at
-- the pickup, the prop was often still on its way into the hand (a crate
-- showed above the other game's hand, tilted, a mug beside it), and the
-- hand taken from the app's last pose was up to a pose old. So it is sent
-- again whenever the prop's place in the hand changes by HOLD_MOVE units or
-- HOLD_TURN degrees (it settles into the grip, the player takes a new grip,
-- a heavy prop sags), at most every HOLD_EVERY seconds.
S.HOLD_MOVE = 0.5
S.HOLD_TURN = 2
S.HOLD_EVERY = 0.1

local function turnDiff(a, b)
    return math.abs((a - b + 180) % 360 - 180)
end

S.sendHold = function(w, id, now)
    local p = w.prop and w.prop[id]
    local e = w.byId[id]
    if p == nil or p.holdHand == nil or not valid(e) or S.handAt == nil then
        return
    end
    local h = S.handAt(p.holdHand)
    local t = transformOf(e)
    if h == nil or t == nil then
        return
    end
    local off = S.relative(h, t)
    local o = p.holdOff
    if o ~= nil then
        if now - (p.holdAt or 0) < S.HOLD_EVERY then
            return
        end
        local moved = math.sqrt((off[1] - o[1]) ^ 2 + (off[2] - o[2]) ^ 2 + (off[3] - o[3]) ^ 2)
        if moved < S.HOLD_MOVE and turnDiff(off[4], o[4]) < S.HOLD_TURN
            and turnDiff(off[5], o[5]) < S.HOLD_TURN and turnDiff(off[6], o[6]) < S.HOLD_TURN then
            return
        end
    end
    p.holdOff = off
    p.holdAt = now
    p.holdSent = true
    w.holdSends = (w.holdSends or 0) + 1
    emit("WHOLD", { { "id", id }, { "hand", p.holdHand }, { "at", fmt(t) }, { "hat", fmt(h) } })
end

-- HM-358: every props look, each prop our player holds in a hand.
S.holdTick = function(w, now)
    for id, p in pairs(w.prop) do
        if p.held and p.holdHand ~= nil and p.mode == "mine" then
            S.sendHold(w, id, now)
        end
    end
end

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
        -- HM-358: the event says which hand grabbed (1 left, 2 right);
        -- else the hand nearest the prop.
        local tip = data and tonumber(data.vr_tip_attachment)
        if tip == 1 or tip == 2 then
            hand = tip - 1
        end
        if hand ~= nil then
            p.holdHand, p.holdOff = hand, nil
            S.sendHold(w, id, Time())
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
    -- HM-358: what our player holds is part of its hands: a prop carried in
    -- or on it (a pot in a held crate) moves by our player's doing, so it is
    -- claimed and sent, and follows the crate in other games.
    local w = S.world
    for hid, hp in pairs((w and w.prop) or {}) do
        local he = w.byId[hid]
        if hp.held and hp.mode == "mine" and he ~= e and valid(he) then
            local okHC, hc = pcall(function() return he:GetCenter() end)
            local okHB, hmins = pcall(function() return he:GetBoundingMins() end)
            local okHR, hmaxs = pcall(function() return he:GetBoundingMaxs() end)
            if okHC and okHB and okHR then
                local hr = math.max(math.abs(hmins.x), math.abs(hmins.y), math.abs(hmins.z), math.abs(hmaxs.x),
                    math.abs(hmaxs.y), math.abs(hmaxs.z))
                local hv = Vector(hr, hr, hr)
                table.insert(boxes, { hc - hv, hc + hv })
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
-- parked|swing> at=<where it was>. Counted per cause in w.stirs. HM-362:
-- by=own did=claim: ours moved again after we sent its rest, claimed anew.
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
    S.holdTick(w, now) -- HM-358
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
                    and offHold(t, p.rest) then
                    -- Settled a little off its exact rest: put it back asleep.
                    setMotion(e, false)
                    setAt(e, p.rest)
                    p.enableAt = now + 2 * PROP_FAST
                    p.fixes = p.fixes + 1
                    w.corrected = w.corrected + 1
                    t = p.rest
                elseif not p.moving and isStill and now >= p.grace and p.rest ~= nil
                    and offHold(t, p.rest) and p.mode == "mine" then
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
                elseif (now < p.grace and isStill)
                    or ((now < p.grace or drifting(p, t, now)) and not isStill
                        and not select(2, S.stirCause(w, id, e))) then
                    -- settling by itself after being set at its rest: put
                    -- back once still. HM-362: unless our player moves it
                    -- (its input or a touch): a push in the second after a
                    -- rest was set wasn't claimed, and once still it was set
                    -- back at that rest, units from where the push left it.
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
                elseif p.fixes < REST_FIXES and offHold(t, p.rest) then
                    setMotion(e, false)
                    setAt(e, p.rest)
                    p.enableAt = now + 2 * PROP_FAST
                    p.fixes = p.fixes + 1
                    w.corrected = w.corrected + 1
                    t = p.rest
                elseif offHold(t, p.rest) and not S.touchesUs(e) then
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
    -- HM-377: "refused" last: the host refused our claim (our player is out
    -- of reach; a board it shot fell, and the fall counted as its doing).
    -- Ours lets go and follows the host's: never claimed again from where
    -- it is (HM-362), nor for that shot (its cause is forgotten), only once
    -- our player really touches or takes it.
    local nargs = select("#", ...)
    local refused = nargs > 0 and select(nargs, ...) == "refused"
    if refused and w.cause then
        w.cause[id] = nil
    end
    local now = Time()
    local old = p.mode
    p.mode = mode
    w.replaying = true
    local ok, err = pcall(function()
        if rest ~= nil then
            if p.riding then
                unride(e, p)
            end
            -- HM-362: our game simulated it and sent where it rested, and
            -- our player pushed or took it again before that came back:
            -- ours is elsewhere now (or in a hand). Set back at the old
            -- rest, it jumped several units from where the push left it,
            -- in our game only. Claimed again instead, from where it is.
            if w.role == "client" and old == "mine" and mode == "host" and not refused and not p.frozen
                and not S.stillTied(p) and (p.held or offRest(transformOf(e), rest)) then
                p.rest = rest
                p.fixes = 0
                p.backs = 0
                p.parked = false
                p.followT = nil
                p.holdOff = nil -- a held one's place in the hand goes out again
                p.taken = false
                S.stir(w, id, "own", "claim", transformOf(e))
                takeProp(w, id, true)
                if not p.held then
                    p.releasedAt = Time()
                end
                return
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
-- upward for the drop. Answers WTHROWN. HM-336: with dx dy, from that
-- side of the target (dist units out) instead of our player's, so two
-- games can throw alike (pair --hits; on the host, at the host's enemy),
-- and dz units higher (a drum set at a headcrab's middle is half in the
-- floor). HM-372: with dz the prop is stood upright and aimed no lower than
-- its lowest point clearing the floor under the target by THROW_CLEAR, and
-- WTHROWN says by how much it was raised (up=).
local THROW_CLEAR = 3
Convars:RegisterCommand("hlamp_wthrowat", function(_, idText, npcText, speedText, distText, dxText, dyText, dzText)
    local w = W()
    local id = tonumber(idText) or -1
    local p = w.prop and w.prop[id]
    local e = w.byId[id]
    local n = w.npc[tonumber(npcText) or -1]
    -- HM-70: or any listed entity (a window), when it is no enemy.
    local te = (n ~= nil and n.puppet) or w.byId[tonumber(npcText) or -1]
    local pl = localPlayer()
    local pre = valid(e) and e:GetCenter() or nil
    local from, tgt, aimUp = nil, nil, 0
    local function answer(ok, why, mass)
        local function at(v)
            return v and string.format("%.0f,%.0f,%.0f", v.x, v.y, v.z) or "-"
        end
        emit("WTHROWN", { { "id", id }, { "npc", npcText or "-" }, { "ok", ok and 1 or 0 }, { "why", why },
            { "mass", mass or "-" }, { "pre", at(pre) }, { "from", at(from) }, { "to", at(tgt) },
            { "now", at(valid(e) and e:GetCenter() or nil) }, { "up", string.format("%.0f", aimUp) } })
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
    if tonumber(dxText) ~= nil and tonumber(dyText) ~= nil then
        flat = Vector(tonumber(dxText), tonumber(dyText), 0)
        apart = dist + 48
    end
    if apart < 1 or flat:Length() < 1e-3 then
        flat = Vector(1, 0, 0)
    end
    flat = flat:Normalized()
    -- Set there frozen; let go a moment later (a moving physics body
    -- doesn't follow SetAbsOrigin at once: the throw went from where it
    -- was).
    setMotion(e, false)
    if tonumber(dzText) ~= nil then
        -- HM-372: stood upright, and aimed no lower than its lowest point
        -- clearing the floor under the target by THROW_CLEAR, so it can't
        -- touch the floor before the enemy (aimed at a headcrab's middle it
        -- reached the floor first, and the floor bounce was read as the
        -- strike). Its way only falls, so its end is its lowest.
        pcall(function() e:SetAngles(0, 0, 0) end)
        local mins, maxs = e:GetBoundingMins(), e:GetBoundingMaxs()
        local half = (maxs.z - mins.z) * 0.5
        local tr = { startpos = tgt, endpos = tgt - Vector(0, 0, 600), mask = 33570827, ignore = te }
        if pcall(TraceLine, tr) and tr.hit and tr.pos ~= nil and not tr.startsolid then
            aimUp = math.max(0, tr.pos.z + half + THROW_CLEAR - tgt.z)
        end
        tgt = tgt + Vector(0, 0, aimUp)
    end
    from = tgt + flat * math.max(40, math.min(dist, apart - 48)) + Vector(0, 0, tonumber(dzText) or 0)
    e:SetAbsOrigin(from + (e:GetAbsOrigin() - e:GetCenter()))
    local dir = (tgt - from):Normalized()
    local lift = 386 * (dist / speed) * 0.5
    -- HM-343: the target and the throw's offset from it go along, so the
    -- throw is set again from where the target is when it is let go (a
    -- hovering manhack moved in the 0.1 s and the drum passed it).
    S.throwLater = { id = id, vel = dir * speed + Vector(0, 0, lift), due = Time() + 0.1,
        te = te, off = from - tgt, speed = speed, lift = lift, up = aimUp }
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

-- For the modules loaded after this one.
S.setAt = setAt
