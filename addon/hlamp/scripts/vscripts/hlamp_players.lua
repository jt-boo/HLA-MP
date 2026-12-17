-- HLA-MP: players and avatars, a module of hlamp_main.lua (P-5).
--
-- What it holds: the local player's pose (localPose, with each hand's
-- fingers and the weapon in a hand, HM-357), other players' avatars in
-- numbered slots (a headset, two hands in gloves, the weapon held and a
-- name tag: the models, adding, removing and spawning them), moving them
-- smoothly towards their newest pose, and the think (smoothing every frame,
-- a POSE line at the set rate, and the world, level and resin thinks).
-- hlamp_main.lua starts the think (S.think) right after loading it.
--
-- hlamp_main.lua loads it with DoIncludeScript into its own scope, every
-- time hlamp_main starts (docs/research/lua-modules.md), so it sees the
-- same HLAMP table. It can't see the other files' locals: the helpers it
-- uses come through S, below, and the ones later files use are handed over
-- at its end.

local S = HLAMP
local emit = S.emit
local fmt = S.fmt
local wrap = S.wrap
local valid = S.valid
local transformOf = S.transformOf

-- Models of an avatar. KCOM used the same ones (docs/research/kcom.md);
-- hlamp_main.lua precaches them, so they load even in maps that don't use
-- them.
local MODEL_HEAD = "models/props/choreo_office/headset_prop.vmdl"
local MODEL_LEFT = "models/hands/alyx_glove_left.vmdl"
local MODEL_RIGHT = "models/hands/alyx_glove_right.vmdl"

-- HM-357: an avatar's hand is Alyx's hand model (the one the game draws for
-- our own hands), with the glove above following its bones. The hand model
-- bends its fingers by pose parameters, each 0 (open) to 1 (closed); a
-- glove has no animation of its own. Probed in a desktop game: finger_index
-- at 1 brings the glove's index_finger_tip from about 4.3 units ahead of
-- the hand to 0.3, at 0.5 halfway; the others alike.
local MODEL_HAND_LEFT = "models/hands/alyx_hand_left.vmdl"
local MODEL_HAND_RIGHT = "models/hands/alyx_hand_right.vmdl"
local FINGERS = { "finger_thumb", "finger_index", "finger_middle", "finger_ring", "finger_pinky" }

-- HM-357: what a hand can hold, by the class of the hand's attachment (the
-- weapon_switch event's names; an empty hand's is hand_use_controller), as
-- the session's codes (hlamp_net::held), and the model drawn for each.
-- These models aren't loaded in every map, so they are made with
-- S.spawnReady (HM-268): made at once when loaded, else a moment later.
local HELD_KIND = {
    hlvr_weapon_energygun = 1,
    hlvr_weapon_shotgun = 2,
    hlvr_weapon_rapidfire = 3,
    hlvr_multitool = 4,
}
local HELD_MODEL = {
    [1] = "models/weapons/vr_alyxgun/vr_alyxgun.vmdl",
    [2] = "models/weapons/vr_shotgun/vr_shotgun.vmdl",
    [3] = "models/weapons/vr_ipistol/vr_ipistol.vmdl",
    [4] = "models/weapons/vr_alyxtool/alyx_tool.vmdl",
}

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

-- HM-357: Source's axes of angles (pitch, yaw, roll in degrees): forward,
-- left and up, each a direction in the world (AngleMatrix's columns).
local function axes(p, y, r)
    p, y, r = math.rad(p), math.rad(y), math.rad(r)
    local sp, cp = math.sin(p), math.cos(p)
    local sy, cy = math.sin(y), math.cos(y)
    local sr, cr = math.sin(r), math.cos(r)
    return { cp * cy, cp * sy, -sp },
        { sr * sp * cy - cr * sy, sr * sp * sy + cr * cy, sr * cp },
        { cr * sp * cy + sr * sy, cr * sp * sy - sr * cy, cr * cp }
end

local function dot(a, b)
    return a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
end

-- HM-357: transform `t` as seen from transform `base` (a held weapon from
-- its hand): the place and angles that, given to an entity parented to
-- `base` (SetLocalOrigin, SetLocalAngles), put it at `t`. Rounded to 0.1
-- units and 1 degree, so a weapon held still reports the same each time.
local function relative(base, t)
    local bf, bl, bu = axes(base[4], base[5], base[6])
    local tf, tl, tu = axes(t[4], t[5], t[6])
    local d = { t[1] - base[1], t[2] - base[2], t[3] - base[3] }
    local f = { dot(bf, tf), dot(bl, tf), dot(bu, tf) }
    local l = { dot(bf, tl), dot(bl, tl), dot(bu, tl) }
    local u = { dot(bf, tu), dot(bl, tu), dot(bu, tu) }
    local xy = math.sqrt(f[1] * f[1] + f[2] * f[2])
    local pitch = math.deg(math.atan2(-f[3], xy))
    local yaw, roll
    if xy > 0.001 then
        yaw = math.deg(math.atan2(f[2], f[1]))
        roll = math.deg(math.atan2(l[3], u[3]))
    else
        yaw = math.deg(math.atan2(-l[1], l[2]))
        roll = 0
    end
    local function r1(v) return math.floor(v * 10 + 0.5) / 10 end
    local function r0(v) return math.floor(v + 0.5) end
    return { r1(dot(bf, d)), r1(dot(bl, d)), r1(dot(bu, d)), r0(pitch), r0(yaw), r0(roll) }
end

local function clamp01(v)
    if type(v) ~= "number" or v ~= v then
        return 0
    end
    return math.max(0, math.min(1, v))
end

-- HM-357: a hand's fingers (thumb, index, middle, ring, pinky; 0 open to 1
-- closed), or nil. VScript can't read the fingers themselves; it reads the
-- controller's two analog actions: Hand Curl (the grip: middle, ring and
-- pinky, and the thumb with them) and Trigger Pull (the index). Rounded to
-- tenths, so a hand held still reports the same each time.
local function fingersOf(player, controller)
    if not valid(controller) then
        return nil
    end
    local okT, lit = pcall(function() return controller:GetLiteralHandType() end)
    if not okT or lit == nil then
        return nil
    end
    local okG, g = pcall(function() return player:GetAnalogActionPositionForHand(lit, 0) end)
    local okI, i = pcall(function() return player:GetAnalogActionPositionForHand(lit, 1) end)
    if not okG or not okI or g == nil or i == nil then
        return nil
    end
    local grip = math.floor(clamp01(g.x) * 10 + 0.5) / 10
    local trigger = math.floor(clamp01(i.x) * 10 + 0.5) / 10
    return { grip, trigger, grip, grip, grip }
end

-- HM-357: the code of what a controller holds and the entity, or nil: the
-- hand's attachment, else a weapon among the controller's children.
local function heldBy(controller)
    if not valid(controller) then
        return nil
    end
    local okA, a = pcall(function() return controller:GetHandAttachment() end)
    if okA and valid(a) then
        local kind = HELD_KIND[a:GetClassname()]
        if kind ~= nil then
            return kind, a
        end
    end
    local okC, children = pcall(function() return controller:GetChildren() end)
    if okC and children then
        for _, child in ipairs(children) do
            local kind = HELD_KIND[child:GetClassname()]
            if kind ~= nil then
                return kind, child
            end
        end
    end
    return nil
end

-- Returns head, left, right (transforms; hands nil without VR), whether VR
-- is on, and the gear (HM-357: {lf, rf, held}; fingers nil when unknown,
-- held nil or {kind, hand "l"|"r", at: the weapon relative to that hand}),
-- or nil when there is no player yet. Never errors: a missing VR part only
-- means that part is reported as none.
local function localPose()
    local player = Entities:GetLocalPlayer()
    if not valid(player) then
        return nil
    end
    local okAvatar, avatar = pcall(function() return player:GetHMDAvatar() end)
    if okAvatar and valid(avatar) then
        local head = transformOf(avatar)
        local left, right
        local gear = {}
        local okL, l = pcall(function() return avatar:GetVRHand(0) end)
        if okL then
            left = transformOf(handEntity(l))
            gear.lf = fingersOf(player, l)
        end
        local okR, r = pcall(function() return avatar:GetVRHand(1) end)
        if okR then
            right = transformOf(handEntity(r))
            gear.rf = fingersOf(player, r)
        end
        -- One weapon is reported: the right hand's, else the left's.
        for _, h in ipairs({ { okR and r, right, "r" }, { okL and l, left, "l" } }) do
            if gear.held == nil and h[1] and h[2] ~= nil then
                local kind, e = heldBy(h[1])
                local at = transformOf(e)
                if kind ~= nil and at ~= nil then
                    gear.held = { kind = kind, hand = h[3], at = relative(h[2], at) }
                end
            end
        end
        if head ~= nil then
            return head, left, right, true, gear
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
    return head, nil, nil, false, {}
end

-- HM-357: fingers as the POSE line and hlamp_dump write them.
local function fmtFingers(f)
    if f == nil then
        return "none"
    end
    return string.format("%.2f,%.2f,%.2f,%.2f,%.2f", f[1], f[2], f[3], f[4], f[5])
end

-- HM-357: a held weapon as the POSE line writes it: kind,l|r,six numbers.
local function fmtHeld(h)
    if h == nil then
        return "none"
    end
    return h.kind .. "," .. h.hand .. "," .. fmt(h.at)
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
    av.removed = true
    for _, e in ipairs({ av.head, av.left, av.right, av.lglove, av.rglove, av.gun, av.tag }) do
        if valid(e) then
            UTIL_Remove(e)
        end
    end
end

-- HM-357: a hand model in its open pose. Its finger pose parameters only
-- bend the fingers once it plays a sequence: probed, they did nothing on a
-- hand left as spawned, and worked after SetSequence("idle").
local function spawnHand(model, name)
    local h = spawnProp(model, name)
    if valid(h) then
        pcall(function() h:SetSequence("idle") end)
    end
    return h
end

-- HM-357: a glove that follows a hand model's bones, fingers and all.
local function spawnGlove(model, name, hand)
    local g = spawnProp(model, name)
    if valid(g) and valid(hand) then
        pcall(function() g:FollowEntity(hand, true) end)
    end
    return g
end

-- An avatar's parts: head, left, right (hand models, each with its glove:
-- lglove, rglove), gun (the weapon held, HM-357: made when needed); `target`
-- and `current` hold the newest pose and the drawn one ({head=t,
-- left=t|nil, right=t|nil}); `gear` the newest fingers and weapon
-- ({lf, rf, held}, set by hlamp_gear).
local function addAvatar(slot, name)
    local left = spawnHand(MODEL_HAND_LEFT, "hlamp_left_" .. slot)
    local right = spawnHand(MODEL_HAND_RIGHT, "hlamp_right_" .. slot)
    local av = {
        slot = slot,
        name = name,
        head = spawnProp(MODEL_HEAD, "hlamp_head_" .. slot),
        left = left,
        right = right,
        lglove = spawnGlove(MODEL_LEFT, "hlamp_lglove_" .. slot, left),
        rglove = spawnGlove(MODEL_RIGHT, "hlamp_rglove_" .. slot, right),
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
            reorient_mode = "0",
            enabled = "1",
        }),
        target = nil,
        current = nil,
        gear = {},
    }
    return av
end

local function partsOk(av)
    return valid(av.head) and valid(av.left) and valid(av.right) and valid(av.tag)
        and valid(av.lglove) and valid(av.rglove)
end

-- HM-357: puts the avatar's weapon in its hand: parented to the hand model
-- drawn, at the place the holder's game reported relative to that hand,
-- so it moves (and hides) with the hand.
local function attachGun(av)
    local h = av.gear.held
    local hand = (h.hand == "l") and av.left or av.right
    if not valid(av.gun) or not valid(hand) then
        return
    end
    pcall(function()
        av.gun:SetParent(hand, "")
        av.gun:SetLocalOrigin(Vector(h.at[1], h.at[2], h.at[3]))
        av.gun:SetLocalAngles(h.at[4], h.at[5], h.at[6])
    end)
end

-- HM-357: draws an avatar's gear: bends each hand's fingers (open when
-- unknown) and makes, moves or removes the weapon in its hand.
local function drawGear(av)
    local g = av.gear or {}
    for _, side in ipairs({ { av.left, g.lf }, { av.right, g.rf } }) do
        local hand, f = side[1], side[2]
        if valid(hand) then
            for i, param in ipairs(FINGERS) do
                local v = (f ~= nil) and f[i] or 0
                pcall(function() hand:SetPoseParameter(param, v) end)
            end
        end
    end
    local h = g.held
    local model = h and HELD_MODEL[h.kind]
    if model == nil or av.gunKind ~= h.kind then
        if valid(av.gun) then
            UTIL_Remove(av.gun)
        end
        av.gun = nil
        av.gunKind = nil
    end
    if model == nil then
        return
    end
    if av.gunKind == nil then
        av.gunKind = h.kind
        local kind = h.kind
        -- prop_dynamic_override: these are physics models, and a plain
        -- prop_dynamic of one is never made (probed: its async spawn never
        -- called back; HM-121 saw the same for the shotgun's).
        S.spawnReady("prop_dynamic_override", {
            origin = "16128 16128 16128",
            targetname = "hlamp_gun_" .. av.slot,
            model = model,
            solid = "0",
            disableshadows = "1",
        }, function(e)
            if e == nil then
                return
            end
            if av.removed or av.gunKind ~= kind or valid(av.gun) then
                UTIL_Remove(e)
                return
            end
            av.gun = e
            attachGun(av)
        end)
        return
    end
    attachGun(av)
end

-- Spawns a slot's avatar (replacing what was there), gives it `target` as
-- its newest pose and `gear` as its fingers and weapon, and answers SLOT
-- added|broken.
local function spawnSlot(slot, name, target, gear)
    if S.slots[slot] ~= nil then
        removeAvatar(S.slots[slot])
        S.slots[slot] = nil
    end
    local av = addAvatar(slot, name)
    av.target = target
    S.slots[slot] = av
    if gear ~= nil then
        av.gear = gear
        local ok, err = pcall(drawGear, av)
        if not ok then
            emit("ERROR", { { "where", "gear" }, { "what", err } })
        end
    end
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
        spawnSlot(slot, w.name, w.target, w.gear)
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

-- Where our player sees from: the headset in VR, the eyes without.
local function viewerEye()
    local p = Entities:GetLocalPlayer()
    if not valid(p) then
        return nil
    end
    local okA, avatar = pcall(function() return p:GetHMDAvatar() end)
    if okA and valid(avatar) then
        return avatar:GetAbsOrigin()
    end
    local okE, eye = pcall(function() return p:EyePosition() end)
    if okE then
        return eye
    end
    return nil
end

-- HM-356: a name tag is turned (yaw only, so it stays upright) to face our
-- player every frame. The worldtext's own reorient_mode left it facing one
-- way, so it read mirrored from behind. S.TAG_TURN (hlamp_tagturn) turns it
-- further, for checking which way the text faces.
local function turnTag(tag, at)
    local eye = viewerEye()
    if eye == nil then
        return
    end
    local dx, dy = eye.x - at.x, eye.y - at.y
    if dx * dx + dy * dy < 1 then
        return
    end
    local yaw = math.deg(math.atan2(dy, dx)) + (S.TAG_TURN or 0)
    pcall(function() tag:SetAbsAngles(0, yaw, 0) end)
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
        local at = Vector(c.head[1], c.head[2], c.head[3] + 14)
        av.tag:SetAbsOrigin(at)
        turnTag(av.tag, at)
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
    local head, left, right, vr, gear = localPose()
    if head == nil then
        return
    end
    gear = gear or {}
    S.seq = S.seq + 1
    emit("POSE", {
        { "seq", S.seq },
        { "vr", vr and 1 or 0 },
        { "head", fmt(head) },
        { "left", fmt(left) },
        { "right", fmt(right) },
        { "lfing", fmtFingers(gear.lf) },
        { "rfing", fmtFingers(gear.rf) },
        { "held", fmtHeld(gear.held) },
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
    if S.sinThink ~= nil then
        local okS, errS = pcall(S.sinThink, now)
        if not okS then
            emit("ERROR", { { "where", "standin" }, { "what", errS } })
        end
    end
    if S.barnThink ~= nil then
        local okB, errB = pcall(S.barnThink, now)
        if not okB then
            emit("ERROR", { { "where", "barnacles" }, { "what", errB } })
        end
    end
    if S.hitsThink ~= nil then
        local okH, errH = pcall(S.hitsThink, now)
        if not okH then
            emit("ERROR", { { "where", "hits" }, { "what", errH } })
        end
    end
    return 0
end

S.MODEL_HEAD = MODEL_HEAD
S.MODEL_LEFT = MODEL_LEFT
S.MODEL_RIGHT = MODEL_RIGHT
S.MODEL_HAND_LEFT = MODEL_HAND_LEFT
S.MODEL_HAND_RIGHT = MODEL_HAND_RIGHT
S.relative = relative
S.drawGear = drawGear
S.fmtFingers = fmtFingers
S.fmtHeld = fmtHeld
S.HELD_MODEL = HELD_MODEL
S.think = think
S.slotNumber = slotNumber
S.removeAvatar = removeAvatar
S.spawnSlot = spawnSlot
S.partsOk = partsOk
