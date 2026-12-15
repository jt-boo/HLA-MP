-- HLA-MP: stand-ins for other players in the host's game, a module of
-- hlamp_main.lua (P-8 m2, HM-319).
--
-- What it holds: the stand-ins, kept every tick from hlamp_players.lua's
-- think (S.sinThink), and hlamp_sininfo for checks. The host's game knows only its own player, so its enemies can't see a
-- client's. For each other player in the map the host keeps one awake
-- npc_vr_citizen_male, named hlamp_sin_<slot>, at that player's feet
-- (docs/projects/P-8.md, "The stand-in recipe (m2)"):
-- - made with SpawnEntityFromTableAsynchronous (the model may not be loaded,
--   HM-268) at the avatar's feet, and SetAbsOrigin to the feet every tick;
-- - not solid (DisableCollision), health padded to PAD;
-- - unseen: rendermode 10 on the body and on every child (its four clothes
--   and a TeleportBuffer), set again every second for children made later;
-- - neutral: one ai_relationship per enemy class and for the player,
--   subject the stand-in, disposition 4. Never SetRelationship (s14 to s17
--   closed the game);
-- - made again when it goes (a map trigger's Kill, s139), removed when the
--   player leaves or the world stops being the host's.
-- It is never shared: hlamp_world.lua lists nothing named hlamp*, and
-- hlamp_npcs.lua skips hlamp_sin_* (no WNPC for it). P-7's recorder
-- (hlamp_wtrack.lua) leaves it and everything parented to it out.
-- No enemy hates it yet (HM-320).
--
-- STANDIN lines: what=made|kept|gone|remade|removed slot=N, with where it
-- stands and how far it is from the player's feet. `kept` every KEPT_EVERY
-- seconds per stand-in. hlamp_sininfo prints one STANDINFO line per
-- stand-in and, in any game, how many entities named hlamp_sin_* it has.

local S = HLAMP
local emit, valid = S.emit, S.valid

S.SIN_PREFIX = "hlamp_sin_"
local SIN = {
    PAD = 100000,
    KEPT_EVERY = 5,     -- seconds between kept lines
    PAINT_EVERY = 1,    -- seconds between rendermode passes over children
    AGAIN_AFTER = 1,    -- seconds before a stand-in that went is made again
    EYE = 64,           -- an avatar's eyes above its feet (no-VR players)
    FLOOR = 33570827,   -- the floor trace's mask (hlamp_npcs.lua's)
    -- Neutral to these (subject the stand-in): the enemies of P-8 and the
    -- host's player. A class not in the map costs nothing.
    NEUTRAL = { "player", "npc_zombie", "npc_zombie_blind", "npc_headcrab", "npc_headcrab_fast",
        "npc_headcrab_black", "npc_headcrab_armored", "npc_combine_s", "npc_manhack",
        "npc_barnacle", "npc_antlion", "npc_strider", "npc_combine_gunship" },
}
S.sin = S.sin or {}    -- slot -> {e, name, pending, rels, made, nextKept, nextPaint, goneAt}

S.isSinName = function(name)
    return type(name) == "string" and string.sub(name, 1, #S.SIN_PREFIX) == S.SIN_PREFIX
end

-- Whether e is a stand-in or is parented (at any depth) to one.
S.isSin = function(e)
    local cur = e
    for _ = 1, 6 do
        if not valid(cur) then
            return false
        end
        local ok, name = pcall(function() return cur:GetName() end)
        if ok and S.isSinName(name) then
            return true
        end
        local okP, par = pcall(function() return cur:GetMoveParent() end)
        if not okP then
            return false
        end
        cur = par
    end
    return false
end

local function v3(p)
    if p == nil then
        return "-"
    end
    return string.format("%.1f,%.1f,%.1f", p.x, p.y, p.z)
end

-- Where a slot's player stands: the floor under its avatar's head (the
-- stand-in ignored, see FLOOR), or nil when its pose isn't known.
local function sinFeet(slot, s)
    local av = S.slots[slot]
    local t = av and (av.current or av.target)
    local head = t and t.head
    if head == nil then
        return nil
    end
    local h = Vector(head[1], head[2], head[3])
    -- From just under the avatar's headset (so it isn't hit), ignoring the
    -- stand-in, which stops traces though it isn't solid (s137).
    local tr = { startpos = h - Vector(0, 0, 16), endpos = h - Vector(0, 0, SIN.EYE * 3), mask = SIN.FLOOR }
    if s ~= nil and valid(s.e) then
        tr.ignore = s.e
    elseif valid(av.head) then
        tr.ignore = av.head
    end
    pcall(TraceLine, tr)
    if tr.hit and tr.pos ~= nil then
        return tr.pos
    end
    return h - Vector(0, 0, SIN.EYE)
end

-- rendermode 10 (not drawn) on e and every child under it.
local function paint(e, depth)
    if not valid(e) or depth > 4 then
        return 0
    end
    local n = 0
    if pcall(function() e:SetRenderMode(10) end) then
        n = 1
    end
    local ok, kids = pcall(function() return e:GetChildren() end)
    if ok and kids ~= nil then
        for _, c in pairs(kids) do
            n = n + paint(c, depth + 1)
        end
    end
    return n
end

-- The stand-in's ai_relationships (made once per slot, applied again
-- whenever the stand-in is made again).
local function neutral(slot, s)
    if s.rels == nil then
        s.rels = {}
        for i, target in ipairs(SIN.NEUTRAL) do
            local ok, r = pcall(SpawnEntityFromTableSynchronous, "ai_relationship", {
                targetname = "hlamp_sinrel_" .. tostring(slot) .. "_" .. tostring(i),
                subject = s.name, target = target, disposition = "4", rank = "99",
                StartActive = "1", Reciprocal = "0" })
            if ok and valid(r) then
                table.insert(s.rels, r)
            end
        end
    end
    for _, r in ipairs(s.rels) do
        if valid(r) then
            pcall(DoEntFireByInstanceHandle, r, "ApplyRelationship", "", 0, nil, nil)
        end
    end
end

local function made(slot, s, e, why)
    s.pending = false
    if not valid(e) then
        emit("STANDIN", { { "what", "failed" }, { "slot", slot } })
        s.goneAt = Time()
        return
    end
    s.e = e
    s.lastSet = nil
    pcall(function() e:SetMaxHealth(SIN.PAD) end)
    pcall(function() e:SetHealth(SIN.PAD) end)
    pcall(DoEntFireByInstanceHandle, e, "DisableCollision", "", 0, nil, nil)
    local painted = paint(e, 0)
    neutral(slot, s)
    s.made = (s.made or 0) + 1
    s.nextKept = Time() + SIN.KEPT_EVERY
    s.nextPaint = Time() + SIN.PAINT_EVERY
    local f = sinFeet(slot, s)
    emit("STANDIN", { { "what", why }, { "slot", slot }, { "name", s.name }, { "at", v3(e:GetAbsOrigin()) },
        { "feet", v3(f) }, { "hp", S.health ~= nil and S.health(e) or "-" }, { "painted", painted },
        { "rels", #s.rels } })
end

local function spawn(slot, s, f, why)
    s.pending = true
    local kv = {
        targetname = s.name,
        origin = string.format("%.3f %.3f %.3f", f.x, f.y, f.z),
        angles = "0 0 0",
        rendermode = "10",
    }
    local map = S.mapName()
    local owner = S.owner
    local ok = pcall(SpawnEntityFromTableAsynchronous, "npc_vr_citizen_male", kv, function(e)
        if S.mapName() ~= map or (owner ~= nil and not valid(owner)) or S.sin[slot] ~= s then
            if valid(e) then
                UTIL_Remove(e) -- the map changed, the script restarted or the player left
            end
            return
        end
        local okM, err = pcall(made, slot, s, e, why)
        if not okM then
            s.pending = false
            emit("ERROR", { { "where", "standin" }, { "what", err } })
        end
    end, nil)
    if not ok then
        s.pending = false
        s.goneAt = Time()
    end
end

local function remove(slot, why)
    local s = S.sin[slot]
    if s == nil then
        return
    end
    S.sin[slot] = nil
    if valid(s.e) then
        UTIL_Remove(s.e)
    end
    for _, r in ipairs(s.rels or {}) do
        if valid(r) then
            UTIL_Remove(r)
        end
    end
    emit("STANDIN", { { "what", "removed" }, { "slot", slot }, { "why", why } })
end

-- Stand-ins a stopped copy of this script left behind (a new hlamp_main in
-- the same map): removed once, made again by this copy.
local function sweep()
    for _, pat in ipairs({ S.SIN_PREFIX .. "*", "hlamp_sinrel_*" }) do
        local ok, list = pcall(Entities.FindAllByName, Entities, pat)
        if ok and list ~= nil then
            for _, e in ipairs(list) do
                if valid(e) then
                    UTIL_Remove(e)
                end
            end
        end
    end
end

-- Every tick (hlamp_players.lua's think).
S.sinThink = function(now)
    local w = S.world
    local host = w ~= nil and w.role == "host" and w.ready
    if not S.sinSwept then
        S.sinSwept = true
        sweep()
    end
    for slot, _ in pairs(S.sin) do
        if not host or S.slots[slot] == nil then
            remove(slot, host and "left" or "not host")
        end
    end
    if not host then
        return
    end
    for slot, _ in pairs(S.slots) do
        local s = S.sin[slot]
        if s == nil then
            s = { name = S.SIN_PREFIX .. tostring(slot), pending = false }
            S.sin[slot] = s
        end
        if s.pending then
            -- waiting for the game to make it
        elseif valid(s.e) then
            local f = sinFeet(slot, s)
            if s.lastSet ~= nil then
                -- How far it moved by itself since we last put it, along the
                -- floor (its own AI). Up and down isn't counted: put above
                -- the floor (a player's feet in the air, a bot's), the game
                -- drops it onto the floor before the next tick (HM-319).
                local at = s.e:GetAbsOrigin()
                local d = Vector(at.x - s.lastSet.x, at.y - s.lastSet.y, 0):Length()
                s.drift = math.max(s.drift or 0, d)
                if d > 4 and now >= (s.nextDrift or 0) then
                    s.nextDrift = now + 1
                    emit("STANDIN", { { "what", "drift" }, { "slot", slot }, { "d", string.format("%.1f", d) },
                        { "from", v3(s.lastSet) }, { "to", v3(at) } })
                end
            end
            if f ~= nil then
                pcall(function() s.e:SetAbsOrigin(f) end)
                s.lastSet = f
            end
            if (S.health ~= nil and (S.health(s.e) or SIN.PAD) or SIN.PAD) < SIN.PAD / 2 then
                pcall(function() s.e:SetHealth(SIN.PAD) end)
            end
            if now >= (s.nextPaint or 0) then
                s.nextPaint = now + SIN.PAINT_EVERY
                paint(s.e, 0)
            end
            if now >= (s.nextKept or 0) then
                s.nextKept = now + SIN.KEPT_EVERY
                local at = s.e:GetAbsOrigin()
                emit("STANDIN", { { "what", "kept" }, { "slot", slot }, { "at", v3(at) }, { "feet", v3(f) },
                    { "off", f ~= nil and string.format("%.1f", (at - f):Length()) or "-" },
                    { "drift", string.format("%.1f", s.drift or 0) },
                    { "hp", S.health ~= nil and S.health(s.e) or "-" } })
            end
        else
            if s.e ~= nil then
                -- it was there and is gone: a map trigger's Kill (s139)
                s.e = nil
                s.goneAt = now
                emit("STANDIN", { { "what", "gone" }, { "slot", slot } })
            end
            if s.goneAt == nil or now >= s.goneAt + SIN.AGAIN_AFTER then
                local f = sinFeet(slot, s)
                if f ~= nil then
                    spawn(slot, s, f, (s.made or 0) > 0 and "remade" or "made")
                end
            end
        end
    end
end

-- hlamp_sininfo (checks): one STANDINFO line per stand-in (where it is, the
-- player's feet, health, its children's render modes), then SININFO with
-- how many entities named hlamp_sin_* this game has.
Convars:RegisterCommand("hlamp_sininfo", function()
    for slot, s in pairs(S.sin) do
        local e = s.e
        if valid(e) then
            local f = sinFeet(slot, s)
            local at = e:GetAbsOrigin()
            -- Its children by class (the game has no GetRenderMode to read
            -- back: STANDIN's `painted` counts the SetRenderMode calls).
            local modes = {}
            local okK, kids = pcall(function() return e:GetChildren() end)
            for _, c in pairs(okK and kids or {}) do
                local okR, m = pcall(function() return c:GetClassname() end)
                table.insert(modes, tostring(okR and m or "?"))
            end
            emit("STANDINFO", { { "slot", slot }, { "name", s.name }, { "at", v3(at) }, { "feet", v3(f) },
                { "off", f ~= nil and string.format("%.1f", (at - f):Length()) or "-" },
                { "hp", S.health ~= nil and S.health(e) or "-" },
                { "drift", string.format("%.1f", s.drift or 0) },
                { "kids", #modes }, { "classes", #modes > 0 and table.concat(modes, ",") or "-" },
                { "made", s.made or 0 } })
        else
            emit("STANDINFO", { { "slot", slot }, { "name", s.name }, { "pending", s.pending and 1 or 0 } })
        end
    end
    local ok, list = pcall(Entities.FindAllByName, Entities, S.SIN_PREFIX .. "*")
    local w = S.world
    emit("SININFO", { { "role", w ~= nil and w.role or "-" }, { "named", (ok and list ~= nil) and #list or 0 } })
end, "HLA-MP: the stand-ins for other players (checks)", 0)
