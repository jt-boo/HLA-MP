-- HLA-MP: story cue research probe (HM-51, docs/research/chapter.md,
-- "Story cues"). Not part of normal play.
--
-- Started over VConsole once a map has loaded (cheats on):
--   ent_create logic_script {targetname hlamp_cues vscripts hlamp_cues}
--
-- It registers hlc_* console commands that hook an entity's inputs (an
-- Input<Name> function in its private script scope) and outputs, list
-- entities by class, and say which global sound functions exist, and prints
-- what it sees as tagged lines (HLAMP 1 HLC<KIND> key=value ...).

local PROTOCOL = 1

local function emit(tag, text)
    print("HLAMP " .. PROTOCOL .. " " .. tag .. " " .. text)
end

local function valid(e)
    return e ~= nil and IsValidEntity(e)
end

local function each(spec, fn)
    local n = 0
    if string.sub(spec, 1, 6) == "class=" then
        local e = Entities:FindByClassname(nil, string.sub(spec, 7))
        while e ~= nil do
            n = n + 1
            fn(e)
            e = Entities:FindByClassname(e, string.sub(spec, 7))
        end
    else
        local e = Entities:FindByName(nil, spec)
        while e ~= nil do
            n = n + 1
            fn(e)
            e = Entities:FindByName(e, spec)
        end
    end
    return n
end

local block = {}

-- hlc_in SPEC INPUT pass|block|false|nil: an Input<INPUT> function in each
-- entity's scope, which says when it is called and returns what MODE says.
Convars:RegisterCommand("hlc_in", function(_, spec, input, mode)
    local n = each(spec, function(e)
        local scope = e:GetOrCreatePrivateScriptScope()
        local name = e:GetName()
        local class = e:GetClassname()
        local idx = e:entindex()
        scope["Input" .. input] = function(a, b)
            local act = (type(a) == "table" and a.activator) or nil
            emit("HLCIN", "name=" .. name .. " class=" .. class .. " idx=" .. idx .. " input=" .. input
                .. " t=" .. string.format("%.3f", Time()) .. " a=" .. type(a) .. " b=" .. type(b)
                .. " act=" .. tostring(act and act:GetClassname()) .. " mode=" .. tostring(block[idx .. input]))
            local m = block[idx .. input]
            if m == "block" then
                return false
            elseif m == "pass" then
                return true
            elseif m == "nil" then
                return nil
            end
            return true
        end
        block[idx .. input] = mode or "pass"
    end)
    emit("HLCINSET", "spec=" .. spec .. " input=" .. input .. " n=" .. n .. " mode=" .. tostring(mode))
end, "", 0)

-- hlc_mode SPEC INPUT MODE: change what the hook returns.
Convars:RegisterCommand("hlc_mode", function(_, spec, input, mode)
    local n = each(spec, function(e)
        block[e:entindex() .. input] = mode
    end)
    emit("HLCMODE", "spec=" .. spec .. " input=" .. input .. " n=" .. n .. " mode=" .. tostring(mode))
end, "", 0)

local outs = 0
-- hlc_out SPEC OUTPUT...: says when each output fires.
Convars:RegisterCommand("hlc_out", function(_, spec, ...)
    local list = { ... }
    local n = each(spec, function(e)
        local scope = e:GetOrCreatePrivateScriptScope()
        local name = e:GetName()
        for _, out in ipairs(list) do
            outs = outs + 1
            local fname = "HLC_O" .. outs
            scope[fname] = function(params)
                emit("HLCOUT", "name=" .. name .. " out=" .. out .. " t=" .. string.format("%.3f", Time()))
            end
            e:RedirectOutput(out, fname, e)
        end
    end)
    emit("HLCOUTSET", "spec=" .. spec .. " n=" .. n)
end, "", 0)

-- hlc_list CLASS: every entity of a class, its name and place.
Convars:RegisterCommand("hlc_list", function(_, class)
    local n = each("class=" .. class, function(e)
        local o = e:GetAbsOrigin()
        emit("HLCENT", "class=" .. class .. " name=" .. e:GetName() .. " idx=" .. e:entindex()
            .. string.format(" at=%.0f,%.0f,%.0f", o.x, o.y, o.z))
    end)
    emit("HLCLIST", "class=" .. class .. " n=" .. n)
end, "", 0)

-- hlc_at NAME: where an entity is.
Convars:RegisterCommand("hlc_at", function(_, spec)
    each(spec, function(e)
        local o = e:GetAbsOrigin()
        local cyc = "-"
        pcall(function() cyc = string.format("%.3f", e:GetCycle()) end)
        emit("HLCAT", "name=" .. spec .. " class=" .. e:GetClassname() .. string.format(" at=%.1f,%.1f,%.1f", o.x, o.y, o.z)
            .. " cycle=" .. cyc .. " t=" .. string.format("%.3f", Time()))
    end)
end, "", 0)

-- hlc_fns: which global and entity functions this game has.
Convars:RegisterCommand("hlc_fns", function(_, spec)
    local names = { "GetSoundDuration", "StartSoundEvent", "StopSoundEvent", "StartSoundEventFromPosition",
        "EmitSoundOn", "StopSoundOn", "EmitGlobalSound", "EmitSoundOnClient", "SendToConsole", "SendToServerConsole" }
    for _, n in ipairs(names) do
        emit("HLCFN", "name=" .. n .. " has=" .. tostring(_G[n] ~= nil))
    end
    if spec then
        each(spec, function(e)
            for _, m in ipairs({ "IsPlayingScene", "GetSceneDuration", "StartScene", "IsPaused", "GetCurrentScene",
                "GetSequence", "GetCycle", "GetSoundDuration" }) do
                emit("HLCMETHOD", "name=" .. spec .. " method=" .. m .. " has=" .. tostring(e[m] ~= nil))
            end
        end)
    end
end, "", 0)

-- hlc_req: loads the addon's story cue table and says how many maps it has.
Convars:RegisterCommand("hlc_req", function()
    local ok, t = pcall(require, "hlamp_storycues")
    local n, lines = 0, 0
    if ok and type(t) == "table" then
        for _, text in pairs(t) do
            n = n + 1
            for _ in string.gmatch(text, "[^\n]+") do
                lines = lines + 1
            end
        end
    end
    emit("HLCREQ", "ok=" .. tostring(ok) .. " type=" .. type(t) .. " maps=" .. n .. " lines=" .. lines
        .. " err=" .. (ok and "-" or tostring(t)))
end, "", 0)

-- hlc_rename NAME NEW: gives every entity named NAME the name NEW.
Convars:RegisterCommand("hlc_rename", function(_, name, new)
    local list = {}
    each(name, function(e) table.insert(list, e) end)
    for _, e in ipairs(list) do
        e:SetEntityName(new)
    end
    emit("HLCRENAME", "name=" .. name .. " new=" .. new .. " n=" .. #list)
end, "", 0)

-- hlc_fireh NAME INPUT DELAY [PARAM]: fires an input on each entity named
-- NAME by its handle, after DELAY seconds.
Convars:RegisterCommand("hlc_fireh", function(_, name, input, delay, param)
    local n = each(name, function(e)
        DoEntFireByInstanceHandle(e, input, param or "", tonumber(delay) or 0, nil, nil)
    end)
    emit("HLCFIREH", "name=" .. name .. " input=" .. input .. " n=" .. n .. " t=" .. string.format("%.3f", Time()))
end, "", 0)

emit("HLCHELLO","map=" .. tostring(GetMapName and GetMapName() or "?"))
