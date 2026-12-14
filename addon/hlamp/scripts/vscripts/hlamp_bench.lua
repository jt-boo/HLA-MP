-- HLA-MP: measuring script for hlamp-bench (HM-12). Not part of normal play.
--
-- Started over VConsole once a map has loaded:
--   ent_create logic_script {targetname hlamp_bench vscripts hlamp_bench}
--
-- It counts the console commands that reach it, prints tagged lines at a set
-- rate from a think function, and times moving props, so hlamp-bench can
-- measure how much the console carries. Lines are tagged like hlamp_main.lua's
-- (HLAMP <protocol> <TAG> key=value ...); see addon/README.md.

local PROTOCOL = 1

local function emit(tag, text)
    print("HLAMP " .. PROTOCOL .. " " .. tag .. " " .. text)
end

-- A wall clock in seconds if this build's Lua has one, else nil.
local function clock()
    if os ~= nil and os.clock ~= nil then
        local ok, t = pcall(os.clock)
        if ok then
            return t
        end
    end
    return nil
end

-- Counters, zeroed on load and by hlamp_b_reset. HLAMP_BENCH lands in this
-- entity's scope, not _G, so a second ent_create starts with fresh ones
-- (docs/research/lua-modules.md); hlamp-bench sends ent_create only once.
HLAMP_BENCH = HLAMP_BENCH or {}
local B = HLAMP_BENCH

local function reset()
    B.count = 0      -- commands received
    B.maxseq = -1    -- highest sequence number seen
    B.values = 0     -- numbers parsed (pose commands)
    B.badvalues = 0  -- pose commands whose number count was not the one sent
    B.maxlen = 0     -- longest payload received (hlamp_b_len)
    B.lenok = 0      -- hlamp_b_len payloads that arrived whole
    B.maxargs = 0    -- most arguments one command received (hlamp_b_args)
end
reset()

Convars:RegisterCommand("hlamp_b_reset", function()
    reset()
    emit("BRESET", "ok=1")
end, "HLA-MP bench: zero the counters", 0)

-- hlamp_b <seq>: one counted command.
Convars:RegisterCommand("hlamp_b", function(_, seq)
    B.count = B.count + 1
    local n = tonumber(seq) or -1
    if n > B.maxseq then
        B.maxseq = n
    end
end, "HLA-MP bench: count one command", 0)

-- hlamp_b_poses <seq> <want> <v1> <v2> ...: numbers as separate arguments.
Convars:RegisterCommand("hlamp_b_poses", function(_, seq, want, ...)
    B.count = B.count + 1
    local n = 0
    for _, v in ipairs({ ... }) do
        if tonumber(v) ~= nil then
            n = n + 1
        end
    end
    B.values = B.values + n
    if n ~= tonumber(want) then
        B.badvalues = B.badvalues + 1
    end
    local s = tonumber(seq) or -1
    if s > B.maxseq then
        B.maxseq = s
    end
end, "HLA-MP bench: count a pose command (separate arguments)", 0)

-- hlamp_b_packed <seq> <want> <v1,v2,...>: numbers packed in one argument,
-- split here in Lua.
Convars:RegisterCommand("hlamp_b_packed", function(_, seq, want, packed)
    B.count = B.count + 1
    local n = 0
    for v in string.gmatch(packed or "", "[^,]+") do
        if tonumber(v) ~= nil then
            n = n + 1
        end
    end
    B.values = B.values + n
    if n ~= tonumber(want) then
        B.badvalues = B.badvalues + 1
    end
    local s = tonumber(seq) or -1
    if s > B.maxseq then
        B.maxseq = s
    end
end, "HLA-MP bench: count a pose command (one packed argument)", 0)

-- hlamp_b_len <n> <payload>: is the payload n characters long?
Convars:RegisterCommand("hlamp_b_len", function(_, want, payload)
    local got = #(payload or "")
    if got > B.maxlen then
        B.maxlen = got
    end
    if got == tonumber(want) then
        B.lenok = B.lenok + 1
    end
    emit("BLEN", "want=" .. tostring(want) .. " got=" .. got)
end, "HLA-MP bench: report the length of one long argument", 0)

-- hlamp_b_args <n> <a1> <a2> ...: how many arguments arrived?
Convars:RegisterCommand("hlamp_b_args", function(_, want, ...)
    local got = select("#", ...)
    if got > B.maxargs then
        B.maxargs = got
    end
    emit("BARGS", "want=" .. tostring(want) .. " got=" .. got)
end, "HLA-MP bench: report how many arguments arrived", 0)

-- hlamp_b_report <id>: print the counters.
Convars:RegisterCommand("hlamp_b_report", function(_, id)
    emit("BENCH", "id=" .. tostring(id) .. " count=" .. B.count .. " maxseq=" .. B.maxseq
        .. " values=" .. B.values .. " badvalues=" .. B.badvalues
        .. " maxlen=" .. B.maxlen .. " lenok=" .. B.lenok .. " maxargs=" .. B.maxargs)
end, "HLA-MP bench: print the counters", 0)

-- hlamp_b_print <per_think> <thinks>: for the next <thinks> thinks, print
-- <per_think> numbered lines each think, then a TICKEND line.
Convars:RegisterCommand("hlamp_b_print", function(_, per, thinks)
    local perThink = tonumber(per) or 1
    local left = tonumber(thinks) or 1
    local seq = 0
    local done = 0
    local t0 = Time()
    local c0 = clock()
    local f0 = GetFrameCount()
    thisEntity:SetContextThink("hlamp_bench_print", function()
        for _ = 1, perThink do
            print("HLAMP 1 TICK n=" .. seq)
            seq = seq + 1
        end
        done = done + 1
        if done >= left then
            local c1 = clock()
            local wall = "_"
            if c0 ~= nil and c1 ~= nil then
                wall = string.format("%.4f", c1 - c0)
            end
            emit("TICKEND", "n=" .. seq .. " thinks=" .. done
                .. " gametime=" .. string.format("%.4f", Time() - t0)
                .. " frames=" .. (GetFrameCount() - f0) .. " clock=" .. wall)
            return nil
        end
        return 0
    end, 0)
end, "HLA-MP bench: print numbered lines from a think function", 0)

-- hlamp_b_spawn <class> <n> <model>: spawn n props to move (removing any
-- spawned before).
B.props = B.props or {}
Convars:RegisterCommand("hlamp_b_spawn", function(_, class, count, model)
    for _, e in ipairs(B.props) do
        if e ~= nil and IsValidEntity(e) then
            e:Kill()
        end
    end
    B.props = {}
    local n = tonumber(count) or 0
    local player = Entities:GetLocalPlayer()
    local origin = player and player:GetAbsOrigin() or Vector(0, 0, 0)
    B.origin = origin
    local ok = 0
    for i = 1, n do
        local keys = {
            targetname = "hlamp_bench_prop_" .. i,
            model = model or "models/props/choreo_office/headset_prop.vmdl",
            origin = tostring(origin.x + i * 48) .. " " .. tostring(origin.y + 96) .. " " .. tostring(origin.z + 32),
        }
        if class ~= "prop_physics" then
            keys.solid = "0"
        end
        local e = SpawnEntityFromTableSynchronous(class or "prop_dynamic", keys)
        if e ~= nil then
            table.insert(B.props, e)
            ok = ok + 1
        end
    end
    local name = "_"
    if B.props[1] ~= nil then
        name = tostring(B.props[1]:GetModelName())
        if name == "" then
            name = "_"
        end
    end
    local valid = 0
    for _, e in ipairs(B.props) do
        if IsValidEntity(e) then
            valid = valid + 1
        end
    end
    emit("BSPAWN", "class=" .. tostring(class) .. " want=" .. n .. " got=" .. ok .. " valid=" .. valid .. " model=" .. name)
end, "HLA-MP bench: spawn props to move", 0)

-- hlamp_b_take <class> <n>: use up to n entities of <class> already in the
-- map as the props to move (instead of spawning).
Convars:RegisterCommand("hlamp_b_take", function(_, class, count)
    B.props = {}
    local n = tonumber(count) or 0
    local player = Entities:GetLocalPlayer()
    B.origin = player and player:GetAbsOrigin() or Vector(0, 0, 0)
    for _, e in ipairs(Entities:FindAllByClassname(class or "prop_physics")) do
        if #B.props >= n then
            break
        end
        table.insert(B.props, e)
    end
    local name = "_"
    if B.props[1] ~= nil then
        name = tostring(B.props[1]:GetModelName())
    end
    emit("BSPAWN", "class=" .. tostring(class) .. " want=" .. n .. " got=" .. #B.props .. " valid=" .. #B.props .. " model=" .. name)
end, "HLA-MP bench: move props already in the map", 0)

-- hlamp_b_move <id> <rounds> <angles>: move every spawned prop <rounds>
-- times (SetAbsOrigin, plus SetAbsAngles when <angles> is 1), all in this
-- one call, then print how long it took if a clock exists.
Convars:RegisterCommand("hlamp_b_move", function(_, id, rounds, angles)
    local r = tonumber(rounds) or 0
    local withAngles = angles == "1"
    local c0 = clock()
    local calls = 0
    local base = B.origin or Vector(0, 0, 0)
    local alive = 0
    for k = 1, r do
        alive = 0
        for i, e in ipairs(B.props) do
            if IsValidEntity(e) then
                e:SetAbsOrigin(Vector(base.x + i * 48, base.y + 96 + k % 16, base.z + 32 + (k % 7)))
                calls = calls + 1
                alive = alive + 1
                if withAngles then
                    e:SetAbsAngles(0, (k * 3) % 360, 0)
                end
            end
        end
    end
    local c1 = clock()
    local wall = "_"
    if c0 ~= nil and c1 ~= nil then
        wall = string.format("%.6f", c1 - c0)
    end
    emit("BMOVED", "id=" .. tostring(id) .. " props=" .. #B.props .. " alive=" .. alive .. " calls=" .. calls .. " clock=" .. wall)
end, "HLA-MP bench: time moving the spawned props", 0)

emit("BREADY", "clock=" .. (clock() ~= nil and "1" or "0"))
