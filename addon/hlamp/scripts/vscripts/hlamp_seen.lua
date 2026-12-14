-- HLA-MP: whole-world research probe (HM-260, docs/projects/P-7.md, "What
-- the compare reads"). Not part of normal play.
--
-- Started over VConsole once a map has loaded, usually next to the enemies
-- probe (whose hle_methods lists what an entity can be asked):
--   ent_create logic_script {targetname hlamp_seen vscripts hlamp_seen}
--
-- It registers hlv_* console commands that read what a player could see of
-- every entity (place, a bone or attachment point, bounds, sequence, cycle,
-- playback rate, parent, render alpha), follow chosen entities over time,
-- dump the whole world in one sample format, and time passes over every
-- entity, and prints what it sees as tagged lines (HLAMP 1 HLV<KIND> ...).

local PROTOCOL = 1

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
    if v == nil or type(v) ~= "userdata" then
        return "-"
    end
    return string.format("%.1f,%.1f,%.1f", v.x, v.y, v.z)
end

local function get(e, method, ...)
    local f = e[method]
    if f == nil then
        return nil
    end
    local ok, value = pcall(f, e, ...)
    if ok then
        return value
    end
    return nil
end

local function clean(s)
    if s == nil or s == "" then
        return "-"
    end
    return (string.gsub(tostring(s), "%s", "_"))
end

-- The first attachment point's offset from the origin (index 1, whatever
-- its name): for a model whose origin stays put while its animation moves
-- it (a flyby), this is what moves.
local function attach1(e)
    local n = get(e, "GetAttachmentOrigin", 1)
    if n == nil then
        return "-"
    end
    local o = e:GetAbsOrigin()
    return v3(n - o)
end

-- One entity in the sample format the compare would send: what a player
-- could see of it. `full` adds bounds, centre and velocity.
local function sample(e, full)
    local par = get(e, "GetMoveParent")
    local parts = {
        "i=" .. e:GetEntityIndex(),
        "c=" .. clean(get(e, "GetClassname")),
        "n=" .. clean(get(e, "GetName")),
        "o=" .. v3(get(e, "GetAbsOrigin")),
        "a=" .. v3(get(e, "GetAnglesAsVector")),
        "s=" .. clean(get(e, "GetSequence")),
        "y=" .. f2(get(e, "GetCycle")),
        "r=" .. f2(get(e, "GetPlaybackRate")),
        "al=" .. tostring(get(e, "GetRenderAlpha") or "-"),
        "p=" .. (valid(par) and tostring(par:GetEntityIndex()) or "-"),
        "at=" .. attach1(e),
    }
    if full then
        table.insert(parts, "m=" .. clean(get(e, "GetModelName")))
        table.insert(parts, "ctr=" .. v3(get(e, "GetCenter")))
        table.insert(parts, "mn=" .. v3(get(e, "GetBoundingMins")))
        table.insert(parts, "mx=" .. v3(get(e, "GetBoundingMaxs")))
        table.insert(parts, "v=" .. v3(get(e, "GetVelocity")))
        table.insert(parts, "dur=" .. f2(get(e, "ActiveSequenceDuration")))
        table.insert(parts, "pn=" .. (valid(par) and (par:GetClassname() .. "/" .. clean(par:GetName())) or "-"))
    end
    return table.concat(parts, " ")
end

local function all()
    local list = {}
    local e = Entities:First()
    while e ~= nil do
        table.insert(list, e)
        e = Entities:Next(e)
    end
    return list
end

-- Entities whose class or name is `what` (a trailing * matches any end).
local function matching(what)
    local out = {}
    if what == nil or what == "" then
        return out
    end
    local prefix = nil
    if string.sub(what, -1) == "*" then
        prefix = string.sub(what, 1, -2)
    end
    for _, e in ipairs(all()) do
        local c = get(e, "GetClassname") or ""
        local n = get(e, "GetName") or ""
        if prefix ~= nil then
            if string.sub(n, 1, #prefix) == prefix or string.sub(c, 1, #prefix) == prefix then
                table.insert(out, e)
            end
        elseif c == what or n == what then
            table.insert(out, e)
        end
    end
    return out
end

-- hlv_read <class|name|prefix*>: every matching entity, full sample.
Convars:RegisterCommand("hlv_read", function(_, what)
    local list = matching(what)
    for _, e in ipairs(list) do
        emit("HLVREAD", "t=" .. f2(Time()) .. " " .. sample(e, true))
    end
    emit("HLVREADDONE", "t=" .. f2(Time()) .. " what=" .. tostring(what) .. " n=" .. #list)
end, "HM-260: what can be read of matching entities", 0)

-- hlv_track <class|name|prefix*> <seconds> <hz> [silent]: samples the
-- matching entities (found once, at the start; `*` is every entity) every
-- 1/hz seconds of game time. silent: builds each sample line as the
-- recorder would but prints none, to time the reads alone.
local tracks = {}
Convars:RegisterCommand("hlv_track", function(_, what, secs, hz, silent)
    local list = matching(what)
    local period = 1 / math.max(tonumber(hz) or 5, 0.1)
    table.insert(tracks, { what = what, list = list, stop = Time() + (tonumber(secs) or 10), period = period, next = 0,
        silent = silent == "silent", samples = 0, bytes = 0, f0 = GetFrameCount(), t0 = Time() })
    emit("HLVTRACK", "t=" .. f2(Time()) .. " what=" .. tostring(what) .. " n=" .. #list .. " period=" .. f2(period)
        .. " frame=" .. GetFrameCount())
end, "HM-260: sample matching entities over time", 0)

-- hlv_frames: the frame count and game time, to work out frames a second
-- from two of them and the console log's wall time.
Convars:RegisterCommand("hlv_frames", function()
    emit("HLVFRAMES", "frame=" .. GetFrameCount() .. " t=" .. f2(Time()))
end, "HM-260: frame count and game time", 0)

thisEntity:SetContextThink("hlv_think", function()
    local now = Time()
    local keep = {}
    for _, tr in ipairs(tracks) do
        if now <= tr.stop then
            if now >= tr.next then
                tr.next = now + tr.period
                tr.samples = tr.samples + 1
                for _, e in ipairs(tr.list) do
                    if valid(e) then
                        local line = "t=" .. f2(now) .. " " .. sample(e, false)
                        tr.bytes = tr.bytes + #line
                        if not tr.silent then
                            emit("HLVT", line)
                        end
                    end
                end
            end
            table.insert(keep, tr)
        else
            emit("HLVTRACKDONE", "t=" .. f2(now) .. " what=" .. tostring(tr.what) .. " samples=" .. tr.samples
                .. " bytes=" .. tr.bytes .. " frames=" .. (GetFrameCount() - tr.f0) .. " secs=" .. f2(now - tr.t0))
        end
    end
    tracks = keep
    return 0
end, 0)

-- hlv_dump <label>: every entity in the sample format, in walk order.
Convars:RegisterCommand("hlv_dump", function(_, label)
    local list = all()
    local bytes = 0
    for _, e in ipairs(list) do
        local line = sample(e, false)
        bytes = bytes + #line
        emit("HLVE", line)
    end
    emit("HLVDUMPDONE", "label=" .. tostring(label) .. " t=" .. f2(Time()) .. " n=" .. #list .. " bytes=" .. bytes
        .. " map=" .. tostring(GetMapName and GetMapName() or "?"))
end, "HM-260: every entity in the sample format", 0)

-- hlv_cost <passes> <walk|read>: passes over every entity in one call, to
-- time from the console (the command's answer comes when it is done; this
-- build's Lua has no clock). walk: only Entities:First/Next; read: also
-- builds each entity's sample line (as the recorder would), unprinted.
Convars:RegisterCommand("hlv_cost", function(_, passes, mode)
    local k = tonumber(passes) or 10
    local n, bytes = 0, 0
    for _ = 1, k do
        n, bytes = 0, 0
        local e = Entities:First()
        while e ~= nil do
            n = n + 1
            if mode == "read" then
                bytes = bytes + #sample(e, false)
            end
            e = Entities:Next(e)
        end
    end
    emit("HLVCOSTDONE", "mode=" .. tostring(mode) .. " passes=" .. k .. " n=" .. n .. " bytes=" .. bytes
        .. " t=" .. f2(Time()))
end, "HM-260: time passes over every entity", 0)

emit("HLVHELLO", "map=" .. tostring(GetMapName and GetMapName() or "?"))
