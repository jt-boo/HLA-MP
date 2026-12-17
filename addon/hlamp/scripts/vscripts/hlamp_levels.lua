-- HLA-MP: level changes, checkpoints and respawn, a module of
-- hlamp_main.lua (P-5).
--
-- What it holds: level changes, checkpoints and respawn (HM-34: a player
-- who is down comes back instead of dying; every game follows a level
-- change), with their console commands (hlamp_spot, hlamp_tp,
-- hlamp_follow, hlamp_mapcmd, hlamp_respawn) and levelThink.
--
-- hlamp_main.lua loads it near its end with DoIncludeScript into its own
-- scope, every time hlamp_main starts (docs/research/lua-modules.md), so it
-- sees the same HLAMP table. It can't see hlamp_main.lua's locals: the
-- helpers it uses come through S, below.

local S = HLAMP
local emit = S.emit
local valid = S.valid
local localPlayer = S.localPlayer
local health = S.health
local mapName = S.mapName
local fmt = S.fmt
local within = S.within

---------------------------------------------------------------------------
-- Level changes, checkpoints and respawn (HM-34; docs/systems/levels.md).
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
    -- HM-353: a barnacle holding our player lets go, or it goes on biting.
    local letGo = S.barnLetGo ~= nil and S.barnLetGo()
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
    emit("RESPAWN", { { "hp", health(p) or "-" }, { "moved", moved and 1 or 0 }, { "at", fmt(feet()) },
        { "letgo", letGo and 1 or 0 } })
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
