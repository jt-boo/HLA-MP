-- HLA-MP: enemy research probe (HM-27, docs/research/enemies.md). Not part
-- of normal play.
--
-- Started over VConsole once a map has loaded (cheats on):
--   ent_create logic_script {targetname hlamp_enemies vscripts hlamp_enemies}
--
-- It registers hle_* console commands that spawn enemies, read their state,
-- stop their AI in different ways and drive copies of them, and prints what
-- it sees as tagged lines (HLAMP 1 HLE<KIND> key=value ...), so the research
-- runs can be compared in numbers.

local PROTOCOL = 1

-- Enemy kinds a map may not hold, so spawning them works anywhere.
function Precache(context)
    PrecacheEntityFromTable("npc_headcrab", { targetname = "hle_pre" }, context)
    PrecacheEntityFromTable("npc_zombie", { targetname = "hle_pre" }, context)
    PrecacheEntityFromTable("npc_combine_s", { targetname = "hle_pre" }, context)
    PrecacheModel("models/creatures/headcrab_classic/headcrab_classic.vmdl", context)
    PrecacheModel("models/creatures/zombie_classic/zombie_classic.vmdl", context)
    PrecacheModel("models/characters/combine_grunt/combine_grunt.vmdl", context)
end

local function emit(tag, text)
    print("HLAMP " .. PROTOCOL .. " " .. tag .. " " .. text)
end

local function valid(e)
    return e ~= nil and IsValidEntity(e)
end

local function f2(x)
    return string.format("%.2f", x or 0)
end

local function v3(v)
    if v == nil then
        return "none"
    end
    return string.format("%.1f,%.1f,%.1f", v.x, v.y, v.z)
end

-- Calls e:method(...) if it exists; returns ok, value.
local function try(e, method, ...)
    local f = e[method]
    if f == nil then
        return false, "missing"
    end
    local ok, value = pcall(f, e, ...)
    return ok, value
end

local function get(e, method, ...)
    local ok, value = try(e, method, ...)
    if ok then
        return value
    end
    return nil
end

local function byName(name)
    local e = Entities:FindByName(nil, name)
    if valid(e) then
        return e
    end
    local i = tonumber(name)
    if i ~= nil then
        e = EntIndexToHScript(i)
        if valid(e) then
            return e
        end
    end
    return nil
end

local function player()
    local p = Entities:GetLocalPlayer()
    if valid(p) then
        return p
    end
    return Entities:FindByClassname(nil, "player")
end

---------------------------------------------------------------------------
-- The API: every class table in _G and its functions.

local function methodsOf(t)
    local names = {}
    for k, v in pairs(t) do
        if type(v) == "function" then
            table.insert(names, k)
        end
    end
    table.sort(names)
    return names
end

-- Prints names in lines of at most ~400 characters.
local function emitList(tag, head, names)
    local line = {}
    local len = 0
    local part = 0
    local function flush()
        if #line > 0 then
            emit(tag, head .. " part=" .. part .. " fns=" .. table.concat(line, ","))
            part = part + 1
            line = {}
            len = 0
        end
    end
    for _, n in ipairs(names) do
        if len + #n > 380 then
            flush()
        end
        table.insert(line, n)
        len = len + #n + 1
    end
    flush()
end

Convars:RegisterCommand("hle_api", function(_, filter)
    local classes = {}
    for k, v in pairs(_G) do
        if type(v) == "table" and type(k) == "string"
            and (filter == nil or string.find(string.lower(k), string.lower(filter), 1, true)) then
            table.insert(classes, k)
        end
    end
    table.sort(classes)
    for _, c in ipairs(classes) do
        local names = methodsOf(_G[c])
        if #names > 0 then
            emitList("HLEAPI", "class=" .. c .. " n=" .. #names, names)
        end
    end
    emit("HLEAPIDONE", "classes=" .. #classes)
end, "HM-27: list class tables in _G and their functions", 0)

-- hle_methods <ent>: the functions reachable from an entity handle, by
-- walking its metatables.
Convars:RegisterCommand("hle_methods", function(_, name)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=methods name=" .. tostring(name))
        return
    end
    local seen = {}
    local names = {}
    local t = e
    local depth = 0
    while t ~= nil and depth < 20 do
        local mt = getmetatable(t)
        if mt == nil then
            break
        end
        local idx = mt.__index
        if type(idx) ~= "table" then
            break
        end
        for k, v in pairs(idx) do
            if type(v) == "function" and not seen[k] then
                seen[k] = true
                table.insert(names, k)
            end
        end
        t = idx
        depth = depth + 1
    end
    table.sort(names)
    emitList("HLEMETHODS", "class=" .. tostring(get(e, "GetClassname")) .. " n=" .. #names, names)
end, "HM-27: functions reachable from an entity handle", 0)

---------------------------------------------------------------------------
-- Spawning

-- hle_spawn <name> <class> <dx> <dy> <dz> [yaw] [model]: spawns relative to
-- the player (dx forward along +x of the world, not the view).
Convars:RegisterCommand("hle_spawn", function(_, name, class, dx, dy, dz, yaw, model)
    local p = player()
    local base = p and p:GetAbsOrigin() or Vector(0, 0, 0)
    local o = base + Vector(tonumber(dx) or 0, tonumber(dy) or 0, tonumber(dz) or 0)
    local kv = {
        targetname = name,
        origin = string.format("%f %f %f", o.x, o.y, o.z),
        angles = "0 " .. (tonumber(yaw) or 0) .. " 0",
    }
    if model ~= nil and model ~= "" then
        kv.model = model
    end
    local e = SpawnEntityFromTableSynchronous(class, kv)
    if valid(e) then
        emit("HLESPAWN", "name=" .. name .. " class=" .. class .. " i=" .. e:GetEntityIndex()
            .. " at=" .. v3(e:GetAbsOrigin()) .. " model=" .. tostring(get(e, "GetModelName")))
    else
        emit("HLEERR", "what=spawn name=" .. name .. " class=" .. class)
    end
end, "HM-27: spawn an entity near the player", 0)

---------------------------------------------------------------------------
-- Reading state

local function state(e)
    local seq = get(e, "GetSequence")
    local parts = {
        "pos=" .. v3(get(e, "GetAbsOrigin")),
        "ang=" .. v3(get(e, "GetAnglesAsVector")),
        "vel=" .. v3(get(e, "GetVelocity")),
        "seq=" .. tostring(seq),
        "seqname=" .. tostring(seq and get(e, "GetSequenceName", seq) or get(e, "GetSequenceName")),
        "cycle=" .. tostring(get(e, "GetCycle")),
        "rate=" .. tostring(get(e, "GetPlaybackRate")),
        "hp=" .. tostring(get(e, "GetHealth")) .. "/" .. tostring(get(e, "GetMaxHealth")),
        "alive=" .. tostring(get(e, "IsAlive")),
        "state=" .. tostring(get(e, "GetNPCState")),
        "act=" .. tostring(get(e, "GetActivity")),
        "move=" .. tostring(get(e, "GetMoveType")),
        "model=" .. tostring(get(e, "GetModelName")),
    }
    return table.concat(parts, " ")
end

-- hle_setsize <ent> <x0> <y0> <z0> <x1> <y1> <z1>: SetSize, then prints the
-- bounds it has (HM-349: can a stand-in be made small enough to walk past).
Convars:RegisterCommand("hle_setsize", function(_, name, x0, y0, z0, x1, y1, z1)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=setsize name=" .. tostring(name))
        return
    end
    local n = function(v) return tonumber(v) or 0 end
    local ok = pcall(function()
        e:SetSize(Vector(n(x0), n(y0), n(z0)), Vector(n(x1), n(y1), n(z1)))
    end)
    emit("HLESIZE", "name=" .. name .. " ok=" .. tostring(ok)
        .. " mins=" .. v3(e:GetBoundingMins()) .. " maxs=" .. v3(e:GetBoundingMaxs()))
end, "HM-349: set an entity's bounds", 0)

-- hle_owner <ent> [team]: SetOwner(the local player), or with "team" SetTeam
-- to the player's team; prints the owner and teams after (HM-349: does a
-- player pass through what it owns, or its own team).
Convars:RegisterCommand("hle_owner", function(_, name, how)
    local e = byName(name)
    local p = Entities:GetLocalPlayer()
    if e == nil or p == nil then
        emit("HLEERR", "what=owner name=" .. tostring(name))
        return
    end
    local ok
    if how == "team" then
        ok = pcall(function() e:SetTeam(p:GetTeam()) end)
    else
        ok = pcall(function() e:SetOwner(p) end)
    end
    local owner = get(e, "GetOwner")
    emit("HLEOWNER", "name=" .. name .. " how=" .. tostring(how or "owner") .. " ok=" .. tostring(ok)
        .. " owner=" .. tostring(owner ~= nil and owner == p and "player" or owner)
        .. " team=" .. tostring(get(e, "GetTeam")) .. " playerteam=" .. tostring(get(p, "GetTeam")))
end, "HM-349: set an entity's owner or team to the player's", 0)

Convars:RegisterCommand("hle_info", function(_, name)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=info name=" .. tostring(name))
        return
    end
    emit("HLEINFO", "t=" .. f2(Time()) .. " name=" .. name .. " i=" .. e:GetEntityIndex()
        .. " class=" .. tostring(get(e, "GetClassname")) .. " " .. state(e))
end, "HM-27: one line of an entity's state", 0)

-- hle_try <ent> <method> [args...]: calls a method and prints what it gave.
Convars:RegisterCommand("hle_try", function(_, name, method, ...)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=try name=" .. tostring(name))
        return
    end
    local args = {}
    for _, a in ipairs({ ... }) do
        if a == "true" then
            table.insert(args, true)
        elseif a == "false" then
            table.insert(args, false)
        else
            table.insert(args, tonumber(a) or a)
        end
    end
    local ok, value = try(e, method, unpack(args))
    local shown = value
    if type(value) == "userdata" or type(value) == "table" then
        if value.x ~= nil then
            shown = v3(value)
        end
    end
    emit("HLETRY", "name=" .. name .. " method=" .. method .. " ok=" .. tostring(ok)
        .. " value=" .. tostring(shown))
end, "HM-27: call one method on an entity", 0)

-- The key values of hle_spawnabs and hle_spawnasync.
local function spawnKv(name, x, y, z, yaw, extra)
    local kv = {
        targetname = name,
        origin = string.format("%s %s %s", x, y, z),
        angles = "0 " .. (tonumber(yaw) or 0) .. " 0",
    }
    for i = 1, #extra - 1, 2 do
        kv[extra[i]] = extra[i + 1]
    end
    return kv
end

-- Spawns through SpawnEntityFromTableAsynchronous, which loads what the
-- entity needs before it spawns (HM-268, probes s86 and s87): HLESPAWNQ
-- when asked, HLESPAWN with how long it took when it is made.
local function spawnAsync(name, class, kv)
    local asked = Time()
    local ok, err = pcall(SpawnEntityFromTableAsynchronous, class, kv, function(e)
        if valid(e) then
            emit("HLESPAWN", "name=" .. name .. " class=" .. class .. " i=" .. e:GetEntityIndex()
                .. " at=" .. v3(e:GetAbsOrigin()) .. " model=" .. tostring(get(e, "GetModelName"))
                .. " async=1 took=" .. f2(Time() - asked))
        else
            emit("HLEERR", "what=spawnasync name=" .. name .. " class=" .. class .. " e=" .. tostring(e))
        end
    end, nil)
    emit("HLESPAWNQ", "name=" .. name .. " class=" .. class .. " ok=" .. tostring(ok)
        .. " err=" .. string.gsub(tostring(err), "%s", "_"))
end

-- hle_spawnabs <name> <class> <x> <y> <z> [yaw] [key value ...]: spawns at
-- a world position, with extra keyvalues. HM-268: a class or model this
-- map hasn't loaded goes through spawnAsync (s69's soldier in a2_pistol,
-- spawned at once, logged "SetModel to nonresident asset" and closed the
-- game).
Convars:RegisterCommand("hle_spawnabs", function(_, name, class, x, y, z, yaw, ...)
    local kv = spawnKv(name, x, y, z, yaw, { ... })
    if Entities:FindByClassname(nil, class) == nil
        or (kv.model ~= nil and Entities:FindByModel(nil, kv.model) == nil) then
        spawnAsync(name, class, kv)
        return
    end
    local e = SpawnEntityFromTableSynchronous(class, kv)
    if valid(e) then
        emit("HLESPAWN", "name=" .. name .. " class=" .. class .. " i=" .. e:GetEntityIndex()
            .. " at=" .. v3(e:GetAbsOrigin()) .. " model=" .. tostring(get(e, "GetModelName")))
    else
        emit("HLEERR", "what=spawn name=" .. name .. " class=" .. class)
    end
end, "HM-27: spawn an entity at a world position", 0)

-- hle_spawnasync <name> <class> <x> <y> <z> [yaw] [key value ...]: as
-- hle_spawnabs, always through spawnAsync (HM-268).
Convars:RegisterCommand("hle_spawnasync", function(_, name, class, x, y, z, yaw, ...)
    spawnAsync(name, class, spawnKv(name, x, y, z, yaw, { ... }))
end, "HM-268: spawn an entity once what it needs is loaded", 0)

-- hle_go <ent> <x> <y> <z>: NpcForceGoPosition (run).
Convars:RegisterCommand("hle_go", function(_, name, x, y, z, run)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=go name=" .. tostring(name))
        return
    end
    local pos = Vector(tonumber(x), tonumber(y), tonumber(z))
    local ok, v
    if run == "walk" or run == "run" then
        ok, v = try(e, "NpcForceGoPosition", pos, run == "run", 16)
    elseif run == "two" then
        ok, v = try(e, "NpcForceGoPosition", pos, true)
    else
        ok, v = try(e, "NpcForceGoPosition", pos)
    end
    emit("HLEGO", "name=" .. name .. " ok=" .. tostring(ok) .. " v=" .. tostring(v))
end, "HM-27: send an NPC to a position", 0)

---------------------------------------------------------------------------
-- Watching: one line per entity at a rate, so movement can be read back.

local watch = { names = {}, hz = 10, last = -1 }

Convars:RegisterCommand("hle_watch", function(_, hz, ...)
    watch.names = { ... }
    watch.hz = tonumber(hz) or 10
    emit("HLEWATCH", "hz=" .. watch.hz .. " n=" .. #watch.names)
end, "HM-27: hle_watch <hz> <ent> ...: print their state at a rate (none: stop)", 0)

-- Where an animated point of the model (an attachment such as the eyes) is,
-- relative to the entity's origin: it moves when the animation plays, so it
-- shows whether a copy is animating like the original.
local ATTACH = { "eyes", "head", "mouth", "anim_attachment_head", "forward" }

-- hle_att_off: skip attachment reads (reading them on a Combine soldier
-- closed the game in runs s14 and s15).
local attachOn = true

Convars:RegisterCommand("hle_att_off", function()
    attachOn = false
end, "HM-27: stop reading attachments", 0)

local function attachOffset(e)
    if not attachOn then
        return nil, nil
    end
    for _, a in ipairs(ATTACH) do
        local ok, idx = try(e, "ScriptLookupAttachment", a)
        if ok and idx ~= nil and idx > 0 then
            local p = get(e, "GetAttachmentOrigin", idx)
            if p ~= nil then
                local o = e:GetAbsOrigin()
                return a, p - o
            end
        end
    end
    return nil, nil
end

Convars:RegisterCommand("hle_att", function(_, name, ...)
    local e = byName(name)
    if e == nil then
        return
    end
    local parts = {}
    for _, a in ipairs({ ... }) do
        local ok, idx = try(e, "ScriptLookupAttachment", a)
        table.insert(parts, a .. "=" .. tostring(ok and idx))
    end
    emit("HLEATT", "name=" .. name .. " " .. table.concat(parts, " "))
end, "HM-27: look up attachments", 0)

watch.graph = {}

Convars:RegisterCommand("hle_watchgraph", function(_, ...)
    watch.graph = { ... }
end, "HM-27: graph parameters to add to watch lines", 0)

local function watchTick(now)
    if #watch.names == 0 or now - watch.last < 1 / watch.hz then
        return
    end
    watch.last = now
    for _, n in ipairs(watch.names) do
        local e = byName(n)
        if e ~= nil then
            local _, off = attachOffset(e)
            local g = {}
            for _, p in ipairs(watch.graph) do
                local v = get(e, "GetGraphParameter", p)
                if type(v) == "number" then
                    v = f2(v)
                end
                table.insert(g, p .. "=" .. tostring(v))
            end
            emit("HLEW", "t=" .. f2(now) .. " name=" .. n
                .. " pos=" .. v3(get(e, "GetAbsOrigin"))
                .. " yaw=" .. f2((get(e, "GetAnglesAsVector") or Vector(0, 0, 0)).y)
                .. " att=" .. v3(off)
                .. " hp=" .. tostring(get(e, "GetHealth"))
                .. " goal=" .. tostring(get(e, "NpcNavGoalActive"))
                .. (#g > 0 and (" " .. table.concat(g, " ")) or ""))
        else
            emit("HLEW", "t=" .. f2(now) .. " name=" .. n .. " gone=1")
        end
    end
end

---------------------------------------------------------------------------
-- Mirroring: drive one entity from another, as a client would from the
-- host's numbers, and measure how well it holds.
--
-- hle_mirror <src> <dst> <dx> <dy> <hz> <delay> [param ...]
--   hz: how often the "host" samples src (as it would send over the net)
--   delay: seconds the "client" stays behind, interpolating between samples
--   params: animgraph parameters copied from src to dst when they change
-- Every second it prints HLEMIR with:
--   drift: how far dst moved on its own between our set and the next frame
--   err: distance between dst (minus the offset) and src now
--   att: how differently they are posed (their eye points, model space)
--   psets: parameter writes, pok: of them accepted

local mirrors = {}

local function newStat()
    return { n = 0, drift = 0, dmax = 0, err = 0, emax = 0, att = 0, amax = 0, an = 0, psets = 0, pok = 0 }
end

Convars:RegisterCommand("hle_mirror", function(_, src, dst, dx, dy, hz, delay, ...)
    mirrors[dst] = {
        src = src, dst = dst,
        off = Vector(tonumber(dx) or 0, tonumber(dy) or 0, 0),
        hz = tonumber(hz) or 30,
        delay = tonumber(delay) or 0,
        params = { ... },
        buf = {},
        lastSample = -1,
        placed = nil,
        sent = {},
        stat = newStat(),
        since = Time(),
    }
    emit("HLEMIRROR", "src=" .. src .. " dst=" .. dst .. " hz=" .. tostring(hz) .. " delay=" .. tostring(delay)
        .. " params=" .. table.concat({ ... }, ","))
end, "HM-27: drive dst from src", 0)

-- hle_puppetanim <dst> <idle> <walk> <run> <attack> (HM-52): dst plays
-- these named animations like HM-32's puppets, from src's parameters.
Convars:RegisterCommand("hle_puppetanim", function(_, dst, idle, walk, run, attack)
    local m = mirrors[dst]
    if m ~= nil then
        m.anims = { idle = idle, walk = walk, run = run, attack = attack }
    end
end, "HM-52: a mirror plays named animations", 0)

-- hle_puppetseq <dst> <walk sequence> <idle sequence>
Convars:RegisterCommand("hle_puppetseq", function(_, dst, walk, idle)
    local m = mirrors[dst]
    if m ~= nil then
        m.walkSeq, m.idleSeq = walk, idle
    end
end, "HM-27: drive a puppet's sequence from the host's b_walking", 0)

Convars:RegisterCommand("hle_unmirror", function(_, dst)
    mirrors[dst] = nil
    emit("HLEUNMIRROR", "dst=" .. tostring(dst))
end, "HM-27: stop driving dst", 0)

local function setParam(d, p, v)
    local ok
    if type(v) == "boolean" then
        ok = try(d, "SetGraphParameterBool", p, v)
    elseif type(v) == "number" then
        if string.sub(p, 1, 2) == "e_" then
            ok = try(d, "SetGraphParameterEnum", p, v)
        elseif string.sub(p, 1, 2) == "i_" then
            ok = try(d, "SetGraphParameterInt", p, v)
        else
            ok = try(d, "SetGraphParameterFloat", p, v)
        end
    elseif v ~= nil then
        ok = try(d, "SetGraphParameter", p, v)
    end
    return ok
end

local function mirrorTick(now)
    for key, m in pairs(mirrors) do
        local s, d = byName(m.src), byName(m.dst)
        if s == nil or d == nil then
            emit("HLEMIR", "dst=" .. key .. " gone=1")
            mirrors[key] = nil
        else
            -- the host samples at hz
            if now - m.lastSample >= 1 / m.hz - 0.001 then
                m.lastSample = now
                local params = {}
                for _, p in ipairs(m.params) do
                    params[p] = get(s, "GetGraphParameter", p)
                end
                table.insert(m.buf, { t = now, pos = s:GetAbsOrigin(), yaw = s:GetAnglesAsVector().y, params = params })
            end
            -- the client shows now - delay, between two samples
            local at = now - m.delay
            while #m.buf >= 3 and m.buf[2].t <= at do
                table.remove(m.buf, 1)
            end
            local a, b = m.buf[1], m.buf[2]
            local pos, yaw, params
            if a ~= nil then
                if b ~= nil and at > a.t then
                    local k = math.min(1, (at - a.t) / (b.t - a.t))
                    pos = a.pos + (b.pos - a.pos) * k
                    local dyaw = ((b.yaw - a.yaw + 540) % 360) - 180
                    yaw = a.yaw + dyaw * k
                else
                    pos, yaw = a.pos, a.yaw
                end
                params = a.params
            end
            local st = m.stat
            if pos ~= nil then
                local cur = d:GetAbsOrigin()
                if m.placed ~= nil then
                    local dr = (cur - m.placed):Length()
                    st.drift = st.drift + dr
                    if dr > st.dmax then st.dmax = dr end
                end
                local e = ((cur - m.off) - s:GetAbsOrigin()):Length()
                st.err = st.err + e
                if e > st.emax then st.emax = e end
                local _, ao = attachOffset(s)
                local _, bo = attachOffset(d)
                -- how much each pose moved since the last frame: shows
                -- whether the copy animates at all, and as much as src
                if ao ~= nil and m.lastAo ~= nil then
                    st.smov = (st.smov or 0) + (ao - m.lastAo):Length()
                end
                if bo ~= nil and m.lastBo ~= nil then
                    st.dmov = (st.dmov or 0) + (bo - m.lastBo):Length()
                end
                m.lastAo, m.lastBo = ao, bo
                if ao ~= nil and bo ~= nil then
                    local ad = (ao - bo):Length()
                    st.att = st.att + ad
                    st.an = st.an + 1
                    if ad > st.amax then st.amax = ad end
                end
                local target = pos + m.off
                d:SetAbsOrigin(target)
                d:SetAbsAngles(0, yaw, 0)
                -- a puppet (prop_dynamic) has no animgraph: pick a
                -- sequence from the host's b_walking instead
                -- HM-52: the way HM-32's puppets play: a named animation
                -- for what the host is doing, with SetAnimation inputs
                if m.anims ~= nil and params ~= nil then
                    local code = "idle"
                    if params.b_melee or params.b_swat then
                        code = "attack"
                    elseif params.b_sprinting then
                        code = "run"
                    elseif params.b_walking then
                        code = "walk"
                    end
                    if m.code ~= code then
                        m.code = code
                        local name = m.anims[code]
                        if code ~= "attack" then
                            DoEntFireByInstanceHandle(d, "SetDefaultAnimation", name, 0, nil, nil)
                        end
                        DoEntFireByInstanceHandle(d, "SetAnimation", name, 0, nil, nil)
                        st.psets = st.psets + 1
                    end
                end
                if m.walkSeq ~= nil and params ~= nil then
                    local want = params.b_walking and m.walkSeq or m.idleSeq
                    if m.seq ~= want then
                        m.seq = want
                        try(d, "SetSequence", want)
                        st.psets = st.psets + 1
                    end
                end
                for p, v in pairs((m.walkSeq == nil and m.anims == nil) and params or {}) do
                    if m.sent[p] ~= v then
                        m.sent[p] = v
                        st.psets = st.psets + 1
                        if setParam(d, p, v) then
                            st.pok = st.pok + 1
                        end
                    end
                end
                m.placed = target
                st.n = st.n + 1
            end
            if now - m.since >= 1 then
                local n = math.max(st.n, 1)
                local pv = {}
                for _, p in ipairs(m.params) do
                    table.insert(pv, p .. "=" .. tostring(get(s, "GetGraphParameter", p)) .. "/" .. tostring(get(d, "GetGraphParameter", p)))
                end
                emit("HLEMIR", "t=" .. f2(now) .. " dst=" .. key .. " frames=" .. st.n
                    .. " drift=" .. f2(st.drift / n) .. " dmax=" .. f2(st.dmax)
                    .. " err=" .. f2(st.err / n) .. " emax=" .. f2(st.emax)
                    .. " att=" .. f2(st.att / math.max(st.an, 1)) .. " amax=" .. f2(st.amax)
                    .. " smov=" .. f2(st.smov or 0) .. " dmov=" .. f2(st.dmov or 0)
                    .. " psets=" .. st.psets .. " pok=" .. st.pok
                    .. " spos=" .. v3(s:GetAbsOrigin()) .. " " .. table.concat(pv, " "))
                m.stat = newStat()
                m.since = now
            end
        end
    end
end

-- Steering: the copy keeps its own AI (so it animates itself) and is sent
-- after src with NpcForceGoPosition; it is teleported only when it falls
-- more than `snap` units behind.
-- hle_steer <src> <dst> <dx> <dy> <snap>
local steers = {}

Convars:RegisterCommand("hle_steer", function(_, src, dst, dx, dy, snap)
    steers[dst] = { src = src, dst = dst, off = Vector(tonumber(dx) or 0, tonumber(dy) or 0, 0),
        snap = tonumber(snap) or 64, next = 0, since = Time(),
        st = { n = 0, err = 0, emax = 0, snaps = 0, gos = 0, mov = 0, smov = 0 } }
    emit("HLESTEER", "src=" .. src .. " dst=" .. dst)
end, "HM-27: steer dst after src with its own AI", 0)

Convars:RegisterCommand("hle_unsteer", function(_, dst)
    steers[dst] = nil
end, "HM-27: stop steering dst", 0)

local function steerTick(now)
    for key, m in pairs(steers) do
        local s, d = byName(m.src), byName(m.dst)
        if s == nil or d == nil then
            steers[key] = nil
        else
            local want = s:GetAbsOrigin() + m.off
            local cur = d:GetAbsOrigin()
            local e = (cur - want):Length()
            local st = m.st
            st.n = st.n + 1
            st.err = st.err + e
            if e > st.emax then st.emax = e end
            local _, ao = attachOffset(s)
            local _, bo = attachOffset(d)
            if ao ~= nil and m.lastAo ~= nil then st.smov = st.smov + (ao - m.lastAo):Length() end
            if bo ~= nil and m.lastBo ~= nil then st.mov = st.mov + (bo - m.lastBo):Length() end
            m.lastAo, m.lastBo = ao, bo
            if now >= m.next then
                m.next = now + 0.25
                if e > m.snap then
                    d:SetAbsOrigin(want)
                    d:SetAbsAngles(0, s:GetAnglesAsVector().y, 0)
                    st.snaps = st.snaps + 1
                elseif e > 12 then
                    try(d, "NpcForceGoPosition", want, e > 48, 8)
                    st.gos = st.gos + 1
                end
            end
            if now - m.since >= 1 then
                local n = math.max(st.n, 1)
                emit("HLESTEERST", "t=" .. f2(now) .. " dst=" .. key .. " err=" .. f2(st.err / n) .. " emax=" .. f2(st.emax)
                    .. " snaps=" .. st.snaps .. " gos=" .. st.gos .. " smov=" .. f2(st.smov) .. " dmov=" .. f2(st.mov)
                    .. " spos=" .. v3(s:GetAbsOrigin()) .. " dpos=" .. v3(cur)
                    .. " walk=" .. tostring(get(s, "GetGraphParameter", "b_walking")) .. "/" .. tostring(get(d, "GetGraphParameter", "b_walking")))
                m.st = { n = 0, err = 0, emax = 0, snaps = 0, gos = 0, mov = 0, smov = 0 }
                m.since = now
            end
        end
    end
end

-- hle_move <ent> <x> <y> <z>: SetAbsOrigin.
Convars:RegisterCommand("hle_move", function(_, name, x, y, z)
    local e = byName(name)
    if e ~= nil then
        e:SetAbsOrigin(Vector(tonumber(x), tonumber(y), tonumber(z)))
        emit("HLEMOVE", "name=" .. name .. " pos=" .. v3(e:GetAbsOrigin()))
    end
end, "HM-27: move an entity", 0)

---------------------------------------------------------------------------
-- Damage, death and game events

-- hle_damage <ent> <amount> [type] [attacker]: TakeDamage with a damage info
-- from the player (or the named attacker). type: a DMG_ number (2 = bullet).
Convars:RegisterCommand("hle_damage", function(_, name, amount, dtype, attacker)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=damage name=" .. tostring(name))
        return
    end
    local a = attacker and byName(attacker) or player()
    local before = get(e, "GetHealth")
    local info = CreateDamageInfo(a, a, Vector(0, 0, 0), e:GetCenter(), tonumber(amount) or 10, tonumber(dtype) or 2)
    local ok, v = pcall(function() return e:TakeDamage(info) end)
    DestroyDamageInfo(info)
    emit("HLEDAMAGE", "name=" .. name .. " ok=" .. tostring(ok) .. " v=" .. tostring(v)
        .. " before=" .. tostring(before) .. " after=" .. tostring(valid(e) and get(e, "GetHealth") or "gone"))
end, "HM-27: deal damage to an entity", 0)

local EVENTS = {
    "entity_hurt", "entity_killed", "npc_hurt", "player_hurt", "player_death",
    "break_prop", "break_breakable", "physgun_pickup", "player_shoot",
    "weapon_fire", "bullet_impact", "grenade_bounce", "hegrenade_detonate",
    "npc_death", "entity_hurt_by_player", "player_attacked", "player_shoot_weapon",
}

local function eventText(data)
    local parts = {}
    for k, v in pairs(data or {}) do
        table.insert(parts, tostring(k) .. "=" .. tostring(v))
    end
    table.sort(parts)
    return table.concat(parts, " ")
end

Convars:RegisterCommand("hle_events", function()
    local ok_n = 0
    for _, name in ipairs(EVENTS) do
        local ok, id = pcall(ListenToGameEvent, name, function(data)
            emit("HLEEVENT", "t=" .. f2(Time()) .. " event=" .. name .. " " .. eventText(data))
        end, nil)
        emit("HLELISTEN", "event=" .. name .. " ok=" .. tostring(ok) .. " id=" .. tostring(id))
        if ok then
            ok_n = ok_n + 1
        end
    end
end, "HM-27: listen to game events that could carry damage", 0)

-- hle_outputs <ent>: print the entity's damage and death outputs.
Convars:RegisterCommand("hle_outputs", function(_, name)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=outputs name=" .. tostring(name))
        return
    end
    local scope = e:GetOrCreatePrivateScriptScope()
    for _, out in ipairs({ "OnDamaged", "OnHealthChanged", "OnTakeDamage", "OnBreak", "OnDeath", "OnHalfHealth",
        "OnDamagedByPlayer", "OnFoundEnemy", "OnLostEnemy", "OnSleep", "OnWake" }) do
        local fname = "HLE_" .. out
        scope[fname] = function(args)
            emit("HLEOUT", "t=" .. f2(Time()) .. " name=" .. name .. " output=" .. out
                .. " activator=" .. tostring(args and args.activator and args.activator:GetClassname())
                .. " args=" .. eventText(args)
                .. " hp=" .. tostring(valid(e) and get(e, "GetHealth") or "gone"))
        end
        local ok = pcall(function() e:RedirectOutput(out, fname, e) end)
        emit("HLEHOOK", "name=" .. name .. " output=" .. out .. " ok=" .. tostring(ok))
    end
end, "HM-27: report an entity's damage and death outputs", 0)

-- hle_hook <ent> <output...>: HM-300. Report the named outputs of one entity
--   (a barnacle's OnGrab, OnRelease), as hle_outputs does for its fixed list.
-- hle_listen <event...>: HM-300. Print the named game events (HLEEVENT), for
--   events hle_events doesn't list (barnacle_grabbed_zombie and the like).
Convars:RegisterCommand("hle_hook", function(_, name, ...)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=hook name=" .. tostring(name))
        return
    end
    local scope = e:GetOrCreatePrivateScriptScope()
    for _, out in ipairs({ ... }) do
        local fname = "HLEHK_" .. out
        scope[fname] = function(args)
            emit("HLEOUT", "t=" .. f2(Time()) .. " name=" .. name .. " output=" .. out
                .. " activator=" .. tostring(args and valid(args.activator)
                    and (args.activator:GetClassname() .. ":" .. tostring(args.activator:GetName())))
                .. " hp=" .. tostring(valid(e) and get(e, "GetHealth") or "gone"))
        end
        local ok = pcall(function() e:RedirectOutput(out, fname, e) end)
        emit("HLEHOOK", "name=" .. name .. " output=" .. out .. " ok=" .. tostring(ok))
    end
end, "HM-300: report named outputs of an entity", 0)

Convars:RegisterCommand("hle_listen", function(_, ...)
    for _, ev in ipairs({ ... }) do
        local ok = pcall(ListenToGameEvent, ev, function(data)
            emit("HLEEVENT", "t=" .. f2(Time()) .. " event=" .. ev .. " " .. eventText(data))
        end, nil)
        emit("HLELISTEN", "event=" .. ev .. " ok=" .. tostring(ok))
    end
end, "HM-300: print named game events", 0)

-- hle_near <x> <y> <z> <radius>: entities around a point (ragdolls, gibs).
Convars:RegisterCommand("hle_near", function(_, x, y, z, r)
    local list = Entities:FindAllInSphere(Vector(tonumber(x), tonumber(y), tonumber(z)), tonumber(r) or 128)
    for _, e in ipairs(list) do
        emit("HLENEAR", "i=" .. e:GetEntityIndex() .. " class=" .. e:GetClassname()
            .. " name=" .. tostring(e:GetName()) .. " pos=" .. v3(e:GetAbsOrigin())
            .. " model=" .. tostring(get(e, "GetModelName")))
    end
    emit("HLENEARDONE", "n=" .. #list)
end, "HM-27: list entities near a point", 0)

-- hle_class <class>: every entity of a class with its position.
Convars:RegisterCommand("hle_class", function(_, class)
    local list = Entities:FindAllByClassname(class)
    for _, e in ipairs(list) do
        emit("HLECLASS", "i=" .. e:GetEntityIndex() .. " class=" .. class
            .. " name=" .. tostring(e:GetName()) .. " pos=" .. v3(e:GetAbsOrigin())
            .. " hp=" .. tostring(get(e, "GetHealth")) .. " seq=" .. tostring(get(e, "GetSequence")))
    end
    emit("HLECLASSDONE", "class=" .. class .. " n=" .. #list)
end, "HM-27: list entities of a class", 0)

-- hle_floor <x> <y> <z>: the floor under a point.
Convars:RegisterCommand("hle_floor", function(_, x, y, z)
    local t = { startpos = Vector(tonumber(x), tonumber(y), tonumber(z) + 32),
        endpos = Vector(tonumber(x), tonumber(y), tonumber(z) - 512), mask = 33570827 }
    TraceLine(t)
    emit("HLEFLOOR", "hit=" .. tostring(t.hit) .. " pos=" .. v3(t.pos))
end, "HM-27: trace down to the floor", 0)

-- hle_los <x0> <y0> <z0> <x1> <y1> <z1>: what a ray between two points meets
-- (world only, the mask hle_floor uses). HM-333.
Convars:RegisterCommand("hle_los", function(_, x0, y0, z0, x1, y1, z1)
    local a = Vector(tonumber(x0), tonumber(y0), tonumber(z0))
    local b = Vector(tonumber(x1), tonumber(y1), tonumber(z1))
    local t = { startpos = a, endpos = b, mask = 33570827 }
    TraceLine(t)
    emit("HLELOS", "from=" .. v3(a) .. " to=" .. v3(b) .. " hit=" .. tostring(t.hit)
        .. " start=" .. tostring(t.startsolid) .. " pos=" .. v3(t.pos))
end, "HM-333: what a ray between two points meets", 0)

-- hle_profile <x> <y0> <y1> <step> <z>: the floor under (x, y) from z down,
-- for y from y0 to y1 (a cross-section of a corridor). HM-333.
Convars:RegisterCommand("hle_profile", function(_, x, y0, y1, step, z)
    x, y0, y1, step, z = tonumber(x), tonumber(y0), tonumber(y1), tonumber(step), tonumber(z)
    for y = y0, y1, step do
        local t = { startpos = Vector(x, y, z), endpos = Vector(x, y, z - 400), mask = 33570827 }
        TraceLine(t)
        emit("HLEPROF", "x=" .. x .. " y=" .. y .. " hit=" .. tostring(t.hit)
            .. " start=" .. tostring(t.startsolid) .. " z=" .. string.format("%.1f", t.pos.z))
    end
end, "HM-333: a cross-section of the floor", 0)

-- hle_scan <x0> <y0> <x1> <y1> <step> <z>: one row per y, "#" where the
-- floor is within 16 units of z, "." elsewhere.
Convars:RegisterCommand("hle_scan", function(_, x0, y0, x1, y1, step, z)
    x0, y0, x1, y1, step, z = tonumber(x0), tonumber(y0), tonumber(x1), tonumber(y1), tonumber(step), tonumber(z)
    for y = y1, y0, -step do
        local row = {}
        for x = x0, x1, step do
            local t = { startpos = Vector(x, y, z + 40), endpos = Vector(x, y, z - 200), mask = 33570827 }
            TraceLine(t)
            table.insert(row, (t.hit and t.startsolid ~= true and math.abs(t.pos.z - z) < 16) and "#" or ".")
        end
        emit("HLESCAN", "y=" .. y .. " row=" .. table.concat(row))
    end
end, "HM-27: map of floor near a height", 0)

-- hle_sig <class> <fn> ...: the engine's description of script functions.
Convars:RegisterCommand("hle_sig", function(_, class, ...)
    for _, fn in ipairs({ ... }) do
        local t = _G[class]
        local f = t and t[fn]
        local ok, sig = pcall(GetFunctionSignature, f, fn)
        emit("HLESIG", "class=" .. class .. " fn=" .. fn .. " sig=" .. tostring(ok and sig or "?"))
    end
end, "HM-27: script function signatures", 0)

-- hle_fire <ent> <input> [value words...]: fires an input with a value
-- that may hold spaces (SetRelationship "be D_HT 99").
Convars:RegisterCommand("hle_fire", function(_, name, input, ...)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=fire name=" .. tostring(name))
        return
    end
    local value = table.concat({ ... }, " ")
    local ok, err = pcall(DoEntFireByInstanceHandle, e, input, value, 0, player(), player())
    emit("HLEFIRE", "name=" .. name .. " input=" .. input .. " value=" .. value .. " ok=" .. tostring(ok)
        .. (ok and "" or " err=" .. tostring(err)))
end, "HM-27: fire an input at an entity", 0)

-- hle_throw <prop> <target> <speed>: launches a physics prop at a target.
Convars:RegisterCommand("hle_throw", function(_, name, target, speed)
    local e, t = byName(name), byName(target)
    if e == nil or t == nil then
        emit("HLEERR", "what=throw")
        return
    end
    local dir = t:GetCenter() - e:GetAbsOrigin()
    dir = dir:Normalized()
    local ok, err = pcall(function() e:ApplyAbsVelocityImpulse(dir * (tonumber(speed) or 600)) end)
    emit("HLETHROW", "name=" .. name .. " target=" .. target .. " ok=" .. tostring(ok) .. " err=" .. tostring(err))
end, "HM-27: throw a physics prop at an entity", 0)

-- hle_graph <ent> <param> ...: reads animgraph parameters.
Convars:RegisterCommand("hle_graph", function(_, name, ...)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=graph name=" .. tostring(name))
        return
    end
    local parts = {}
    for _, p in ipairs({ ... }) do
        local ok, v = try(e, "GetGraphParameter", p)
        if type(v) == "userdata" and v.x ~= nil then
            v = v3(v)
        end
        table.insert(parts, p .. "=" .. (ok and tostring(v) or "ERR"))
    end
    emit("HLEGRAPH", "t=" .. f2(Time()) .. " name=" .. name .. " " .. table.concat(parts, " "))
end, "HM-27: read animgraph parameters", 0)

---------------------------------------------------------------------------
-- Looks (HM-52): what makes one zombie look unlike another, as far as a
-- script can read it, and whether a copy can be made to look the same.

local function numStr(v)
    if type(v) == "number" then
        return string.format("%.0f", v)
    end
    return tostring(v)
end

local function lookOf(e)
    local c = get(e, "GetRenderColor")
    local parts = {
        "model=" .. tostring(get(e, "GetModelName")),
        "hash=" .. numStr(get(e, "GetMaterialGroupHash")),
        "mask=" .. numStr(get(e, "GetMaterialGroupMask")),
        "scale=" .. tostring(get(e, "GetModelScale")),
        "absscale=" .. tostring(get(e, "GetAbsScale")),
        "color=" .. (c ~= nil and c.x ~= nil and v3(c) or tostring(c)),
        "alpha=" .. tostring(get(e, "GetRenderAlpha")),
        "skin=" .. tostring(get(e, "GetSkin")),
        "bg0=" .. tostring(get(e, "GetBodygroup", 0)),
    }
    return table.concat(parts, " ")
end

local function lookLines(e, name)
    emit("HLELOOK", "name=" .. name .. " i=" .. e:GetEntityIndex() .. " class=" .. tostring(get(e, "GetClassname"))
        .. " " .. lookOf(e))
    local ok, kids = try(e, "GetChildren")
    local n = 0
    if ok and type(kids) == "table" then
        for _, k in pairs(kids) do
            if valid(k) then
                n = n + 1
                emit("HLELOOKKID", "of=" .. name .. " i=" .. k:GetEntityIndex() .. " class="
                    .. tostring(get(k, "GetClassname")) .. " kname=" .. tostring(get(k, "GetName"))
                    .. " rel=" .. v3(k:GetAbsOrigin() - e:GetAbsOrigin()) .. " " .. lookOf(k))
            end
        end
    end
    emit("HLELOOKEND", "name=" .. name .. " kids=" .. n)
end

-- hle_look <ent>: one entity's look and its children's.
Convars:RegisterCommand("hle_look", function(_, name)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=look name=" .. tostring(name))
        return
    end
    lookLines(e, name)
end, "HM-52: an entity's look", 0)

-- hle_lookall <class>: the look of every entity of a class.
Convars:RegisterCommand("hle_lookall", function(_, class)
    local all = Entities:FindAllByClassname(class)
    for _, e in pairs(all) do
        lookLines(e, tostring(e:GetEntityIndex()))
    end
    emit("HLELOOKALL", "class=" .. tostring(class) .. " n=" .. #all)
end, "HM-52: looks of a class", 0)

-- hle_lookcopy <src> <dst>: sets dst's material group, mesh group mask,
-- scale and colour from src, then prints both.
Convars:RegisterCommand("hle_lookcopy", function(_, src, dst)
    local s, d = byName(src), byName(dst)
    if s == nil or d == nil then
        emit("HLEERR", "what=lookcopy")
        return
    end
    local r = {}
    local function step(label, f)
        local ok, err = pcall(f)
        table.insert(r, label .. "=" .. (ok and "ok" or tostring(err)))
    end
    step("hash", function() d:SetMaterialGroupHash(s:GetMaterialGroupHash()) end)
    step("mask", function() d:SetMaterialGroupMask(s:GetMaterialGroupMask()) end)
    step("scale", function() d:SetModelScale(s:GetModelScale()) end)
    step("color", function()
        local c = s:GetRenderColor()
        d:SetRenderColor(c.x, c.y, c.z)
    end)
    emit("HLELOOKCOPY", "src=" .. src .. " dst=" .. dst .. " " .. table.concat(r, " "))
    lookLines(s, src)
    lookLines(d, dst)
end, "HM-52: copy a look", 0)

-- hle_kidcopy <src> <dst> [follow|parent]: removes dst's prop_dynamic
-- children and gives it one for each of src's, made with the same model
-- and attached by FollowEntity (bone merge) or SetParent.
Convars:RegisterCommand("hle_kidcopy", function(_, src, dst, how)
    local s, d = byName(src), byName(dst)
    if s == nil or d == nil then
        emit("HLEERR", "what=kidcopy")
        return
    end
    local removed, added, failed = 0, 0, 0
    for _, k in pairs(d:GetChildren()) do
        if valid(k) and k:GetClassname() == "prop_dynamic" then
            UTIL_Remove(k)
            removed = removed + 1
        end
    end
    for _, k in pairs(s:GetChildren()) do
        if valid(k) and k:GetClassname() == "prop_dynamic" then
            local p = d:GetAbsOrigin()
            local ok, c = pcall(SpawnEntityFromTableSynchronous, "prop_dynamic", {
                model = k:GetModelName(),
                origin = string.format("%f %f %f", p.x, p.y, p.z),
                solid = "0",
            })
            if ok and valid(c) then
                local okF, err
                if how == "parent" then
                    okF, err = pcall(function() c:SetParent(d, "") end)
                else
                    okF, err = pcall(function() c:FollowEntity(d, true) end)
                end
                if okF then
                    added = added + 1
                else
                    failed = failed + 1
                    emit("HLEERR", "what=follow err=" .. tostring(err))
                end
            else
                failed = failed + 1
            end
        end
    end
    emit("HLEKIDCOPY", "src=" .. src .. " dst=" .. dst .. " how=" .. tostring(how) .. " removed=" .. removed
        .. " added=" .. added .. " failed=" .. failed)
end, "HM-52: copy cosmetic children", 0)

-- hle_masktest <src> <dst>: what type the mesh group mask is, and whether
-- it can be set from a string or a number (as it arrives over the console).
Convars:RegisterCommand("hle_masktest", function(_, src, dst)
    local s, d = byName(src), byName(dst)
    if s == nil or d == nil then
        return
    end
    local m = s:GetMaterialGroupMask()
    local text = numStr(m)
    local r = { "type=" .. type(m), "text=" .. text }
    local okS, errS = pcall(function() d:SetMaterialGroupMask(text) end)
    table.insert(r, "fromstring=" .. tostring(okS) .. ":" .. numStr(d:GetMaterialGroupMask()) .. ":" .. tostring(errS))
    pcall(function() d:SetMaterialGroupMask(0) end)
    local okN, errN = pcall(function() d:SetMaterialGroupMask(tonumber(text)) end)
    table.insert(r, "fromnumber=" .. tostring(okN) .. ":" .. numStr(d:GetMaterialGroupMask()) .. ":" .. tostring(errN))
    emit("HLEMASK", table.concat(r, " "))
    local mt = getmetatable(m)
    local keys = {}
    if type(mt) == "table" then
        for k, v in pairs(mt) do
            table.insert(keys, tostring(k) .. ":" .. type(v))
        end
        if type(mt.__index) == "table" then
            for k, v in pairs(mt.__index) do
                table.insert(keys, "idx." .. tostring(k) .. ":" .. type(v))
            end
        end
    end
    emit("HLEMASKMT", "mt=" .. type(mt) .. " keys=" .. table.concat(keys, ","))
    local g = {}
    for k, v in pairs(_G) do
        if type(k) == "string" and (string.find(string.lower(k), "64") or string.find(string.lower(k), "int")) then
            table.insert(g, k .. ":" .. type(v))
        end
    end
    emit("HLEMASKG", "g=" .. table.concat(g, ","))
    -- arithmetic on the userdata
    local tries = {
        { "add", function() return m + 1 end },
        { "sub", function() return m - m end },
        { "mul", function() return m * 1 end },
        { "eq", function() return m == m end },
        { "tostr", function() return tostring(m) end },
    }
    for _, t in ipairs(tries) do
        local ok, v = pcall(t[2])
        emit("HLEMASKOP", t[1] .. " ok=" .. tostring(ok) .. " type=" .. type(v) .. " v=" .. tostring(v))
    end
end, "HM-52: mask types", 0)

-- The bits of a decimal number (up to 64 bits) given as text: [0..63].
local function decBits(text)
    local digits = {}
    for c in string.gmatch(text, "%d") do
        table.insert(digits, tonumber(c))
    end
    local bits = {}
    for i = 0, 63 do
        local rem = 0
        local any = false
        for j = 1, #digits do
            local cur = rem * 10 + digits[j]
            digits[j] = math.floor(cur / 2)
            rem = cur % 2
            if digits[j] ~= 0 then any = true end
        end
        bits[i] = rem == 1
        if not any then
            for k = i + 1, 63 do bits[k] = false end
            break
        end
    end
    return bits
end

-- hle_maskbits <src> <dst>: sets dst's mask to src's, bit by bit, from
-- src's mask as decimal text (as it would arrive over the console).
Convars:RegisterCommand("hle_maskbits", function(_, src, dst)
    local s, d = byName(src), byName(dst)
    if s == nil or d == nil then
        return
    end
    local text = tostring(s:GetMaterialGroupMask())
    local bits = decBits(text)
    local m = d:GetMaterialGroupMask()
    local before = tostring(m)
    local okAll, err = pcall(function()
        for i = 0, 63 do
            if bits[i] ~= m:IsBitSet(i) then
                local r
                if bits[i] then r = m:SetBit(i) else r = m:ClearBit(i) end
                if type(r) == "userdata" then m = r end
            end
        end
        d:SetMaterialGroupMask(m)
    end)
    emit("HLEMASKBITS", "src=" .. text .. " before=" .. before .. " built=" .. tostring(m)
        .. " after=" .. tostring(d:GetMaterialGroupMask()) .. " ok=" .. tostring(okAll) .. " err=" .. tostring(err))
end, "HM-52: set a mask bit by bit", 0)

-- hle_parentof <ent>: the entity's move parent.
Convars:RegisterCommand("hle_parentof", function(_, name)
    local e = byName(name)
    if e == nil then
        return
    end
    for _, k in pairs(e:GetChildren()) do
        local p = get(k, "GetMoveParent")
        emit("HLEPARENT", "of=" .. name .. " kid=" .. k:GetEntityIndex() .. " class=" .. k:GetClassname()
            .. " parent=" .. tostring(p and p:GetEntityIndex()) .. " rel=" .. v3(k:GetAbsOrigin() - e:GetAbsOrigin())
            .. " lorigin=" .. v3(get(k, "GetLocalOrigin")))
    end
end, "HM-52: how children hang", 0)

-- hle_anim <ent>: the sequence an entity reports now, its cycle, and where
-- its eye point is relative to its origin.
Convars:RegisterCommand("hle_anim", function(_, name)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=anim name=" .. tostring(name))
        return
    end
    local _, off = attachOffset(e)
    emit("HLEANIM", "t=" .. f2(Time()) .. " name=" .. name
        .. " seq=" .. tostring(get(e, "GetSequence"))
        .. " cycle=" .. tostring(get(e, "GetCycle"))
        .. " dur=" .. tostring(get(e, "ActiveSequenceDuration"))
        .. " fin=" .. tostring(get(e, "IsSequenceFinished"))
        .. " att=" .. v3(off)
        .. " walking=" .. tostring(get(e, "GetGraphParameter", "b_walking")))
end, "HM-52: sequence, cycle and pose of an entity", 0)

---------------------------------------------------------------------------
-- HM-53: what a shot hits

-- A point on entity e: an attachment's origin, "center", or "origin", plus
-- dz units up.
local function pointOn(e, what, dz)
    local p
    if what == "center" then
        p = e:GetCenter()
    elseif what == "origin" or what == nil then
        p = e:GetAbsOrigin()
    else
        local ok, idx = try(e, "ScriptLookupAttachment", what)
        if ok and idx ~= nil and idx > 0 then
            p = get(e, "GetAttachmentOrigin", idx)
        end
    end
    if p == nil then
        return nil
    end
    return p + Vector(0, 0, tonumber(dz) or 0)
end

local function traceText(t)
    local hit = t.enthit
    local name = "-"
    if hit ~= nil and valid(hit) then
        name = tostring(get(hit, "GetName")) .. "/" .. tostring(get(hit, "GetClassname"))
    end
    return "hit=" .. tostring(t.hit) .. " ent=" .. name .. " pos=" .. v3(t.pos)
        .. " frac=" .. f2(t.fraction or -1)
end

-- hle_rayat <ent> <what> <dz> <from-dx> <from-dy> <mask>: a trace from
-- (dx, dy) beside the point on ent to 32 units past it.
Convars:RegisterCommand("hle_rayat", function(_, name, what, dz, dx, dy, maskText)
    local e = byName(name)
    local p = e and pointOn(e, what, dz)
    if p == nil then
        emit("HLEERR", "what=rayat name=" .. tostring(name) .. " at=" .. tostring(what))
        return
    end
    local from = p + Vector(tonumber(dx) or 100, tonumber(dy) or 0, 0)
    local dir = (p - from):Normalized()
    local t = { startpos = from, endpos = p + dir * 32, mask = tonumber(maskText) or 1174421507 }
    local ok, err = pcall(TraceLine, t)
    emit("HLERAY", "name=" .. name .. " at=" .. tostring(what) .. " point=" .. v3(p)
        .. " mask=" .. tostring(t.mask) .. " ok=" .. tostring(ok) .. " " .. (ok and traceText(t) or tostring(err))
        .. " miss=" .. (t.pos and f2((t.pos - p):Length()) or "-"))
end, "HM-53: trace at a point on an entity", 0)

-- hle_pt <ent> <what>: where a point on an entity is.
Convars:RegisterCommand("hle_pt", function(_, name, what)
    local e = byName(name)
    local p = e and pointOn(e, what, 0)
    emit("HLEPT", "name=" .. tostring(name) .. " at=" .. tostring(what) .. " point=" .. (p and v3(p) or "-")
        .. " rel=" .. ((p and e) and v3(p - e:GetAbsOrigin()) or "-"))
end, "HM-53: a point on an entity", 0)

-- hle_follow <child> <parent> <merge 0|1>: FollowEntity.
Convars:RegisterCommand("hle_follow", function(_, child, parent, merge)
    local c = byName(child)
    local p = byName(parent)
    if c == nil or p == nil then
        emit("HLEERR", "what=follow")
        return
    end
    local ok, err = pcall(function() c:FollowEntity(p, merge == "1") end)
    emit("HLEFOLLOW", "child=" .. child .. " parent=" .. parent .. " merge=" .. tostring(merge)
        .. " ok=" .. tostring(ok) .. " err=" .. tostring(err) .. " at=" .. v3(c:GetAbsOrigin()))
end, "HM-53: one entity follows another (bone merge)", 0)

-- hle_aim <ent> <what> <dz>: turns our player's view to a point on ent.
Convars:RegisterCommand("hle_aim", function(_, name, what, dz)
    local e = byName(name)
    local p = e and pointOn(e, what, dz)
    local pl = player()
    if p == nil or pl == nil then
        emit("HLEERR", "what=aim")
        return
    end
    local eye = pl:EyePosition()
    local d = p - eye
    local yaw = math.deg(math.atan2(d.y, d.x))
    local pitch = -math.deg(math.atan2(d.z, math.sqrt(d.x * d.x + d.y * d.y)))
    SendToConsole(string.format("setang %.3f %.3f 0", pitch, yaw))
    emit("HLEAIM", "name=" .. name .. " at=" .. tostring(what) .. " point=" .. v3(p) .. " eye=" .. v3(eye)
        .. string.format(" pitch=%.2f yaw=%.2f dist=%.1f", pitch, yaw, d:Length()))
end, "HM-53: aim our view at a point on an entity", 0)

-- hle_merge <child> <parent> <effects>: SetParent and AddEffects (a bone
-- merge without FollowEntity, which makes the child non-solid).
Convars:RegisterCommand("hle_merge", function(_, child, parent, fx)
    local c = byName(child)
    local p = byName(parent)
    if c == nil or p == nil then
        emit("HLEERR", "what=merge")
        return
    end
    local ok, err = pcall(function()
        c:SetParent(p, "")
        c:SetLocalOrigin(Vector(0, 0, 0))
        c:SetLocalAngles(0, 0, 0)
        if (tonumber(fx) or 0) ~= 0 then
            c:AddEffects(tonumber(fx))
        end
    end)
    emit("HLEMERGE", "child=" .. child .. " parent=" .. parent .. " fx=" .. tostring(fx)
        .. " ok=" .. tostring(ok) .. " err=" .. tostring(err) .. " at=" .. v3(c:GetAbsOrigin()))
end, "HM-53: parent with effects", 0)

-- hle_target <shooter> <ent> <what> <dz>: SetTargetPosition on a shooter
-- (a func_tank) to a point on ent.
Convars:RegisterCommand("hle_target", function(_, shooter, name, what, dz)
    local s = byName(shooter)
    local e = byName(name)
    local p = e and pointOn(e, what, dz)
    if s == nil or p == nil then
        emit("HLEERR", "what=target")
        return
    end
    local text = string.format("%.3f %.3f %.3f", p.x, p.y, p.z)
    DoEntFireByInstanceHandle(s, "SetTargetPosition", text, 0, nil, nil)
    emit("HLETARGET", "shooter=" .. shooter .. " name=" .. name .. " at=" .. tostring(what) .. " point=" .. text)
end, "HM-53: aim a shooter at a point on an entity", 0)

-- hle_seqboth <copy> <puppet> <sequence>: the copy's ResetSequence and the
-- puppet's SetAnimation in the same moment.
Convars:RegisterCommand("hle_seqboth", function(_, copy, puppet, seq)
    local c = byName(copy)
    local p = byName(puppet)
    if c == nil or p == nil then
        emit("HLEERR", "what=seqboth")
        return
    end
    local ok1 = pcall(function() c:ResetSequence(seq) end)
    local ok2 = pcall(DoEntFireByInstanceHandle, p, "SetAnimation", seq, 0, nil, nil)
    emit("HLESEQ", "t=" .. f2(Time()) .. " copy=" .. copy .. " puppet=" .. puppet .. " seq=" .. seq
        .. " ok=" .. tostring(ok1) .. "," .. tostring(ok2))
end, "HM-53: one sequence on a copy and its puppet", 0)

-- hle_cmp <a> <b> <attachment...>: each attachment's place relative to its
-- entity's origin on both, and how far apart.
Convars:RegisterCommand("hle_cmp", function(_, a, b, ...)
    local ea = byName(a)
    local eb = byName(b)
    if ea == nil or eb == nil then
        emit("HLEERR", "what=cmp")
        return
    end
    local parts = {}
    for _, at in ipairs({ ... }) do
        local pa = pointOn(ea, at, 0)
        local pb = pointOn(eb, at, 0)
        if pa ~= nil and pb ~= nil then
            local ra = pa - ea:GetAbsOrigin()
            local rb = pb - eb:GetAbsOrigin()
            table.insert(parts, at .. "=" .. v3(ra) .. "/" .. v3(rb) .. ":" .. f2((ra - rb):Length()))
        end
    end
    emit("HLECMP", "t=" .. f2(Time()) .. " a=" .. a .. " b=" .. b .. " " .. table.concat(parts, " "))
end, "HM-53: compare attachments of two entities", 0)

-- hle_cvar <name...>: Convars:GetFloat for each (a script reads skill values).
Convars:RegisterCommand("hle_cvar", function(_, ...)
    local parts = {}
    for _, n in ipairs({ ... }) do
        local ok, v = pcall(function() return Convars:GetFloat(n) end)
        table.insert(parts, n .. "=" .. tostring(ok and v))
    end
    emit("HLECVAR", table.concat(parts, " "))
end, "HM-53: skill values as a script reads them", 0)

-- hle_part <ent> <what> <dz> <dx> <dy> <fromdz>: a trace from beside the
-- point (raised fromdz) at it; how far the hit is from the eyes and chest
-- attachments (HM-53: telling the head from the body).
Convars:RegisterCommand("hle_part", function(_, name, what, dz, dx, dy, fromdz)
    local e = byName(name)
    local p = e and pointOn(e, what, dz)
    if p == nil then
        emit("HLEERR", "what=part")
        return
    end
    local from = p + Vector(tonumber(dx) or -60, tonumber(dy) or 0, tonumber(fromdz) or 0)
    local dir = (p - from):Normalized()
    local t = { startpos = from, endpos = p + dir * 64, mask = 1174421507 }
    pcall(TraceLine, t)
    local eyes, chest = pointOn(e, "eyes", 0), pointOn(e, "chest", 0)
    local hit = t.hit and t.enthit == e
    emit("HLEPART", "name=" .. name .. " at=" .. tostring(what) .. " dz=" .. tostring(dz) .. " fromdz=" .. tostring(fromdz)
        .. " hit=" .. tostring(hit) .. " pos=" .. v3(t.pos)
        .. " deyes=" .. (hit and eyes and f2((t.pos - eyes):Length()) or "-")
        .. " dchest=" .. (hit and chest and f2((t.pos - chest):Length()) or "-")
        .. " eyes-chest=" .. ((eyes and chest) and f2((eyes - chest):Length()) or "-"))
end, "HM-53: where a trace meets a body, from the head and chest", 0)

-- hle_hp <ent>: health only.
Convars:RegisterCommand("hle_hp", function(_, name)
    local e = byName(name)
    emit("HLEHP", "name=" .. tostring(name) .. " hp=" .. tostring(e and get(e, "GetHealth"))
        .. " alive=" .. tostring(e and get(e, "IsAlive")))
end, "HM-53: an entity's health", 0)

---------------------------------------------------------------------------
-- HM-55: scripted sequences on enemies

-- hle_alias <alias> <class> <x> <y> <z>: the nearest entity of a class to a
-- point gets a short name the other commands take (it is renamed).
Convars:RegisterCommand("hle_alias", function(_, alias, class, x, y, z)
    local p = Vector(tonumber(x), tonumber(y), tonumber(z))
    local best, bd = nil, 1e9
    for _, e in ipairs(Entities:FindAllByClassname(class)) do
        local d = (e:GetAbsOrigin() - p):Length()
        if d < bd then
            best, bd = e, d
        end
    end
    if best == nil then
        emit("HLEERR", "what=alias class=" .. tostring(class))
        return
    end
    emit("HLEALIAS", "alias=" .. alias .. " i=" .. best:GetEntityIndex() .. " name=" .. tostring(best:GetName())
        .. " pos=" .. v3(best:GetAbsOrigin()) .. " ang=" .. v3(best:GetAnglesAsVector()) .. " d=" .. f2(bd)
        .. " model=" .. tostring(get(best, "GetModelName")))
    best:SetEntityName(alias)
end, "HM-55: name the nearest entity of a class", 0)

-- hle_ssall: every scripted_sequence, with its outputs reported (HLESS).
Convars:RegisterCommand("hle_ssall", function()
    local list = Entities:FindAllByClassname("scripted_sequence")
    for _, e in ipairs(list) do
        local i = e:GetEntityIndex()
        local name = tostring(e:GetName())
        emit("HLESSENT", "i=" .. i .. " name=" .. name .. " pos=" .. v3(e:GetAbsOrigin())
            .. " ang=" .. v3(e:GetAnglesAsVector()))
        local scope = e:GetOrCreatePrivateScriptScope()
        for _, out in ipairs({ "OnBeginSequence", "OnEndSequence", "OnCancelSequence", "OnCancelFailedSequence",
            "OnPostIdleEndSequence", "OnScriptEvent01" }) do
            local fname = "HLE_SS_" .. out
            scope[fname] = function(args)
                local a = args and args.activator
                emit("HLESS", "t=" .. f2(Time()) .. " i=" .. i .. " name=" .. name .. " output=" .. out
                    .. " activator=" .. tostring(a and valid(a) and (a:GetClassname() .. "/" .. tostring(a:GetName())
                    .. "/" .. a:GetEntityIndex()) or "-")
                    .. " caller=" .. tostring(args and args.caller and valid(args.caller) and args.caller:GetEntityIndex() or "-"))
            end
            local ok = pcall(function() e:RedirectOutput(out, fname, e) end)
            if not ok then
                emit("HLEERR", "what=sshook i=" .. i .. " output=" .. out)
            end
        end
    end
    emit("HLESSDONE", "n=" .. #list)
end, "HM-55: list scripted sequences and report their outputs", 0)

-- hle_npcs: every zombie and headcrab: place, angles and a few parameters.
Convars:RegisterCommand("hle_npcs", function(...)
    for _, class in ipairs({ "npc_zombie", "npc_headcrab", "npc_headcrab_armored" }) do
        for _, e in ipairs(Entities:FindAllByClassname(class)) do
            local parts = {}
            for _, p in ipairs({ "b_act_busy", "e_act_busy_type", "b_ss_mover_enabled", "b_walking",
                "b_scripted", "b_in_scripted_sequence" }) do
                local ok, v = try(e, "GetGraphParameter", p)
                table.insert(parts, p .. "=" .. (ok and tostring(v) or "ERR"))
            end
            local eyes = pointOn(e, "eyes", 0)
            emit("HLENPC", "t=" .. f2(Time()) .. " i=" .. e:GetEntityIndex() .. " class=" .. class
                .. " name=" .. tostring(e:GetName()) .. " pos=" .. v3(e:GetAbsOrigin())
                .. " ang=" .. v3(e:GetAnglesAsVector())
                .. " eyes=" .. (eyes and v3(eyes - e:GetAbsOrigin()) or "-")
                .. " seq=" .. tostring(get(e, "GetSequence")) .. " " .. table.concat(parts, " "))
        end
    end
    emit("HLENPCDONE", "t=" .. f2(Time()))
end, "HM-55: zombies and headcrabs with their poses", 0)

-- HM-97: hle_cits: every citizen: place, angles, speed, what can be read
-- of its animation (sequence, cycle, a few of the citizens graph's
-- parameters), its model and its children's models.
Convars:RegisterCommand("hle_cits", function()
    local n = 0
    for _, class in ipairs({ "npc_vr_citizen_male", "npc_vr_citizen_female" }) do
        for _, e in ipairs(Entities:FindAllByClassname(class)) do
            n = n + 1
            local parts = {}
            for _, p in ipairs({ "bIsBackgroundCharacter", "bChoreo_Courtyard_Window", "bCarryOneHand",
                "bCarryTwoHand", "bLookAt", "MoveSpeed", "bActionA" }) do
                local ok, v = try(e, "GetGraphParameter", p)
                table.insert(parts, p .. "=" .. (ok and tostring(v) or "ERR"))
            end
            local kids = {}
            for _, c in ipairs(e:GetChildren() or {}) do
                local m = get(c, "GetModelName")
                if m ~= nil and m ~= "" then
                    table.insert(kids, (tostring(m):gsub("^models/characters/citizens/", "")))
                end
            end
            local v = get(e, "GetVelocity")
            emit("HLECIT", "t=" .. f2(Time()) .. " i=" .. e:GetEntityIndex() .. " class=" .. class
                .. " name=" .. tostring(e:GetName()) .. " pos=" .. v3(e:GetAbsOrigin())
                .. " yaw=" .. f2(e:GetAnglesAsVector().y)
                .. " speed=" .. (v and f2(v:Length()) or "-")
                .. " seq=" .. tostring(get(e, "GetSequence")) .. " cycle=" .. tostring(get(e, "GetCycle"))
                .. " act=" .. tostring(get(e, "GetActivity"))
                .. " state=" .. tostring(get(e, "GetNPCState"))
                .. " model=" .. tostring(get(e, "GetModelName")) .. " " .. table.concat(parts, " ")
                .. " kids=" .. table.concat(kids, ","))
        end
    end
    emit("HLECITDONE", "t=" .. f2(Time()) .. " n=" .. n)
end, "HM-97: citizens with what can be read of them", 0)

-- HM-120: hle_furn [name]: every npc_furniture and generic_actor (or those
-- named): place, angles, health, what its sequence and cycle read, its
-- model, its move parent and how far its eyes are from its origin (a body
-- that animates moves them).
Convars:RegisterCommand("hle_furn", function(_, only)
    local n = 0
    for _, class in ipairs({ "npc_furniture", "generic_actor" }) do
        for _, e in ipairs(Entities:FindAllByClassname(class)) do
            if only == nil or only == "" or e:GetName() == only then
                n = n + 1
                local par = get(e, "GetMoveParent")
                local okA, idx = try(e, "ScriptLookupAttachment", "eyes")
                local eye = "-"
                if okA and idx ~= nil and idx > 0 then
                    eye = v3(e:GetAttachmentOrigin(idx) - e:GetAbsOrigin())
                end
                emit("HLEFURN", "t=" .. f2(Time()) .. " i=" .. e:GetEntityIndex() .. " class=" .. class
                    .. " name=" .. tostring(e:GetName()) .. " pos=" .. v3(e:GetAbsOrigin())
                    .. " ang=" .. v3(e:GetAnglesAsVector())
                    .. " hp=" .. tostring(get(e, "GetHealth")) .. " alive=" .. tostring(get(e, "IsAlive"))
                    .. " seq=" .. tostring(get(e, "GetSequence")) .. " cycle=" .. tostring(get(e, "GetCycle"))
                    .. " dur=" .. tostring(get(e, "ActiveSequenceDuration"))
                    .. " parent=" .. (valid(par) and (par:GetClassname() .. "/" .. tostring(par:GetName())) or "-")
                    .. " eye=" .. eye .. " model=" .. tostring(get(e, "GetModelName")))
            end
        end
    end
    emit("HLEFURNDONE", "t=" .. f2(Time()) .. " n=" .. n)
end, "HM-120: npc_furniture and generic_actor with what can be read of them", 0)

-- HM-120: hle_furnseq <name> <how> <sequence>: plays a named sequence on
-- the entities named, by Lua (`how` = set: SetSequence, reset:
-- ResetSequence) or by an input (`how` = SetAnimation and the like).
Convars:RegisterCommand("hle_furnseq", function(_, name, how, seq)
    for _, e in ipairs(Entities:FindAllByName(name or "")) do
        local ok, err
        if how == "set" then
            ok, err = try(e, "SetSequence", seq)
        elseif how == "reset" then
            ok, err = try(e, "ResetSequence", seq)
        elseif how == "cycle" then
            ok, err = try(e, "SetCycle", tonumber(seq) or 0)
        elseif how == "rate" then
            ok, err = try(e, "SetPlaybackRate", tonumber(seq) or 1)
        else
            ok, err = pcall(function() DoEntFireByInstanceHandle(e, how, seq or "", 0, nil, nil) end)
        end
        emit("HLEFURNSEQ", "t=" .. f2(Time()) .. " i=" .. e:GetEntityIndex() .. " how=" .. tostring(how)
            .. " seq=" .. tostring(seq) .. " ok=" .. tostring(ok) .. " err=" .. tostring(err)
            .. " now=" .. tostring(get(e, "GetSequence")))
    end
end, "HM-120: play a sequence on npc_furniture by Lua or an input", 0)

-- HM-120: hle_furnpup <what>: a client's puppets for every npc_furniture
-- and generic_actor, step by step, each step announced before it is done
-- (a step that crashes the game is the last line): `pup` makes a
-- prop_dynamic of its model where it stands, `hide` also hides the entity,
-- `merge` also bone merges the entity onto its puppet. `from` and `to`:
-- only those from to to in this walk (1 is the first).
Convars:RegisterCommand("hle_furnpup", function(_, what, from, to)
    local k = 0
    from, to = tonumber(from) or 1, tonumber(to) or math.huge
    for _, class in ipairs({ "npc_furniture", "generic_actor" }) do
        for _, e in ipairs(Entities:FindAllByClassname(class)) do
            k = k + 1
            if k < from or k > to then
                goto continue
            end
            local tag = e:GetEntityIndex() .. " " .. class .. " " .. tostring(e:GetName()) .. " "
                .. tostring(get(e, "GetModelName"))
            emit("HLEFURNPUP", "step=pup " .. tag)
            local p, a = e:GetAbsOrigin(), e:GetAnglesAsVector()
            local ok, pup = pcall(SpawnEntityFromTableSynchronous, "prop_dynamic", {
                model = e:GetModelName(),
                origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
                angles = string.format("%.3f %.3f %.3f", a.x, a.y, a.z),
                solid = "2",
                DefaultAnim = tostring(get(e, "GetSequence") or ""),
            })
            emit("HLEFURNPUP", "step=pupdone ok=" .. tostring(ok and valid(pup)) .. " " .. tag)
            if ok and valid(pup) and (what == "hide" or what == "merge") then
                pcall(function() e:SetRenderAlpha(0) end)
            end
            if ok and valid(pup) and what == "merge" then
                emit("HLEFURNPUP", "step=merge " .. tag)
                local okM = pcall(function() e:FollowEntity(pup, true) end)
                emit("HLEFURNPUP", "step=mergedone ok=" .. tostring(okM) .. " " .. tag)
            end
            ::continue::
        end
    end
    emit("HLEFURNPUPDONE", "what=" .. tostring(what))
end, "HM-120: puppets for npc_furniture, step by step", 0)

-- HM-120: hle_furnpup2 <name> <tag> [key value ...]: a puppet as the
-- addon makes one (a prop_dynamic of the named entity's model where it
-- stands, named hle_pup_<tag>; `_class X` for another class) with the key
-- values given; hle_pupthere
-- <tag> says whether it is still there.
Convars:RegisterCommand("hle_furnpup2", function(_, name, tag, ...)
    local e = Entities:FindByName(nil, name or "")
    if not valid(e) then
        emit("HLEFURNPUP2", "tag=" .. tostring(tag) .. " none")
        return
    end
    local p, a = e:GetAbsOrigin(), e:GetAnglesAsVector()
    local kv = {
        targetname = "hle_pup_" .. tostring(tag),
        model = e:GetModelName(),
        origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
        angles = string.format("%.3f %.3f %.3f", a.x, a.y, a.z),
    }
    local args = { ... }
    for i = 1, #args - 1, 2 do
        kv[args[i]] = args[i + 1]
    end
    local class = kv._class or "prop_dynamic" -- `_class X`: another class
    kv._class = nil
    local ok, pup = pcall(SpawnEntityFromTableSynchronous, class, kv)
    emit("HLEFURNPUP2", "tag=" .. tostring(tag) .. " ok=" .. tostring(ok and valid(pup))
        .. " seq=" .. tostring(ok and valid(pup) and get(pup, "GetSequence")) .. " src=" .. tostring(get(e, "GetSequence")))
end, "HM-120: one puppet with chosen key values", 0)

Convars:RegisterCommand("hle_pupthere", function(_, tag)
    local pup = Entities:FindByName(nil, "hle_pup_" .. tostring(tag))
    emit("HLEPUPTHERE", "tag=" .. tostring(tag) .. " there=" .. tostring(valid(pup))
        .. (valid(pup) and (" seq=" .. tostring(get(pup, "GetSequence"))) or ""))
end, "HM-120: whether a puppet hle_furnpup2 made is there", 0)

---------------------------------------------------------------------------
-- The frame think

local frames = { n = 0, since = 0 }

thisEntity:SetContextThink("hle_think", function()
    local now = Time()
    frames.n = frames.n + 1
    watchTick(now)
    local ok, err = pcall(mirrorTick, now)
    if not ok then
        emit("HLEERR", "what=mirror err=" .. tostring(err))
        mirrors = {}
    end
    ok, err = pcall(steerTick, now)
    if not ok then
        emit("HLEERR", "what=steer err=" .. tostring(err))
        steers = {}
    end
    return 0
end, 0)

Convars:RegisterCommand("hle_rate", function()
    emit("HLERATE", "t=" .. f2(Time()) .. " frames=" .. frames.n .. " ft=" .. tostring(FrameTime()))
end, "HM-27: think count", 0)

---------------------------------------------------------------------------
-- HM-56: thrown objects against enemies and puppets

-- hle_mass <ent>: its mass, model, box and speed.
Convars:RegisterCommand("hle_mass", function(_, name)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=mass name=" .. tostring(name))
        return
    end
    emit("HLEMASS", "name=" .. name .. " mass=" .. tostring(get(e, "GetMass"))
        .. " model=" .. tostring(get(e, "GetModelName"))
        .. " mins=" .. v3(get(e, "GetBoundingMins")) .. " maxs=" .. v3(get(e, "GetBoundingMaxs"))
        .. " vel=" .. v3(get(e, "GetVelocity")) .. " hp=" .. tostring(get(e, "GetHealth")))
end, "HM-56: an entity's mass and box", 0)

-- hle_track <prop> <target> <secs>: each frame until secs pass, the prop's
-- speed; reports a sharp slow-down (HLEIMPACT) with how far the prop's
-- centre is from the target's, and what a swept box of the prop
-- (TraceHull, MASK_SHOT) met between its last place and this one
-- (HLESWEEP). (A TraceCollideable against the target said hit at any
-- distance, and with the target removed it closed the game: s42.)
local tracks = {}

Convars:RegisterCommand("hle_track", function(_, name, target, secs)
    local e, t = byName(name), byName(target)
    if e == nil or t == nil then
        emit("HLEERR", "what=track")
        return
    end
    tracks[name] = { e = e, t = t, tname = target, untilT = Time() + (tonumber(secs) or 3),
        last = e:GetCenter(), lastT = Time(), sp = 0, peak = 0, said = 0, hp = get(t, "GetHealth") }
    emit("HLETRACK", "name=" .. name .. " target=" .. target .. " hp=" .. tostring(get(t, "GetHealth")))
end, "HM-56: follow a thrown prop", 0)

local function trackTick(now)
    for name, k in pairs(tracks) do
        if not valid(k.e) or now > k.untilT then
            emit("HLETRACKEND", "name=" .. name .. " gone=" .. tostring(not valid(k.e))
                .. " peak=" .. f2(k.peak) .. " at=" .. (valid(k.e) and v3(k.e:GetCenter()) or "-")
                .. " hp=" .. tostring(valid(k.t) and get(k.t, "GetHealth") or "gone"))
            tracks[name] = nil
        elseif now > k.lastT then
            -- A physics prop's GetVelocity reads 0 (s42): speed from places.
            local c = k.e:GetCenter()
            local vel = (c - k.last) * (1 / (now - k.lastT))
            local sp0, sp = k.sp, vel:Length()
            local vel0 = k.vel or vel
            k.peak = math.max(k.peak, sp)
            local tc = valid(k.t) and k.t:GetCenter() or c
            local mins = get(k.e, "GetBoundingMins") or Vector(-4, -4, -4)
            local maxs = get(k.e, "GetBoundingMaxs") or Vector(4, 4, 4)
            local half = (maxs - mins) * 0.25
            -- Ahead along the way it goes: as far as the next frame takes it
            -- and a little more (it stops short of what it hits).
            local step = c - k.last
            local ahead = step:Length() > 0.5 and (c + step * 2 + step:Normalized() * 8) or (c + Vector(0, 0, 1))
            local hull = { startpos = c, endpos = ahead, min = half * -1, max = half, mask = 1174421507, ignore = k.e }
            local okH = pcall(TraceHull, hull)
            local hullHit = okH and hull.hit and hull.enthit == k.t
            if k.said < 12 and (hullHit or (sp0 > 100 and sp < sp0 * 0.67)) then
                k.said = k.said + 1
                emit("HLESWEEP", "t=" .. f2(now) .. " name=" .. name .. " sp0=" .. f2(sp0) .. " sp=" .. f2(sp)
                    .. " v0=" .. v3(vel0) .. " v=" .. v3(vel) .. " dv=" .. f2((vel - vel0):Length())
                    .. " d=" .. f2((c - tc):Length())
                    .. " hull=" .. tostring(okH) .. "/" .. (okH and traceText(hull) or "-")
                    .. " hp=" .. tostring(valid(k.t) and get(k.t, "GetHealth") or "gone"))
            end
            local hp = valid(k.t) and get(k.t, "GetHealth") or nil
            if hp ~= k.hp then
                emit("HLEHPCHG", "t=" .. f2(now) .. " name=" .. name .. " target=" .. k.tname
                    .. " from=" .. tostring(k.hp) .. " to=" .. tostring(hp) .. " sp0=" .. f2(sp0))
                k.hp = hp
            end
            k.last, k.lastT, k.sp, k.vel = c, now, sp, vel
        end
    end
end

-- hle_slide <ent> <dx> <dy> <dz> <frames>: moves an entity a step a frame by
-- SetAbsOrigin (as a client moves its puppet), in all by (dx, dy, dz).
local slides = {}

Convars:RegisterCommand("hle_slide", function(_, name, dx, dy, dz, n)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=slide name=" .. tostring(name))
        return
    end
    n = tonumber(n) or 30
    slides[name] = { e = e, left = n, step = Vector(tonumber(dx) or 0, tonumber(dy) or 0, tonumber(dz) or 0) * (1 / n) }
end, "HM-56: move an entity by setting its place each frame", 0)

local function slideTick()
    for name, s in pairs(slides) do
        if not valid(s.e) or s.left <= 0 then
            slides[name] = nil
            emit("HLESLID", "name=" .. name .. " at=" .. (valid(s.e) and v3(s.e:GetAbsOrigin()) or "gone"))
        else
            s.e:SetAbsOrigin(s.e:GetAbsOrigin() + s.step)
            s.left = s.left - 1
        end
    end
end

-- hle_where <ent> ...: one line of places, to see what moved.
Convars:RegisterCommand("hle_where", function(_, ...)
    local parts = {}
    for _, name in ipairs({ ... }) do
        local e = byName(name)
        table.insert(parts, name .. "=" .. (e and v3(e:GetAbsOrigin()) or "none"))
    end
    emit("HLEWHERE", "t=" .. f2(Time()) .. " " .. table.concat(parts, " "))
end, "HM-56: where entities are", 0)

-- hle_flex <ent> <controller> [weight]: a flex controller's index and weight
-- (HM-65: the zombie's head is shrunk under its headcrab by a morph); with
-- a weight, sets it first.
Convars:RegisterCommand("hle_flex", function(_, name, ctrl, weight)
    local e = byName(name)
    if e == nil or ctrl == nil then
        emit("HLEERR", "what=flex name=" .. tostring(name))
        return
    end
    local okI, idx = pcall(function() return e:FindFlexController(ctrl) end)
    local set = "-"
    if weight ~= nil and okI and idx ~= nil then
        local okS, err = pcall(function() e:SetFlexWeight(idx, tonumber(weight)) end)
        set = okS and tostring(weight) or ("err:" .. tostring(err))
    end
    local okW, w = false, nil
    if okI and idx ~= nil then
        okW, w = pcall(function() return e:GetFlexWeight(idx) end)
    end
    emit("HLEFLEX", "name=" .. name .. " class=" .. tostring(get(e, "GetClassname")) .. " ctrl=" .. ctrl
        .. " idx=" .. (okI and tostring(idx) or ("err:" .. tostring(idx)))
        .. " set=" .. set
        .. " w=" .. (okW and tostring(w) or ("err:" .. tostring(w))))
end, "HM-65: a flex controller's weight", 0)

-- hle_hash <ent> <value>: SetMaterialGroupHash(value) and what reads back
-- (HM-65: hashes above 2^31 read back negative).
Convars:RegisterCommand("hle_hash", function(_, name, value)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=hash name=" .. tostring(name))
        return
    end
    local before = get(e, "GetMaterialGroupHash")
    local ok, err = pcall(function() e:SetMaterialGroupHash(tonumber(value)) end)
    emit("HLEHASH", "name=" .. name .. " value=" .. tostring(value) .. " before=" .. tostring(before)
        .. " ok=" .. tostring(ok) .. " err=" .. tostring(err) .. " after=" .. tostring(get(e, "GetMaterialGroupHash")))
end, "HM-65: set and read back a material group hash", 0)

-- hle_nades <secs>: HM-113. Every 0.1 s until secs pass, one HLENADE line
-- per entity whose class or name holds "grenade" (an enemy's carried frag
-- and its handle, a thrown one): index, class, name, move parent, place,
-- health, whether it moves by itself; HLENADENEW and HLENADEGONE when one
-- appears or goes. (Watches only; it changes nothing.)
local nades = { untilT = 0, last = {}, nextT = 0, base = {} }
local function nadeList()
    local out = {}
    local e = Entities:First()
    while e ~= nil do
        local okC, class = pcall(function() return e:GetClassname() end)
        local okN, name = pcall(function() return e:GetName() end)
        class = okC and class or "?"
        name = okN and name or ""
        if string.find(class, "grenade", 1, true) or string.find(name, "grenade", 1, true) then
            out[e] = true
        elseif nades.all and not nades.base[e] then
            out[e] = true -- `all`: anything made since the watch began
        end
        e = Entities:Next(e)
    end
    return out
end
local function nadeText(e)
    local okP, par = pcall(function() return e:GetMoveParent() end)
    local pName = "-"
    if okP and valid(par) then
        pName = tostring(par:GetClassname()) .. "/" .. tostring(par:GetName())
    end
    local okO, owner = pcall(function() return e:GetOwner() end)
    local oName = "-"
    if okO and valid(owner) then
        oName = tostring(owner:GetClassname()) .. "/" .. tostring(owner:GetName())
    end
    return "t=" .. f2(Time()) .. " i=" .. e:GetEntityIndex() .. " class=" .. tostring(e:GetClassname())
        .. " name=" .. tostring(e:GetName()) .. " parent=" .. pName .. " owner=" .. oName
        .. " pos=" .. v3(e:GetAbsOrigin()) .. " hp=" .. tostring(get(e, "GetHealth"))
        .. " model=" .. tostring(get(e, "GetModelName"))
end
local function nadeTick(now)
    if now >= nades.untilT or now < nades.nextT then
        return
    end
    nades.nextT = now + 0.1
    local cur = nadeList()
    for e in pairs(cur) do
        if not nades.last[e] then
            emit("HLENADENEW", nadeText(e))
        end
    end
    for e in pairs(nades.last) do
        if not cur[e] then
            emit("HLENADEGONE", "t=" .. f2(now) .. " valid=" .. tostring(valid(e)))
        end
    end
    for e in pairs(cur) do
        if valid(e) then
            local okP, par = pcall(function() return e:GetMoveParent() end)
            if not (okP and valid(par)) then
                emit("HLENADE", nadeText(e))
            end
        end
    end
    nades.last = cur
end
Convars:RegisterCommand("hle_nades", function(_, secs, all)
    nades.untilT = Time() + (tonumber(secs) or 10)
    nades.nextT = 0
    nades.all = all == "all"
    nades.base = {}
    if nades.all then
        local e = Entities:First()
        while e ~= nil do
            nades.base[e] = true
            e = Entities:Next(e)
        end
    end
    nades.last = nadeList()
    for e in pairs(nades.last) do
        emit("HLENADENEW", nadeText(e))
    end
end, "HM-113: watch grenades (carried and thrown) for secs", 0)

thisEntity:SetContextThink("hle_think56", function()
    local now = Time()
    pcall(nadeTick, now)
    local ok, err = pcall(trackTick, now)
    if not ok then
        emit("HLEERR", "what=track err=" .. tostring(err))
        tracks = {}
    end
    ok, err = pcall(slideTick)
    if not ok then
        emit("HLEERR", "what=slide err=" .. tostring(err))
        slides = {}
    end
    return 0
end, 0)

---------------------------------------------------------------------------
-- Stand-ins (HM-297, P-8): an awake NPC kept on a moving point, as the
-- host would keep one on a client's avatar, so the host's enemies can treat
-- it as that player. Everything is in one table (Lua's locals limit).
--
-- hle_standin <name> <hp> [nosolid]: makes an NPC (spawned beforehand) a
--   stand-in: health padded to hp and put back after every hit (HLESINHIT
--   with the amount, the hp before, the attacker its OnDamaged output named
--   and any entity_hurt event that names it); nosolid 1 fires
--   DisableCollision at it.
-- hle_sinneutral <name> <target...>: one ai_relationship per target (a class
--   or a name, or "player") that makes the stand-in neutral to it
--   (disposition 4, rank 99). Never SetRelationship (s14 to s17).
-- hle_sinrel <subject> <target> <disposition> [rank]: one ai_relationship
--   (1 hate, 2 fear, 3 like, 4 neutral), applied at once.
-- hle_sinpath <name> <speed> <x y z> [<x y z> ...]: every tick, sets the
--   stand-in's place along the points, there and back at speed units a
--   second (0: held at the first point). Before each move it measures how
--   far the stand-in moved on its own since the last one (drift).
-- hle_sinwatch <hz> <standin> [enemy ...]: HLESIN lines at hz (30: every
--   tick): the stand-in's place, health, drift and its own goal and graph
--   (hle_singraph), and per enemy (HLESINE) its distance to the stand-in,
--   the graph parameters of hle_watchgraph, its nav goal and how far the
--   goal is from the stand-in, its health. No names: stop.

local SIN = { list = {}, watch = { hz = 0, names = {}, last = -1 }, graph = {}, hooked = false, nrel = 0 }

local function sinHurt(data)
    for _, s in pairs(SIN.list) do
        if valid(s.e) then
            local idx = s.e:GetEntityIndex()
            for _, v in pairs(data or {}) do
                if v == idx then
                    emit("HLESINEV", "t=" .. f2(Time()) .. " name=" .. s.name .. " " .. eventText(data))
                    break
                end
            end
        end
    end
end

Convars:RegisterCommand("hle_standin", function(_, name, hp, nosolid)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=standin name=" .. tostring(name))
        return
    end
    hp = tonumber(hp) or 100000
    local s = { e = e, name = name, hp = hp, hits = 0, taken = 0, lastAct = "-", lastT = -1 }
    pcall(function() e:SetMaxHealth(hp) end)
    pcall(function() e:SetHealth(hp) end)
    local scope = e:GetOrCreatePrivateScriptScope()
    for _, out in ipairs({ "OnDamaged", "OnHalfHealth", "OnDeath", "OnFoundEnemy", "OnLostEnemy" }) do
        local fname = "HLESIN_" .. out
        scope[fname] = function(args)
            local act = args and args.activator
            local an = valid(act) and (act:GetClassname() .. ":" .. tostring(act:GetName())) or "-"
            if out == "OnDamaged" then
                s.lastAct, s.lastT = an, Time()
            else
                emit("HLESINOUT", "t=" .. f2(Time()) .. " name=" .. name .. " output=" .. out .. " activator=" .. an)
            end
        end
        pcall(function() e:RedirectOutput(out, fname, e) end)
    end
    if nosolid == "1" then
        local ok = pcall(DoEntFireByInstanceHandle, e, "DisableCollision", "", 0, nil, nil)
        emit("HLESINSOLID", "name=" .. name .. " fired=" .. tostring(ok))
    end
    if not SIN.hooked then
        SIN.hooked = true
        for _, ev in ipairs({ "entity_hurt", "npc_hurt", "entity_killed" }) do
            pcall(ListenToGameEvent, ev, function(data) sinHurt(data) end, nil)
        end
    end
    SIN.list[name] = s
    emit("HLESIN0", "name=" .. name .. " class=" .. e:GetClassname() .. " hp=" .. tostring(get(e, "GetHealth"))
        .. "/" .. tostring(get(e, "GetMaxHealth")))
end, "HM-297: make an NPC a stand-in (padded health, hits reported)", 0)

local function sinRel(subject, target, disp, rank)
    SIN.nrel = SIN.nrel + 1
    local rn = "hle_sinrel" .. SIN.nrel
    local ok, r = pcall(SpawnEntityFromTableSynchronous, "ai_relationship", {
        targetname = rn, subject = subject, target = target, disposition = tostring(disp),
        rank = tostring(rank or 99), StartActive = "1", Reciprocal = "0" })
    local fired = ok and valid(r) and pcall(DoEntFireByInstanceHandle, r, "ApplyRelationship", "", 0, nil, nil)
    emit("HLESINREL", "subject=" .. subject .. " target=" .. target .. " disp=" .. tostring(disp)
        .. " ok=" .. tostring(ok and valid(r)) .. " applied=" .. tostring(fired))
end

Convars:RegisterCommand("hle_sinneutral", function(_, name, ...)
    for _, t in ipairs({ ... }) do
        sinRel(name, t, 4, 99)
    end
end, "HM-297: make a stand-in neutral to classes or names", 0)

Convars:RegisterCommand("hle_sinrel", function(_, subject, target, disp, rank)
    sinRel(subject, target, tonumber(disp) or 4, tonumber(rank) or 99)
end, "HM-297: one ai_relationship, applied", 0)

-- hle_relhook <name>: HM-320: does the game call a script hook named
-- Input<input> in an entity's scope when the entity gets that input? Sets
-- InputApplyRelationship and InputRevertRelationship on every entity of
-- that name (each prints HLERELHOOK and lets the input through).
Convars:RegisterCommand("hle_relhook", function(_, name)
    local n = 0
    for _, e in ipairs(Entities:FindAllByName(name or "") or {}) do
        local scope = e:GetOrCreatePrivateScriptScope()
        for _, inp in ipairs({ "ApplyRelationship", "RevertRelationship" }) do
            scope["Input" .. inp] = function()
                emit("HLERELHOOK", "t=" .. f2(Time()) .. " name=" .. tostring(name) .. " i=" .. e:GetEntityIndex()
                    .. " input=" .. inp)
                return true
            end
        end
        n = n + 1
    end
    emit("HLERELHOOKSET", "name=" .. tostring(name) .. " n=" .. n)
end, "HM-320: report an entity's relationship inputs through script hooks", 0)

Convars:RegisterCommand("hle_sinpath", function(_, name, speed, ...)
    local s = SIN.list[name]
    if s == nil then
        emit("HLEERR", "what=sinpath name=" .. tostring(name))
        return
    end
    local a, pts = { ... }, {}
    for i = 1, #a - 2, 3 do
        table.insert(pts, Vector(tonumber(a[i]), tonumber(a[i + 1]), tonumber(a[i + 2])))
    end
    if #pts == 0 then
        s.path = nil
        emit("HLESINPATH", "name=" .. name .. " off=1")
        return
    end
    s.path = { pts = pts, speed = tonumber(speed) or 0, seg = 1, dir = 1, at = pts[1], lastT = Time() }
    s.set, s.drift, s.dmax = nil, 0, 0
    emit("HLESINPATH", "name=" .. name .. " n=" .. #pts .. " speed=" .. tostring(s.path.speed))
end, "HM-297: keep a stand-in on a moving point", 0)

Convars:RegisterCommand("hle_singraph", function(_, ...)
    SIN.graph = { ... }
end, "HM-297: graph parameters of the stand-in in HLESIN lines", 0)

Convars:RegisterCommand("hle_sinwatch", function(_, hz, standin, ...)
    SIN.watch = { hz = tonumber(hz) or 0, sname = standin, names = { ... }, last = -1 }
    emit("HLESINWATCH", "hz=" .. tostring(SIN.watch.hz) .. " standin=" .. tostring(standin) .. " n=" .. #SIN.watch.names)
end, "HM-297: print a stand-in and the enemies around it", 0)

local function graphText(e, names)
    local g = {}
    for _, p in ipairs(names) do
        local v = get(e, "GetGraphParameter", p)
        if type(v) == "number" then
            v = f2(v)
        end
        table.insert(g, p .. "=" .. tostring(v))
    end
    return table.concat(g, " ")
end

local function sinPathTick(s, now)
    local p = s.path
    local dt = now - p.lastT
    p.lastT = now
    if s.set ~= nil then
        local d = (s.e:GetAbsOrigin() - s.set):Length()
        s.drift = math.max(s.drift, d)
        s.dmax = math.max(s.dmax, d)
    end
    if p.speed > 0 and #p.pts > 1 then
        local left = p.speed * dt
        while left > 0 do
            local nextI = p.seg + p.dir
            if nextI < 1 or nextI > #p.pts then
                p.dir = -p.dir
                nextI = p.seg + p.dir
            end
            local to = p.pts[nextI]
            local d = (to - p.at):Length()
            if d <= left then
                p.at, p.seg, left = to, nextI, left - d
            else
                p.at = p.at + (to - p.at):Normalized() * left
                left = 0
            end
        end
    end
    s.e:SetAbsOrigin(p.at)
    s.set = p.at
end

local function sinHitTick(s, now)
    local hp = get(s.e, "GetHealth")
    if hp ~= nil and hp < s.hp then
        s.hits = s.hits + 1
        s.taken = s.taken + (s.hp - hp)
        emit("HLESINHIT", "t=" .. f2(now) .. " name=" .. s.name .. " amount=" .. tostring(s.hp - hp)
            .. " hp=" .. tostring(hp) .. " by=" .. s.lastAct .. " byT=" .. f2(s.lastT)
            .. " hits=" .. s.hits .. " taken=" .. tostring(s.taken))
        pcall(function() s.e:SetHealth(s.hp) end)
    end
end

local function sinWatchTick(now)
    local w = SIN.watch
    if w.hz <= 0 or w.sname == nil or now - w.last < 1 / w.hz - 0.001 then
        return
    end
    w.last = now
    local s = SIN.list[w.sname]
    local se = s and s.e or byName(w.sname)
    if not valid(se) then
        emit("HLESIN", "t=" .. f2(now) .. " name=" .. tostring(w.sname) .. " gone=1")
        return
    end
    local sp = se:GetAbsOrigin()
    local sg = get(se, "NpcNavGoalActive")
    emit("HLESIN", "t=" .. f2(now) .. " name=" .. w.sname .. " pos=" .. v3(sp)
        .. " hp=" .. tostring(get(se, "GetHealth")) .. " alive=" .. tostring(get(se, "IsAlive"))
        .. " drift=" .. f2(s and s.drift or 0) .. " goal=" .. tostring(sg)
        .. (sg and (" goalpos=" .. v3(get(se, "NpcNavGetGoalPosition"))) or "")
        .. (#SIN.graph > 0 and (" " .. graphText(se, SIN.graph)) or ""))
    if s then
        s.drift = 0
    end
    for _, n in ipairs(w.names) do
        local e = byName(n)
        if e == nil then
            emit("HLESINE", "t=" .. f2(now) .. " name=" .. n .. " gone=1")
        else
            local ep = e:GetAbsOrigin()
            local ga = get(e, "NpcNavGoalActive")
            local gp = ga and get(e, "NpcNavGetGoalPosition") or nil
            local d2 = (ep - sp)
            -- A line of sight from its middle, raised, to the stand-in's
            -- middle: los=1 when nothing but the stand-in is in the way.
            local tr = { startpos = e:GetCenter() + Vector(0, 0, 16), endpos = se:GetCenter(),
                mask = 33570827, ignore = e }
            local okT = pcall(TraceLine, tr)
            local los = okT and ((not tr.hit) or tr.enthit == se) and "1"
                or (okT and ("0@" .. v3(tr.pos) .. ":" .. tostring(tr.enthit and tr.enthit:GetClassname())) or "?")
            emit("HLESINE", "t=" .. f2(now) .. " name=" .. n .. " d=" .. f2(d2:Length()) .. " los=" .. los
                .. " pos=" .. v3(ep) .. " yaw=" .. f2((get(e, "GetAnglesAsVector") or Vector(0, 0, 0)).y)
                .. " hp=" .. tostring(get(e, "GetHealth")) .. " goal=" .. tostring(ga)
                .. (gp and (" goalpos=" .. v3(gp) .. " goal2sin=" .. f2((gp - sp):Length())) or "")
                .. (#watch.graph > 0 and (" " .. graphText(e, watch.graph)) or ""))
        end
    end
end

-- hle_sinsum <name>: the hits so far.
Convars:RegisterCommand("hle_sinsum", function(_, name)
    local s = SIN.list[name]
    if s == nil then
        emit("HLEERR", "what=sinsum name=" .. tostring(name))
        return
    end
    emit("HLESINSUM", "t=" .. f2(Time()) .. " name=" .. name .. " hits=" .. s.hits .. " taken=" .. tostring(s.taken)
        .. " dmax=" .. f2(s.dmax or 0) .. " alive=" .. tostring(valid(s.e) and get(s.e, "IsAlive")))
end, "HM-297: a stand-in's hits so far", 0)

-- hle_sinrenudge <enemy> <schedule> [delay]: HM-298. Every time the enemy
--   fires OnLostEnemy (a headcrab does on each leap), StartSchedule is fired
--   at the aiscripted_schedule <schedule> delay seconds later (default 1),
--   which can set its enemy back to the stand-in (schedule 3). HLESINNUDGE
--   lines for each lost enemy and found enemy.
Convars:RegisterCommand("hle_sinrenudge", function(_, name, sched, delay)
    local e, sc = byName(name), byName(sched)
    if e == nil or sc == nil then
        emit("HLEERR", "what=sinrenudge name=" .. tostring(name) .. " sched=" .. tostring(sched))
        return
    end
    delay = tonumber(delay) or 1
    local scope = e:GetOrCreatePrivateScriptScope()
    scope.HLESIN_Lost = function()
        local ok = valid(sc) and pcall(DoEntFireByInstanceHandle, sc, "StartSchedule", "", delay, nil, nil)
        emit("HLESINNUDGE", "t=" .. f2(Time()) .. " name=" .. name .. " lost=1 fired=" .. tostring(ok))
    end
    scope.HLESIN_Found = function()
        emit("HLESINNUDGE", "t=" .. f2(Time()) .. " name=" .. name .. " found=1")
    end
    local ok1 = pcall(function() e:RedirectOutput("OnLostEnemy", "HLESIN_Lost", e) end)
    local ok2 = pcall(function() e:RedirectOutput("OnFoundEnemy", "HLESIN_Found", e) end)
    emit("HLESINNUDGE", "name=" .. name .. " sched=" .. sched .. " delay=" .. f2(delay)
        .. " hooked=" .. tostring(ok1 and ok2))
end, "HM-298: set an enemy's enemy again after each OnLostEnemy", 0)

-- hle_sinpick <hz> <standin,standin,...> <enemy...>: HM-301. Two or more
--   stand-ins at once. HLESINPICK per enemy at hz: its place and health, per
--   stand-in its distance (d_<name>) and a line of sight (los_<name>, as
--   hle_sinwatch's), and the stand-in its nav goal is nearest (goalnear,
--   goal2: how far): the one it is walking to. HLESINPL with the host's
--   player's place (does a stand-in push it?). No enemies: stop.
-- hle_sintrace <x y z> <x y z>: HM-301. Traces between two points with the
--   shot, sight and player-solid masks; HLESINTRACE with what each hit (does
--   a stand-in stop a shot, a look or a player?).
SIN.pick = { hz = 0, last = -1, sins = {}, names = {} }

Convars:RegisterCommand("hle_sinpick", function(_, hz, sins, ...)
    SIN.pick = { hz = tonumber(hz) or 0, last = -1, sins = {}, names = { ... } }
    for n in string.gmatch(tostring(sins or ""), "[^,]+") do
        table.insert(SIN.pick.sins, n)
    end
    emit("HLESINPICKON", "hz=" .. tostring(SIN.pick.hz) .. " sins=" .. #SIN.pick.sins .. " n=" .. #SIN.pick.names)
end, "HM-301: which of several stand-ins each enemy goes for", 0)

SIN.pickTick = function(now)
    local w = SIN.pick
    if w.hz <= 0 or #w.names == 0 or now - w.last < 1 / w.hz - 0.001 then
        return
    end
    w.last = now
    local pl = player()
    if pl ~= nil then
        emit("HLESINPL", "t=" .. f2(now) .. " pos=" .. v3(pl:GetAbsOrigin()))
    end
    for _, n in ipairs(w.names) do
        local e = byName(n)
        if e == nil then
            emit("HLESINPICK", "t=" .. f2(now) .. " name=" .. n .. " gone=1")
        else
            local ep = e:GetAbsOrigin()
            local gp = get(e, "NpcNavGoalActive") and get(e, "NpcNavGetGoalPosition") or nil
            local parts, best, bestD = {}, "-", nil
            for _, sn in ipairs(w.sins) do
                local se = byName(sn)
                if se ~= nil then
                    local tr = { startpos = e:GetCenter() + Vector(0, 0, 16), endpos = se:GetCenter(),
                        mask = 33570827, ignore = e }
                    local okT = pcall(TraceLine, tr)
                    local los = okT and ((not tr.hit) or tr.enthit == se) and "1" or "0"
                    table.insert(parts, "d_" .. sn .. "=" .. f2((ep - se:GetAbsOrigin()):Length()) .. " los_" .. sn .. "=" .. los)
                    if gp ~= nil then
                        local gd = (gp - se:GetAbsOrigin()):Length()
                        if bestD == nil or gd < bestD then
                            best, bestD = sn, gd
                        end
                    end
                end
            end
            emit("HLESINPICK", "t=" .. f2(now) .. " name=" .. n .. " pos=" .. v3(ep) .. " hp=" .. tostring(get(e, "GetHealth"))
                .. " " .. table.concat(parts, " ") .. " goalnear=" .. best .. " goal2=" .. (bestD and f2(bestD) or "-")
                .. ((watch.graph and #watch.graph > 0) and (" " .. graphText(e, watch.graph)) or ""))
        end
    end
end

Convars:RegisterCommand("hle_sintrace", function(_, ax, ay, az, bx, by, bz)
    local a = Vector(tonumber(ax) or 0, tonumber(ay) or 0, tonumber(az) or 0)
    local b = Vector(tonumber(bx) or 0, tonumber(by) or 0, tonumber(bz) or 0)
    for _, m in ipairs({ { "shot", 1174421507 }, { "sight", 33570827 }, { "playersolid", 33636363 } }) do
        local tr = { startpos = a, endpos = b, mask = m[2] }
        local ok = pcall(TraceLine, tr)
        local hit = tr.enthit
        emit("HLESINTRACE", "mask=" .. m[1] .. " ok=" .. tostring(ok) .. " hit=" .. tostring(tr.hit)
            .. " frac=" .. f2(tr.fraction or -1) .. " pos=" .. (tr.pos and v3(tr.pos) or "-")
            .. " ent=" .. (valid(hit) and (hit:GetClassname() .. ":" .. tostring(hit:GetName())) or "-"))
    end
end, "HM-301: does a stand-in stop a trace", 0)

thisEntity:SetContextThink("hle_think297", function()
    local now = Time()
    for name, s in pairs(SIN.list) do
        if not valid(s.e) then
            emit("HLESINGONE", "t=" .. f2(now) .. " name=" .. name .. " hits=" .. s.hits)
            SIN.list[name] = nil
        else
            local ok, err = pcall(sinHitTick, s, now)
            if ok and s.path then
                ok, err = pcall(sinPathTick, s, now)
            end
            if not ok then
                emit("HLEERR", "what=sin name=" .. name .. " err=" .. tostring(err))
                s.path = nil
            end
        end
    end
    local ok, err = pcall(sinWatchTick, now)
    if not ok then
        emit("HLEERR", "what=sinwatch err=" .. tostring(err))
        SIN.watch.hz = 0
    end
    ok, err = pcall(SIN.pickTick, now)
    if not ok then
        emit("HLEERR", "what=sinpick err=" .. tostring(err))
        SIN.pick.hz = 0
    end
    return 0
end, 0)

-- HM-329: hle_sched <npc> <goal> <schedule> <forcestate> <interruptability>
-- [secs]: one aiscripted_schedule on a named NPC (schedule 1 walk to the
-- goal entity, 2 run, 3 set the goal entity as its enemy; forcestate 3
-- combat), removed after secs (default 1). Does one wake an NPC out of the
-- host's player's view for good?
Convars:RegisterCommand("hle_sched", function(_, name, goal, schedule, forcestate, interrupt, secs)
    local e = byName(name)
    if e == nil then
        emit("HLEERR", "what=sched name=" .. tostring(name))
        return
    end
    local p = e:GetAbsOrigin()
    local ok, s = pcall(SpawnEntityFromTableSynchronous, "aiscripted_schedule", {
        targetname = "hle_sched_" .. name,
        origin = string.format("%.3f %.3f %.3f", p.x, p.y, p.z),
        m_iszEntity = name,
        goalent = tostring(goal),
        schedule = tostring(schedule or "3"),
        forcestate = tostring(forcestate or "3"),
        interruptability = tostring(interrupt or "0"),
    })
    if not ok or not valid(s) then
        emit("HLEERR", "what=sched spawn name=" .. name)
        return
    end
    DoEntFireByInstanceHandle(s, "StartSchedule", "", 0, nil, nil)
    s:SetContextThink("hle_sched_end", function()
        UTIL_Remove(s)
        return nil
    end, tonumber(secs) or 1)
    emit("HLESCHED", "t=" .. f2(Time()) .. " name=" .. name .. " goal=" .. tostring(goal)
        .. " schedule=" .. tostring(schedule) .. " forcestate=" .. tostring(forcestate))
end, "HM-329: one scripted schedule on an NPC, removed after a while", 0)

---------------------------------------------------------------------------
-- HM-335 (P-8 m3): what the host's own game takes from an enemy for a
-- shot a script can make.
--
-- hle_globals [filter]: the global functions (CreateDamageInfo, TraceLine
--   and the like), filtered by name.
-- hle_dimethods: the functions of a damage info handle.
-- hle_hit <ent> <what> <dz> <amount> <dtype> <attacker> <side> <push>
--   [Method value ...]: TakeDamage at a point on ent (an attachment,
--   center or origin, raised dz), from attacker (player, world, self, none
--   or a name), the shot coming from side (front, back, left, right, top)
--   of the entity, force push times the amount along the shot. Each
--   Method value pair is called on the damage info first (a number, or
--   x,y,z for a vector). HLEHIT: health before and after.
do
    local function argOf(text)
        local x, y, z = string.match(tostring(text), "^(-?[%d.]+),(-?[%d.]+),(-?[%d.]+)$")
        if x ~= nil then
            return Vector(tonumber(x), tonumber(y), tonumber(z))
        end
        return tonumber(text) or text
    end

    Convars:RegisterCommand("hle_globals", function(_, filter)
        local names = {}
        for k, v in pairs(_G) do
            if type(v) == "function" and type(k) == "string"
                and (filter == nil or string.find(string.lower(k), string.lower(filter), 1, true)) then
                table.insert(names, k)
            end
        end
        table.sort(names)
        emitList("HLEGLOBALS", "filter=" .. tostring(filter) .. " n=" .. #names, names)
    end, "HM-335: global functions", 0)

    Convars:RegisterCommand("hle_dimethods", function()
        local pl = player()
        local info = CreateDamageInfo(pl, pl, Vector(0, 0, 0), Vector(0, 0, 0), 1, 2)
        local seen, names = {}, {}
        local t, depth = info, 0
        while t ~= nil and depth < 20 do
            local mt = getmetatable(t)
            local idx = mt and mt.__index
            if type(idx) ~= "table" then
                break
            end
            for k, v in pairs(idx) do
                if type(v) == "function" and not seen[k] then
                    seen[k] = true
                    table.insert(names, k)
                end
            end
            t, depth = idx, depth + 1
        end
        DestroyDamageInfo(info)
        table.sort(names)
        emitList("HLEDIMETHODS", "n=" .. #names, names)
    end, "HM-335: a damage info's functions", 0)

    Convars:RegisterCommand("hle_hit", function(_, name, what, dz, amount, dtype, attacker, side, push, ...)
        local e = byName(name)
        local p = e and pointOn(e, what, dz)
        if p == nil then
            emit("HLEERR", "what=hit name=" .. tostring(name) .. " at=" .. tostring(what))
            return
        end
        local a
        if attacker == "player" or attacker == nil then
            a = player()
        elseif attacker == "world" then
            a = Entities:FindByClassname(nil, "worldent")
        elseif attacker == "self" then
            a = e
        elseif attacker ~= "none" then
            a = byName(attacker)
        end
        local fwd = e:GetForwardVector()
        local right = e:GetRightVector()
        local from = ({
            front = fwd, back = fwd * -1, left = right * -1, right = right, top = Vector(0, 0, 1),
        })[side or "front"] or fwd
        local dir = from * -1
        local amt = tonumber(amount) or 8
        local info = CreateDamageInfo(a, a, dir * amt * (tonumber(push) or 0), p, amt, tonumber(dtype) or 2)
        local set = {}
        local extra = { ... }
        for i = 1, #extra - 1, 2 do
            local okS, errS = pcall(function() info[extra[i]](info, argOf(extra[i + 1])) end)
            table.insert(set, extra[i] .. "=" .. tostring(extra[i + 1]) .. (okS and "" or ("!" .. tostring(errS))))
        end
        local before = get(e, "GetHealth")
        local ok, err = pcall(function() e:TakeDamage(info) end)
        local taken = get(info, "GetDamage")
        DestroyDamageInfo(info)
        local after = valid(e) and get(e, "GetHealth") or "gone"
        emit("HLEHIT", "t=" .. f2(Time()) .. " name=" .. name .. " class=" .. tostring(get(e, "GetClassname"))
            .. " at=" .. tostring(what) .. " dz=" .. tostring(dz) .. " amount=" .. amt .. " type=" .. tostring(dtype)
            .. " by=" .. tostring(attacker) .. " side=" .. tostring(side) .. " push=" .. tostring(push)
            .. " ok=" .. tostring(ok) .. (ok and "" or (" err=" .. tostring(err)))
            .. " before=" .. tostring(before) .. " after=" .. tostring(after)
            .. " lost=" .. ((type(before) == "number" and type(after) == "number") and tostring(before - after) or "-")
            .. " infodmg=" .. tostring(taken) .. " set=" .. (#set > 0 and table.concat(set, ";") or "-"))
        -- The game may settle a hit after the command: health a tick later.
        e:SetContextThink("hle_hit_after", function()
            emit("HLEHITLATER", "t=" .. f2(Time()) .. " name=" .. name .. " hp=" .. tostring(valid(e) and get(e, "GetHealth") or "gone"))
            return nil
        end, 0.1)
    end, "HM-335: damage at a point on an entity, from a side", 0)
end

-- HM-341: hle_keep <name> <way> [x y z]: keeps one entity (a manhack) at a
-- place a way at a time and prints HLEKEEP (its place, how far off, its
-- speed) every half second. Ways: free (nothing), abs (SetAbsOrigin every
-- tick), absvel (that and SetVelocity 0), vel (only SetVelocity 0),
-- parent (SetParent to an info_target made there, once), off.
do
    local KEEP = nil
    Convars:RegisterCommand("hle_keep", function(_, name, way, x, y, z)
        local e = byName(name)
        if e == nil or way == "off" then
            KEEP = nil
            emit("HLEKEEP", "name=" .. tostring(name) .. " off=1")
            return
        end
        local at = tonumber(x) and Vector(tonumber(x), tonumber(y) or 0, tonumber(z) or 0) or e:GetAbsOrigin()
        KEEP = { e = e, name = name, way = way, at = at, next = 0, since = Time(), far = 0 }
        local note = ""
        if way == "parent" then
            local ok, t = pcall(SpawnEntityFromTableSynchronous, "info_target",
                { targetname = "hle_keep_" .. name, origin = string.format("%f %f %f", at.x, at.y, at.z) })
            e:SetAbsOrigin(at)
            local okP, errP = pcall(function() e:SetParent(t, "") end)
            note = " made=" .. tostring(ok) .. " parent=" .. tostring(okP) .. (okP and "" or (" err=" .. tostring(errP)))
        end
        emit("HLEKEEP", "name=" .. name .. " way=" .. way .. note)
    end, "HM-341: keep an entity at a place, one way at a time", 0)
    thisEntity:SetContextThink("hle_think341", function()
        local k = KEEP
        if k == nil or not valid(k.e) then
            return 0
        end
        -- Read before it is set back: s210 and s211 read it after, so a
        -- held one seemed still while its body flew off (s212).
        local p = k.e:GetAbsOrigin()
        if k.way == "abs" or k.way == "absvel" then
            pcall(function() k.e:SetAbsOrigin(k.at) end)
        end
        if k.way == "absvel" or k.way == "vel" then
            pcall(function() k.e:SetVelocity(Vector(0, 0, 0)) end)
        end
        local off = (p - k.at):Length()
        k.far = math.max(k.far, off)
        local now = Time()
        if now >= k.next then
            k.next = now + 0.5
            emit("HLEKEEP", "t=" .. f2(now - k.since) .. " name=" .. k.name .. " way=" .. k.way
                .. string.format(" at=%.0f,%.0f,%.0f off=%.0f far=%.0f vel=%.0f hp=%s", p.x, p.y, p.z, off, k.far,
                    k.e:GetVelocity():Length(), tostring(get(k.e, "GetHealth"))))
        end
        return 0
    end, 0)
end

emit("HLEHELLO", "map=" .. tostring(GetMapName and GetMapName() or "?"))
