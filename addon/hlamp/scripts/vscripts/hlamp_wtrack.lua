-- HLA-MP: the whole-world track recorder, a module of hlamp_main.lua (P-7,
-- HM-261).
--
-- What it holds: hlamp_wtrack start|stop|full, which records what a player
-- could see of every entity (not only the shared ones) a few times a
-- second while a check's step runs, for the bot's whole-world compare
-- (docs/projects/P-7.md, "What the compare reads"). Its lines are tagged
-- TRK*; addon/README.md has the format. It only reads: it never changes
-- an entity, and its think runs only between start and stop, so normal
-- play pays nothing.
--
-- hlamp_main.lua loads it with DoIncludeScript into its own scope, every
-- time hlamp_main starts (docs/research/lua-modules.md), so it sees the
-- same HLAMP table. A new map starts with an empty HLAMP, so the keys and
-- first sightings below are per map.

local S = HLAMP
local wrap = S.wrap

-- Samples a second unless start says otherwise (HM-260 measured 5 as
-- enough for a 10 s flyby or ride, and 10 as twice the cost for nothing).
local TRK_HZ = 5

-- At least this many entities are read each frame while a sample is being
-- taken; more when the frame rate is low, so a sample takes about one
-- period. A whole pass in one frame cost 4.5 to 10.5 ms (HM-260).
local TRK_CHUNK = 64

-- Classes no player sees: logic, triggers, sounds, lights, paths and the
-- like (HM-260's "a player could see"), unless the entity has a parent.
local TRK_SKIP = { "logic_", "info_", "point_", "trigger_", "env_", "light_",
    "snd_", "path_", "scripted_", "ai_", "filter_", "math_", "game_",
    "func_instance", "worldent", "soundent", "team_", "player_manager",
    "commentary_", "phys_", "keyframe_", "npc_maker", "npc_template_maker",
    "template_", "ambient_", "fog_", "postprocess_", "tonemap_", "sky_camera",
    "vr_", "hl_vr_", "steamaudio_", "cubemap_", "shadow_", "color_correction" }

-- Kept although their class is skipped: the 3D skybox's place (the opening
-- train moves it).
local TRK_KEEP = { skybox_reference = true }

-- Our own drawing of the other players is not world.
local TRK_AVATAR = { "hlamp_head_", "hlamp_left_", "hlamp_right_", "hlamp_tag_",
    "hlamp_lglove_", "hlamp_rglove_", "hlamp_gun_", "hlamp_note_" }

local function trkClean(value)
    local s = string.gsub(tostring(value or ""), "[%s=]", "_")
    if #s > 96 then
        s = string.sub(s, 1, 96)
    end
    if s == "" then
        s = "_"
    end
    return s
end

local function trkGet(e, method, ...)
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

local function trkValid(e)
    return e ~= nil and IsValidEntity(e)
end

local function trkStarts(s, list)
    for _, p in ipairs(list) do
        if string.sub(s, 1, #p) == p then
            return true
        end
    end
    return false
end

local function trkPrint(tag, text)
    print("HLAMP " .. tostring(HLAMP_PROTOCOL) .. " " .. tag .. " " .. text)
end

-- One decimal; -0.0 is printed 0.0, so a tiny negative isn't a change.
local function trkN(x)
    local s = string.format("%.1f", x)
    if s == "-0.0" then
        return "0.0"
    end
    return s
end

local function trkV(v)
    if v == nil then
        return "-"
    end
    return trkN(v.x) .. "," .. trkN(v.y) .. "," .. trkN(v.z)
end

-- Angles in (-180, 180], so both games print the same angle the same way.
local function trkA(v)
    if v == nil then
        return "-"
    end
    return trkN(wrap(v.x)) .. "," .. trkN(wrap(v.y)) .. "," .. trkN(wrap(v.z))
end

-- The game's frame count (frames a second from two lines), or -1.
local function trkFrame()
    if GetFrameCount == nil then
        return -1
    end
    return GetFrameCount()
end

-- Per map: what the recorder knows of each entity it has seen, from the
-- first time it saw it. info = {key, inc, c, n, born, w0, bo, pk}.
S.trkInfo = S.trkInfo or {}
S.trkCount = S.trkCount or {}      -- "class/name" -> how many seen so far
S.trkWalked = S.trkWalked or false -- the map's first walk is done

-- The recording: nil when off.
S.trk = nil

-- What the recorder knows of `e`, made the first time it is seen. The key
-- is class/name/k: the name without the client's story cue suffix
-- (_hlampcue), k counting the entities of that class and name in the order
-- this game first saw them (its walk order at the first walk).
local function trkInfoOf(e)
    local info = S.trkInfo[e]
    if info ~= nil then
        return info
    end
    local c = trkClean(trkGet(e, "GetClassname"))
    local n = trkClean(trkGet(e, "GetName"))
    local bare = string.gsub(n, "_hlampcue$", "")
    local cn = c .. "/" .. bare
    -- HM-319: a stand-in for another player (hlamp_sin_*, the host's alone)
    -- and what is parented to it (its clothes, a TeleportBuffer) are our
    -- drawing of that player, as the avatars are: left out, and given no
    -- number, so the entities of the same class and name after it keep the
    -- keys the client's game gives them.
    if S.isSin ~= nil and S.isSin(e) then
        info = { key = cn .. "/sin", inc = false, c = c, n = n, born = Time(), w0 = not S.trkWalked, bo = "-" }
        S.trkInfo[e] = info
        return info
    end
    local k = (S.trkCount[cn] or 0) + 1
    S.trkCount[cn] = k
    local par = trkGet(e, "GetMoveParent")
    local inc
    if trkStarts(n, TRK_AVATAR) then
        inc = false
    elseif TRK_KEEP[c] or trkValid(par) then
        inc = true
    else
        inc = not trkStarts(c, TRK_SKIP)
    end
    info = { key = cn .. "/" .. k, inc = inc, c = c, n = n, born = Time(), w0 = not S.trkWalked,
        bo = trkV(trkGet(e, "GetAbsOrigin")) }
    S.trkInfo[e] = info
    if trkValid(par) then
        info.pk = trkInfoOf(par).key
    end
    return info
end

-- What a player could see of `e` now, as the part of its TRK line after
-- the time and index: the same text means nothing changed.
local function trkState(e)
    local o = trkGet(e, "GetAbsOrigin")
    local a = trkGet(e, "GetAnglesAsVector")
    local at = "-"
    local ao = trkGet(e, "GetAttachmentOrigin", 1)
    if ao ~= nil and o ~= nil then
        at = trkN(ao.x - o.x) .. "," .. trkN(ao.y - o.y) .. "," .. trkN(ao.z - o.z)
    end
    local par = trkGet(e, "GetMoveParent")
    local pk = "-"
    if trkValid(par) then
        pk = trkInfoOf(par).key
    end
    local cyc = trkGet(e, "GetCycle")
    local id = "-"
    if S.world ~= nil and S.world.idOf ~= nil and S.world.idOf[e] ~= nil then
        id = tostring(S.world.idOf[e])
    end
    return "o=" .. trkV(o) .. " a=" .. trkA(a)
        .. " s=" .. trkClean(trkGet(e, "GetSequence") or "-")
        .. " y=" .. (cyc ~= nil and string.format("%.2f", cyc) or "-")
        .. " al=" .. tostring(trkGet(e, "GetRenderAlpha") or "-")
        .. " p=" .. pk .. " at=" .. at .. " id=" .. id
end

-- Walks every entity: the ones to read this sample, and TRKGONE for each
-- recorded one that is gone.
local function trkWalk(T, now)
    local list, here = {}, {}
    local e = Entities:First()
    while e ~= nil do
        local info = trkInfoOf(e)
        if info.inc then
            table.insert(list, e)
            here[e] = true
        end
        e = Entities:Next(e)
    end
    S.trkWalked = true
    for g, _ in pairs(T.last) do
        if not here[g] then
            local info = S.trkInfo[g]
            trkPrint("TRKGONE", string.format("t=%.2f", now) .. " i=" .. tostring(T.index[g] or "-")
                .. " key=" .. (info and info.key or "-"))
            T.last[g] = nil
            T.lines = T.lines + 1
        end
    end
    return list
end

local function trkThink()
    local T = S.trk
    if T == nil then
        return nil
    end
    local now = Time()
    local dt = now - (T.lastThink or now)
    T.lastThink = now
    if T.queue == nil then
        if now < T.nextAt then
            return 0
        end
        T.seq = T.seq + 1
        T.queue = trkWalk(T, now)
        T.qi = 1
        T.t0 = now
        T.changed = 0
        T.frames = 0
        T.nextAt = now + T.period
    end
    T.frames = T.frames + 1
    T.frameCount = T.frameCount + 1
    local q = T.queue
    local chunk = TRK_CHUNK
    if dt > 0 then
        chunk = math.max(chunk, math.ceil(#q * dt / T.period))
    end
    local stop = math.min(#q, T.qi + chunk - 1)
    local stamp = string.format("t=%.2f", now)
    for j = T.qi, stop do
        local e = q[j]
        if trkValid(e) then
            local line = trkState(e)
            if T.last[e] ~= line then
                local i = e:GetEntityIndex()
                if not T.told[e] then
                    local info = trkInfoOf(e)
                    trkPrint("TRKE", stamp .. " i=" .. i .. " key=" .. info.key .. " c=" .. info.c
                        .. " n=" .. info.n .. " w0=" .. (info.w0 and "1" or "0")
                        .. string.format(" born=%.2f", info.born) .. " bo=" .. info.bo
                        .. " pk=" .. (info.pk or "-"))
                    T.told[e] = true
                    T.index[e] = i
                    T.lines = T.lines + 1
                end
                local text = stamp .. " i=" .. i .. " " .. line
                trkPrint("TRK", text)
                T.last[e] = line
                T.changed = T.changed + 1
                T.lines = T.lines + 1
                T.bytes = T.bytes + #text
            end
        end
    end
    T.qi = stop + 1
    if T.qi > #q then
        trkPrint("TRKSAMPLE", "seq=" .. T.seq .. string.format(" t0=%.2f t1=%.2f", T.t0, now)
            .. " n=" .. #q .. " changed=" .. T.changed .. " frames=" .. T.frames)
        T.samples = T.samples + 1
        T.queue = nil
    end
    return 0
end

local function trkStop(why)
    local T = S.trk
    if T == nil then
        return
    end
    trkPrint("TRKSTOP", string.format("t=%.2f", Time()) .. " label=" .. T.label .. " samples=" .. T.samples
        .. " lines=" .. T.lines .. " bytes=" .. T.bytes .. " frames=" .. T.frameCount
        .. string.format(" secs=%.2f", Time() - T.started) .. " frame=" .. trkFrame() .. " why=" .. why)
    S.trk = nil
end

-- hlamp_wtrack start [hz] [label]: starts recording (again, if it was on:
-- a new recording sends every entity afresh, so each step's lines stand
-- alone). stop: ends it (TRKSTOP). full: the next sample sends every
-- entity. With nothing: TRKSTATE, whether it is on.
Convars:RegisterCommand("hlamp_wtrack", function(_, what, a, b)
    if what == "start" then
        if S.trk ~= nil then
            trkStop("restart")
        end
        local hz = math.min(math.max(tonumber(a) or TRK_HZ, 0.5), 30)
        S.trk = { label = trkClean(b or "-"), period = 1 / hz, nextAt = 0, seq = 0, samples = 0,
            lines = 0, bytes = 0, frameCount = 0, started = Time(), last = {}, told = {}, index = {} }
        trkPrint("TRKSTART", string.format("t=%.2f", Time()) .. " map=" .. trkClean(S.mapName())
            .. string.format(" hz=%.2f", hz) .. " label=" .. S.trk.label
            .. " role=" .. trkClean(S.world and S.world.role or "-") .. " frame=" .. trkFrame())
        S.owner:SetContextThink("hlamp_wtrack", trkThink, 0)
    elseif what == "stop" then
        if S.trk == nil then
            trkPrint("TRKSTOP", string.format("t=%.2f", Time()) .. " label=- why=off")
        else
            trkStop("asked")
        end
    elseif what == "full" then
        if S.trk ~= nil then
            S.trk.last = {}
        end
        trkPrint("TRKSTATE", "on=" .. (S.trk and "1" or "0"))
    else
        trkPrint("TRKSTATE", "on=" .. (S.trk and "1" or "0"))
    end
end, "HLA-MP: record what a player could see of every entity (P-7)", 0)
