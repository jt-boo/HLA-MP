-- HLA-MP: players and avatars, a module of hlamp_main.lua (P-5).
--
-- What it holds: the local player's pose (localPose), other players'
-- avatars in numbered slots (a headset, two gloves and a name tag: the
-- models, adding, removing and spawning them), moving them smoothly
-- towards their newest pose, and the think (smoothing every frame, a
-- POSE line at the set rate, and the world, level and resin thinks).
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
            reorient_mode = "0",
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
S.think = think
S.slotNumber = slotNumber
S.removeAvatar = removeAvatar
S.spawnSlot = spawnSlot
S.partsOk = partsOk
