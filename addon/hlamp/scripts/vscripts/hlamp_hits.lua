-- HLA-MP: side-by-side hits for checks, a module of hlamp_main.lua (P-8 m3,
-- HM-336).
--
-- What it holds: the commands `hlamp-bot pair --hits` uses to measure what
-- the host's own attack and a client's same attack take from two enemies of
-- one kind in the host's game (docs/systems/bots.md, "--hits"). Nothing here
-- runs in normal play: the think does nothing until hlamp_whold, or on the
-- host hlamp_wthrowat (whose throw it lets go there), is used.
--
-- hlamp_whold <id|name> <x> <y> <z> [neutral]: holds an enemy at that place
--   (SetAbsOrigin every tick, as the research probe's hle_sinpath did) with
--   its health padded to PAD and put back after every hit, each hit's
--   amount and the class its OnDamaged output named kept (the last KEEP,
--   `npc_` left off).
--   `neutral` also makes it neutral (ai_relationship, disposition 4) to the
--   host's player, Combine soldiers and the stand-ins, so it stays still and
--   doesn't swing. `free` is `neutral` without the holding (a manhack, which
--   a held place doesn't keep, s196, s212: only padded and its hits kept).
--   A held or free enemy is never sent after another player's avatar
--   (S.hitsHeld, read by hlamp_npcs.lua's chase).
--   hlamp_whold <id|name> off lets it go. Answers WHOLD.
-- hlamp_wholdinfo <id|name>: WHOLDINFO id= n=<hits> at=<x,y,z> far=<units>
--   hits=<amount:class,...>: where it is now and the farthest it was from
--   its place at a tick (HM-341: a free one wanders); atnade= dmgnade=:
--   where it was the tick before the first hit from this game's last
--   hlamp_whitnade grenade, and what that grenade took in all; atmade=
--   dmgmade=: the same for the last client grenade's blast this game made
--   (HM-343: a free manhack moves between being read and the blast, and
--   one that drifted may be reached by both blasts; `-` and 0 until hit).
--   hlamp_whold <id|name> reblast forgets those first hits (HM-345: a free
--   manhack is given one grenade at a time, several in a row).
-- hlamp_wfloor <x> <y> <z> [ignore id|name]: WFLOOR ok= at=<x,y,z|->: the
--   floor under that place, traced down FLOOR_DOWN (HM-345: a grenade laid
--   at a fixed height where a hovering manhack went fell under the floor,
--   z -1183, and a soldier is made on the floor where the manhack is).
-- hlamp_whate <subject name> <target name>: one ai_relationship, subject
--   hates target (disposition 1, rank 99), applied at once (a soldier made
--   to shoot an ally kind). Never SetRelationship (s14 to s17).
-- hlamp_whitnade <x> <y> <z> [settle] [fuse]: this game makes a frag
--   grenade (item_hlvr_grenade_frag) lying there and pulls its pin with
--   its ArmGrenade input (s194: it goes off 6.9 s later, or `fuse` s,
--   s207), `settle` seconds after it was made (HM-339: on the game's fuse
--   its flying handle rolled the client's to a spot by a rail its blast
--   didn't reach the twin from, s208, s209). In a client's game it
--   is that client's own grenade, as a player's grenade would be (one from
--   its backpack, which only its game has: HM-339). Answers WHITNADE
--   ok=<0|1>.
-- hlamp_wblasts: WBLASTS sent=<n> sentat=<x,y,z|-> made=<n> madeat=<...>:
--   a client's own grenades that exploded in its game and were sent for
--   their blast, and the blasts of clients' grenades this game (the host's)
--   made (HM-339), each with the last one's place, and where this game's
--   last hlamp_whitnade grenade was when it went (nadeat).
-- hlamp_whitprop <x> <y> <z> <name>: the host's game makes a traffic drum
--   (prop_physics, mass 25, the prop of the research table) there, shared
--   as any new prop. Answers WHITPROP ok=<0|1>.
-- hlamp_whitfly <id|name> [target]: follows a prop in this game for FLY_FOR seconds
--   from its places each frame (a physics prop's GetVelocity reads 0,
--   s42): the speed it had just before it first struck something, as a
--   client's game measures its own thrown props (before HM-372: before its
--   velocity changed most, which could be a floor bounce). hlamp_whitflyinfo answers WHITFLY id= struck= top=
--   dv= (speeds in units a second) near= (HM-343: with a target, how near
--   the prop's middle came to the target's once let go). HM-372: struck= is
--   the speed just before the first sudden change (STRUCK_DV, as a client's
--   game reads its own strike), and first= says what the prop met then:
--   enemy (the target's box), floor (its lowest point within FLOOR_TOUCH of
--   the floor under it), both, other (something on its way), or none (no
--   sudden change near anything: one in open air isn't counted); gap= is
--   its lowest point's height over the floor then. On a client the target
--   id is an enemy's, and its puppet is followed.

local S = HLAMP
local emit, valid = S.emit, S.valid

local HITS = {
    PAD = 100000,
    KEEP = 40,
    held = {},  -- id -> {e, at, hits, n, by}
    nrel = 0,
    NEUTRAL = { "player", "npc_combine_s", "hlamp_sin_*" },
    DRUM = "models/props/traffic_drum/traffic_drum.vmdl",
    FLY_FOR = 2.5,
    MOVING = 50,  -- a speed under this is the throw's start, not a strike
    STRUCK_DV = 150,  -- HM-372: a sudden change of velocity: it met something
    FLOOR_TOUCH = 2,  -- HM-372: a lowest point this near the floor touches it
    BOX_MORE = 8,  -- HM-372: units round the target's box that still meet it
    JUMP_TIMES = 1.5, JUMP_MORE = 300,  -- a jump of place, not a strike (HM-338)
    fly = nil,
    FLOOR_DOWN = 600,  -- hlamp_wfloor traces this far down
    FLOOR_MASK = 33570827,  -- as hlamp_npcs.lua's floor traces
}

local function relate(subject, target, disp)
    HITS.nrel = HITS.nrel + 1
    local ok, r = pcall(SpawnEntityFromTableSynchronous, "ai_relationship", {
        targetname = "hlamp_hitrel_" .. HITS.nrel, subject = subject, target = target,
        disposition = tostring(disp), rank = "99", StartActive = "1", Reciprocal = "0" })
    local applied = ok and valid(r) and pcall(DoEntFireByInstanceHandle, r, "ApplyRelationship", "", 0, nil, nil)
    return applied and true or false
end

local function find(w, text)
    local id = S.idOrName ~= nil and S.idOrName(w, text) or tonumber(text)
    if id == nil and text ~= nil then
        local e = Entities:FindByName(nil, text)
        id = e and w.idOf[e]
    end
    return id, id and w.byId[id]
end

Convars:RegisterCommand("hlamp_whold", function(_, idText, x, y, z, how)
    local w = S.W()
    local id, e = find(w, idText)
    if not valid(e) then
        emit("WHOLD", { { "id", idText or "-" }, { "ok", 0 } })
        return
    end
    if x == "off" then
        HITS.held[id] = nil
        emit("WHOLD", { { "id", id }, { "ok", 1 }, { "off", 1 } })
        return
    end
    if x == "reblast" then
        -- HM-345: forget the last grenades' first hits (one grenade at a time).
        local h = HITS.held[id]
        if h ~= nil then
            h.blast, h.bdmg = {}, {}
        end
        emit("WHOLD", { { "id", id }, { "ok", h and 1 or 0 }, { "reblast", 1 } })
        return
    end
    local at = tonumber(x) and Vector(tonumber(x), tonumber(y) or 0, tonumber(z) or 0) or e:GetAbsOrigin()
    local h = { e = e, at = how ~= "free" and at or nil, from = at, far = 0, hits = {}, n = 0, by = nil,
        blast = {}, bdmg = {} }
    pcall(function() e:SetMaxHealth(HITS.PAD) end)
    pcall(function() e:SetHealth(HITS.PAD) end)
    local scope = e:GetOrCreatePrivateScriptScope()
    scope.HLAMP_HOLD_HURT = function(args)
        local a = args and args.activator
        h.by = valid(a) and string.gsub(a:GetClassname(), "^npc_", "") or "-"
        h.byE = a
    end
    pcall(function() e:RedirectOutput("OnDamaged", "HLAMP_HOLD_HURT", e) end)
    local rels = 0
    if how == "neutral" or how == "free" then
        local name = e:GetName()
        for _, t in ipairs(HITS.NEUTRAL) do
            if name ~= nil and name ~= "" and relate(name, t, 4) then
                rels = rels + 1
            end
        end
    end
    HITS.held[id] = h
    emit("WHOLD", { { "id", id }, { "ok", 1 }, { "hp", S.health(e) or "-" }, { "rels", rels } })
end, "HLA-MP: hold an enemy still, padded, its hits kept (checks)", 0)

Convars:RegisterCommand("hlamp_wholdinfo", function(_, idText)
    local w = S.W()
    local id = find(w, idText)
    local h = id and HITS.held[id]
    local p = h and valid(h.e) and h.e:GetAbsOrigin()
    local function at(v)
        return v and string.format("%.0f,%.0f,%.0f", v.x, v.y, v.z) or "-"
    end
    emit("WHOLDINFO", { { "id", id or idText or "-" }, { "n", h and h.n or 0 },
        { "at", at(p) },
        { "far", string.format("%.0f", h and h.far or 0) },
        { "atnade", at(h and h.blast.nade) }, { "atmade", at(h and h.blast.made) },
        { "dmgnade", h and h.bdmg.nade or 0 }, { "dmgmade", h and h.bdmg.made or 0 },
        { "hits", (h and #h.hits > 0) and table.concat(h.hits, ",") or "-", 1500 } })
end, "HLA-MP: the hits a held enemy took (checks)", 0)

Convars:RegisterCommand("hlamp_whate", function(_, subject, target)
    local ok = subject ~= nil and target ~= nil and relate(subject, target, 1)
    emit("WHATE", { { "subject", subject or "-" }, { "target", target or "-" }, { "ok", ok and 1 or 0 } })
end, "HLA-MP: make one entity hate another (checks)", 0)

Convars:RegisterCommand("hlamp_whitnade", function(_, x, y, z, settleText, fuseText)
    local at = string.format("%s %s %s", x or 0, y or 0, z or 0)
    local settle = math.max(0, tonumber(settleText) or 0)
    local fuse = tonumber(fuseText) or 0
    S.spawnReady("item_hlvr_grenade_frag", { origin = at, targetname = "hlamp_hitnade" }, function(e)
        local ok = valid(e) and pcall(DoEntFireByInstanceHandle, e, "ArmGrenade", fuse > 0 and tostring(fuse) or "",
            settle, S.localPlayer(), S.localPlayer())
        if ok and S.W().role == "client" and S.ownNadeMark ~= nil then
            S.ownNadeMark(S.W(), e) -- HM-339: our player's own grenade
        end
        if ok then
            HITS.nade = { e = e, at = e:GetAbsOrigin() } -- HM-339: followed to where it went
        end
        emit("WHITNADE", { { "ok", ok and 1 or 0 }, { "i", valid(e) and e:GetEntityIndex() or "-" } })
    end)
end, "HLA-MP: make and arm a frag grenade in this game (checks)", 0)

Convars:RegisterCommand("hlamp_wfloor", function(_, x, y, z, ignoreText)
    local w = S.W()
    local _, ig = find(w, ignoreText)
    local p = Vector(tonumber(x) or 0, tonumber(y) or 0, tonumber(z) or 0)
    local tr = { startpos = p, endpos = p - Vector(0, 0, HITS.FLOOR_DOWN), mask = HITS.FLOOR_MASK,
        ignore = valid(ig) and ig or nil }
    local ok = pcall(TraceLine, tr) and tr.hit and tr.pos ~= nil and not tr.startsolid
    emit("WFLOOR", { { "ok", ok and 1 or 0 },
        { "at", ok and string.format("%.0f,%.0f,%.0f", tr.pos.x, tr.pos.y, tr.pos.z) or "-" } })
end, "HLA-MP: the floor under a place (checks)", 0)

Convars:RegisterCommand("hlamp_wblasts", function()
    local w = S.W()
    local function at(v)
        return v and string.format("%.0f,%.0f,%.0f", v.x, v.y, v.z) or "-"
    end
    emit("WBLASTS", { { "sent", w.ownBlasts or 0 }, { "sentat", at(w.ownBlastAt) },
        { "made", w.cblasts or 0 }, { "madeat", at(w.cblastAt) },
        { "nadeat", at(HITS.nade and HITS.nade.at) } })
end, "HLA-MP: count the client grenades' blasts (checks)", 0)

Convars:RegisterCommand("hlamp_whitprop", function(_, x, y, z, name)
    S.spawnReady("prop_physics", { origin = string.format("%s %s %s", x or 0, y or 0, z or 0),
        model = HITS.DRUM, targetname = name or "hlamp_hitprop" }, function(e)
        emit("WHITPROP", { { "ok", valid(e) and 1 or 0 }, { "name", name or "-" } })
    end)
end, "HLA-MP: make a traffic drum in this game (checks)", 0)

Convars:RegisterCommand("hlamp_whitfly", function(_, idText, targetText)
    local w = S.W()
    local id, e = find(w, idText)
    local te = nil
    if targetText ~= nil then
        -- HM-372: on a client an enemy's id names its puppet.
        local n = w.role == "client" and w.npc ~= nil and w.npc[tonumber(targetText) or -1]
        if n and valid(n.puppet) then
            te = n.puppet
        else
            local _, found = find(w, targetText)
            te = found
        end
    end
    HITS.fly = valid(e) and { id = id, e = e, since = Time(), struck = 0, top = 0, dv = 0,
        te = valid(te) and te or nil, near = nil, first = "none" } or nil
end, "HLA-MP: follow a prop's speed (checks)", 0)

Convars:RegisterCommand("hlamp_whitflyinfo", function()
    local f = HITS.fly or {}
    emit("WHITFLY", { { "id", f.id or "-" }, { "struck", string.format("%.0f", f.struck or 0) },
        { "top", string.format("%.0f", f.top or 0) }, { "dv", string.format("%.0f", f.dv or 0) },
        { "near", f.near and string.format("%.0f", f.near) or "-" }, { "first", f.first or "none" },
        { "gap", f.gap and string.format("%.0f", f.gap) or "-" } })
end, "HLA-MP: the followed prop's speeds (checks)", 0)

-- HM-372: how far prop e reaches below its middle, as it is turned now.
local function halfDown(e)
    local mins, maxs = e:GetBoundingMins(), e:GetBoundingMaxs()
    local h = (maxs - mins) * 0.5
    local fw, rt, up = e:GetForwardVector(), e:GetRightVector(), e:GetUpVector()
    return math.abs(fw.z) * h.x + math.abs(rt.z) * h.y + math.abs(up.z) * h.z,
        math.max(h.x, h.y, h.z)
end

-- HM-372: what prop e (middle c, come from `from` at velocity v over dt
-- seconds) met at a sudden change: the target's box (te), the floor under
-- it, both, or other (something on its way); nil when nothing is near
-- (a change in open air, as a client's drum showed just after its let-go).
-- Also the gap between its lowest point and the floor then.
local function metWhat(e, c, te, from, v, dt)
    local down, r = halfDown(e)
    local gap = nil
    local start, skip = c, e
    for _ = 1, 4 do
        local tr = { startpos = start, endpos = c - Vector(0, 0, HITS.FLOOR_DOWN), mask = HITS.FLOOR_MASK,
            ignore = skip }
        if not (pcall(TraceLine, tr) and tr.hit and tr.pos ~= nil) then
            break
        end
        if tr.enthit ~= nil and (tr.enthit == te or tr.enthit == e) then
            -- The target (or the prop itself) under it, not the floor: on
            -- down past it.
            start, skip = tr.pos - Vector(0, 0, 1), tr.enthit
        else
            gap = c.z - down - tr.pos.z
            break
        end
    end
    local onFloor = gap ~= nil and gap <= HITS.FLOOR_TOUCH
    local onTarget = false
    if te ~= nil and valid(te) then
        local o = te:GetAbsOrigin()
        local mins, maxs = te:GetBoundingMins(), te:GetBoundingMaxs()
        local reach = math.max(maxs.x, maxs.y, -mins.x, -mins.y) + r + HITS.BOX_MORE
        local apart = math.sqrt((c.x - o.x) ^ 2 + (c.y - o.y) ^ 2)
        onTarget = apart <= reach and c.z - down <= o.z + maxs.z + HITS.BOX_MORE
            and c.z + down >= o.z + mins.z - HITS.BOX_MORE
    end
    if onTarget or onFloor then
        return (onTarget and onFloor and "both") or (onTarget and "enemy") or "floor", gap
    end
    local sp = v:Length()
    if sp < 1 then
        return nil, gap
    end
    local way = { startpos = from, endpos = from + v * (dt + (r + HITS.BOX_MORE) / sp), mask = HITS.FLOOR_MASK,
        ignore = e }
    if pcall(TraceLine, way) and way.hit then
        return "other", gap
    end
    return nil, gap
end

local function flyTick(now)
    local f = HITS.fly
    if f == nil or not valid(f.e) or now - f.since > HITS.FLY_FOR then
        return
    end
    if S.throwLater ~= nil then
        -- Not let go yet: being set where it is thrown from isn't flight.
        f.at, f.v = nil, nil
        return
    end
    local c = f.e:GetCenter()
    if f.te ~= nil and valid(f.te) then
        -- HM-343: how near the prop's middle came to its target's in flight.
        local d = (c - f.te:GetCenter()):Length()
        f.near = f.near == nil and d or math.min(f.near, d)
    end
    if f.at ~= nil and now > f.t then
        local v = (c - f.at) * (1 / (now - f.t))
        f.top = math.max(f.top, v:Length())
        if f.v ~= nil and v:Length() > f.v:Length() * HITS.JUMP_TIMES + HITS.JUMP_MORE then
            -- HM-338: a jump of place, not a strike: the speed before is kept.
            v = f.v
        elseif f.v ~= nil and f.v:Length() >= HITS.MOVING then
            local dv = (v - f.v):Length()
            f.dv = math.max(f.dv, dv)
            if f.first == "none" and dv >= HITS.STRUCK_DV then
                -- HM-372: the first thing it met, and its speed just before.
                local what, gap = metWhat(f.e, c, f.te, f.at, f.v, now - f.t)
                if what ~= nil then
                    f.struck = f.v:Length()
                    f.first, f.gap = what, gap
                end
            end
        end
        f.v = v
    end
    f.at, f.t = c, now
end

-- HM-341: whether hlamp_whold has enemy `id` (the chase leaves it alone).
S.hitsHeld = function(id)
    return HITS.held[id] ~= nil
end

-- Every tick while something is held: a hit is read from the health lost
-- (put back at once), then the enemy is set at its place again.
S.hitsThink = function(now)
    -- hlamp_wthrowat's throw on the host (only a client's story think lets
    -- it go otherwise): S.thrownTick lets it go and follows nothing here.
    if S.throwLater ~= nil and S.thrownTick ~= nil then
        local w = S.W()
        if w.role ~= "client" then
            S.thrownTick(w, now)
        end
    end
    if HITS.fly ~= nil then
        flyTick(now)
    end
    if HITS.nade ~= nil and valid(HITS.nade.e) then
        HITS.nade.at = HITS.nade.e:GetAbsOrigin()
    end
    -- HM-343: which grenade a hit came from: this game's check grenade
    -- (nade) or the last client grenade's blast it made (made).
    local w = S.W()
    local function source(a)
        if a == nil then
            return nil
        elseif HITS.nade ~= nil and a == HITS.nade.e then
            return "nade"
        elseif w.cblastNade ~= nil and a == w.cblastNade then
            return "made"
        end
        return nil
    end
    for id, h in pairs(HITS.held) do
        if not valid(h.e) then
            HITS.held[id] = nil
        else
            local hp = S.health(h.e)
            if hp ~= nil and hp < HITS.PAD then
                h.n = h.n + 1
                -- HM-343: a grenade's hit keeps where the enemy was the
                -- tick before (a free manhack moves between being read and
                -- the blast, and both blasts may reach one that drifted).
                local key = source(h.byE)
                if key ~= nil then
                    if h.blast[key] == nil then
                        h.blast[key] = h.last
                    end
                    h.bdmg[key] = (h.bdmg[key] or 0) + (HITS.PAD - hp)
                end
                h.byE = nil
                table.insert(h.hits, string.format("%d:%s", HITS.PAD - hp, h.by or "-"))
                if #h.hits > HITS.KEEP then
                    table.remove(h.hits, 1)
                end
                h.by = nil
                pcall(function() h.e:SetHealth(HITS.PAD) end)
            end
            -- Read before it is set back (HM-341: read after, a manhack
            -- held this way seemed still while its body flew off, s212).
            h.last = h.e:GetAbsOrigin()
            h.far = math.max(h.far, (h.last - h.from):Length())
            if h.at ~= nil then
                pcall(function() h.e:SetAbsOrigin(h.at) end)
            end
        end
    end
end
