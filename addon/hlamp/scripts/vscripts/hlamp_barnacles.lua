-- HLA-MP: barnacles for every player, a module of hlamp_main.lua (HM-353).
--
-- What it holds: whether each barnacle lives, decided by the host, and the
-- barnacle holding our player letting go when it goes down.
--
-- Each game keeps its own barnacles' AI: a barnacle grabs, lifts and bites
-- its own game's player only (docs/systems/shared-world.md, "Barnacles").
-- What the host decides is whether one is alive:
-- - Client: our barnacle's health is kept PAD above the host's, so nothing
--   in our game kills it by itself. A hit by our own player is sent to the
--   host as that much damage (WHIT, a plain hit), and the padding goes back.
--   Our barnacle dies when the host's state says the host's died
--   (hlamp_wset with health 0 or less: S.barnState), so it lets go of our
--   player there too.
-- - Host: a client's hit is dealt to its barnacle as the game's damage
--   (S.barnHurt; SetHealth alone kills nothing), so it dies of it, lets go
--   and drops what hung on its tongue, and its new health is shared as any
--   entity's (WHP). A killing blow the game drops is dealt again.
-- - A barnacle's tongue tips (npc_barnacle_tongue_tip) are its own parts,
--   never shared (hlamp_world.lua's listable): they go with its death.
-- Our player is let go by the barnacle holding it when it goes down
-- (hlamp_respawn calls S.barnLetGo): in single player the game loads a
-- save; here the player comes back, and the barnacle that held it went on
-- biting it from wherever it came back (17 every 3 s, HM-353).
--
-- hlamp_wbarnacle <id>: answers WBARNACLE id= ok=<0|1> hp=<health here,
--   padding left out> alive=<0|1> holding=<1 if it holds our player>
--   held=<1 if any of ours holds our player>, for checks.

local S = HLAMP
local emit = S.emit
local valid = S.valid
local fire = S.fire
local health = S.health
local W = S.W

local B = {
    PAD = 100000,     -- client: our barnacle's health is kept this far above the host's
    LOOK = 2.0,       -- seconds between looks for barnacles made later (templates)
    HOLD_NEAR = 96,   -- units along the floor from a barnacle that still count as under it
    KILL_TRIES = 40,  -- looks a dropped killing blow is dealt again on
    CLASS = "npc_barnacle",
    ids = {},         -- id -> entity: our listed barnacles
    base = {},        -- client: id -> the host's health, under the padding
    dead = {},        -- id -> true once it died here
    kill = {},        -- id -> tries: a killing blow to deal again
    lookAt = -100,
    holder = nil,     -- the barnacle holding our player
    held = false,     -- our player is held (the game's grab and release events)
}
S.barn = B

local function isBarnacle(w, id)
    return w ~= nil and w.classOf[id] == B.CLASS
end
S.isBarnacle = isBarnacle

local function alive(e)
    local ok, v = pcall(function() return e:IsAlive() end)
    if ok and v ~= nil then
        return v
    end
    return (health(e) or 0) > 0
end

-- Deals `amount` as the game's damage from the world (no player turns on it).
local function deal(e, amount)
    local world = Entities:FindByClassname(nil, "worldent")
    local by = valid(world) and world or e
    local info = CreateDamageInfo(by, by, Vector(0, 0, 0), e:GetCenter(), amount, 2)
    pcall(function() e:TakeDamage(info) end)
    DestroyDamageInfo(info)
end

-- Kills barnacle e now; a blow the game drops is dealt again by the think.
local function killNow(id, e)
    if not valid(e) or not alive(e) then
        return
    end
    deal(e, (health(e) or 0) + 1)
    if valid(e) and alive(e) then
        B.kill[id] = B.kill[id] or 1
    end
end

-- Host: a client's hit on our barnacle (hlamp_wdo <id> damage <n>).
S.barnHurt = function(w, id, e, amount)
    if amount <= 0 or not valid(e) or not alive(e) then
        return
    end
    local hp = health(e) or 0
    local want = hp - amount
    if want <= 0 then
        killNow(id, e)
        return
    end
    deal(e, amount)
    if valid(e) and alive(e) and (health(e) or 0) ~= want then
        pcall(function() e:SetHealth(want) end) -- the game dropped or changed it
    end
end

-- Client: the host's health for barnacle id (hlamp_wset). 0 or less: the
-- host's died, so ours dies too; otherwise ours is kept PAD above it.
S.barnState = function(w, id, e, hp)
    if hp <= 0 then
        B.base[id] = 0
        if not B.dead[id] then
            B.dead[id] = true
            -- Its padding goes first, so the blow kills it.
            pcall(function() e:SetHealth(1) end)
            killNow(id, e)
        end
        w.hp[id] = health(e)
        return
    end
    B.base[id] = hp
    if not B.dead[id] and valid(e) and alive(e) then
        pcall(function() e:SetHealth(hp + B.PAD) end)
    end
    w.hp[id] = health(e)
end

-- Our listed barnacles, looked for again every LOOK seconds.
local function look(w, now)
    if now - B.lookAt < B.LOOK then
        return
    end
    B.lookAt = now
    local ok, list = pcall(Entities.FindAllByClassname, Entities, B.CLASS)
    if not ok or list == nil then
        return
    end
    for _, e in ipairs(list) do
        local id = valid(e) and w.idOf[e]
        if id and B.ids[id] ~= e then
            B.ids[id] = e
            if w.role == "client" and alive(e) then
                -- Its own health is the host's until the host says otherwise.
                local known = w.known[id] and w.known[id].hp
                B.base[id] = known or B.base[id] or health(e) or 0
                if B.base[id] > 0 then
                    pcall(function() e:SetHealth(B.base[id] + B.PAD) end)
                    w.hp[id] = health(e)
                end
            end
        end
    end
end

-- Client, every think: a hit on one of our barnacles. Our player's goes to
-- the host; anything else in our game (its own blast, a zombie) is dropped.
local function padTick(w)
    for id, e in pairs(B.ids) do
        if not valid(e) then
            B.ids[id] = nil
        elseif not B.dead[id] and B.base[id] ~= nil and B.base[id] > 0 then
            local want = B.base[id] + B.PAD
            local hp = health(e) or want
            if hp ~= want then
                if hp < want and S.causedBy(id) then
                    emit("WHIT", { { "id", id }, { "dmg", want - hp }, { "by", "player" } })
                end
                if hp > 0 and alive(e) then
                    pcall(function() e:SetHealth(want) end)
                end
                w.hp[id] = health(e)
            end
        end
    end
end

-- Every look: a killing blow the game dropped is dealt again (from the
-- world, then with the SetHealth input).
local function killTick()
    for id, tries in pairs(B.kill) do
        local e = B.ids[id] or (S.world and S.world.byId[id])
        if not valid(e) or not alive(e) or tries > B.KILL_TRIES then
            B.kill[id] = nil
        else
            B.kill[id] = tries + 1
            if tries > 6 then
                pcall(DoEntFireByInstanceHandle, e, "SetHealth", "0", 0, nil, nil)
            end
            deal(e, (health(e) or 0) + 1)
        end
    end
end

-- The barnacle of ours nearest above our player's feet, along the floor.
local function nearestAbove(p)
    local at = p:GetAbsOrigin()
    local best, bd = nil, B.HOLD_NEAR
    local ok, list = pcall(Entities.FindAllByClassname, Entities, B.CLASS)
    if not ok or list == nil then
        return nil
    end
    for _, e in ipairs(list) do
        if valid(e) and alive(e) then
            local o = e:GetAbsOrigin()
            local d = math.sqrt((o.x - at.x) ^ 2 + (o.y - at.y) ^ 2)
            if d < bd and o.z > at.z then
                best, bd = e, d
            end
        end
    end
    return best
end

pcall(ListenToGameEvent, "player_grabbed_by_barnacle", function()
    B.held = true
    local p = S.localPlayer()
    B.holder = p and nearestAbove(p) or nil
end, nil)
pcall(ListenToGameEvent, "player_released_by_barnacle", function()
    B.held = false
    B.holder = nil
end, nil)

-- Our player went down (hlamp_respawn): the barnacle holding it lets go
-- (its LetGo input), before it is moved. Returns whether one was told.
S.barnLetGo = function()
    if not B.held then
        return false
    end
    local e = B.holder
    if not valid(e) then
        local p = S.localPlayer()
        e = p and nearestAbove(p) or nil
    end
    if not valid(e) then
        return false
    end
    fire(e, "LetGo")
    emit("BARNACLE", { { "what", "letgo" }, { "id", (S.world and S.world.idOf[e]) or "-" } })
    return true
end

S.barnThink = function(now)
    local w = S.world
    if w == nil or not w.ready then
        return
    end
    look(w, now)
    if w.role == "client" then
        padTick(w)
    end
    if next(B.kill) ~= nil then
        killTick()
    end
end

Convars:RegisterCommand("hlamp_wbarnacle", function(_, idText)
    local w = W()
    local id = tonumber(idText) or -1
    local e = w.byId[id]
    if not valid(e) then
        emit("WBARNACLE", { { "id", id }, { "ok", 0 }, { "held", B.held and 1 or 0 } })
        return
    end
    local hp = health(e) or 0
    if w.role == "client" and not B.dead[id] and hp > B.PAD then
        hp = hp - B.PAD
    end
    emit("WBARNACLE", { { "id", id }, { "ok", 1 }, { "hp", hp }, { "alive", alive(e) and 1 or 0 },
        { "holding", (B.held and B.holder == e) and 1 or 0 }, { "held", B.held and 1 or 0 } })
end, "HLA-MP: a barnacle in this game, for checks", 0)
