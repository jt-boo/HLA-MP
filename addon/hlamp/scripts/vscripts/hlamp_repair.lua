-- HLA-MP: the desync repair, a module of hlamp_main.lua (P-5).
--
-- What it holds: the desync repair (HM-40): how every shared entity looks
-- in this game now (hlamp_wobs, WOBS), and the commands that put back what
-- differs from the host's world (hlamp_wrevive, hlamp_wkill), with
-- hlamp_wdesync, which changes an entity behind the sync's back for the
-- checks.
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
local listable = S.listable
local W = S.W
local assign = S.assign
local spawnAs = S.spawnAs
local DOOR_AWAY = S.DOOR_AWAY
local DOOR_STILL = S.DOOR_STILL
local FOLLOW_WAIT = S.FOLLOW_WAIT
local REST_FIXES = S.REST_FIXES

---------------------------------------------------------------------------
-- The desync repair (HM-40; docs/systems/shared-world.md, "The desync
-- digest"). When the host's digest comes, a client's app asks how every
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
    -- HM-268: answered once it is made (later, if its model wasn't loaded).
    spawnAs(w, id, class, model, t, name, function(e)
        if valid(e) then
            w.gone[id] = nil
            w.obsSent[id] = nil
        end
        emit("WREVIVED", { { "id", id }, { "ok", valid(e) and 1 or 0 }, { "class", class } })
    end)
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
        -- HM-268: through S.spawnReady (HM-40's check makes a headcrab in
        -- a1_intro_world, which has none), answered once it is made.
        S.spawnReady(a or "prop_physics", {
            model = (b ~= nil and b ~= "-") and b or nil,
            origin = string.format("%s %s %s", c or 0, d or 0, f or 0),
        }, function(e)
            emit("WDESYNC", { { "id", 0 }, { "what", "spawn" }, { "ok", valid(e) and 1 or 0 },
                { "i", valid(e) and e:GetEntityIndex() or "-" } })
        end)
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
