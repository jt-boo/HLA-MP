-- HLA-MP: puzzle and physics research probe (HM-28,
-- docs/research/puzzles-and-physics.md). Not part of normal play.
--
-- Started over VConsole once a map has loaded (cheats on), usually next to
-- the enemies probe, whose hle_* commands (hle_methods, hle_fire, hle_class,
-- hle_info, hle_near) it leans on:
--   ent_create logic_script {targetname hlamp_puzzles vscripts hlamp_puzzles}
--
-- It registers hlp_* console commands that hook entity outputs and game
-- events, read and set the physics state of props, move props through other
-- things, and time reading and moving many props, and prints what it sees as
-- tagged lines (HLAMP 1 HLP<KIND> key=value ...).

local PROTOCOL = 1

function Precache(context)
    PrecacheModel("models/props/plastic_container_1.vmdl", context)
    PrecacheModel("models/props_junk/wood_crate001a.vmdl", context)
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
    if v == nil or type(v) ~= "userdata" then
        return tostring(v)
    end
    return string.format("%.2f,%.2f,%.2f", v.x, v.y, v.z)
end

local function try(e, method, ...)
    local f = e[method]
    if f == nil then
        return false, "missing"
    end
    return pcall(f, e, ...)
end

local function get(e, method, ...)
    local ok, value = try(e, method, ...)
    if ok then
        return value
    end
    return nil
end

local function byName(name)
    if name == nil then
        return nil
    end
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

-- "name", an index, or "class=CLASS" (every entity of the class).
local function targets(spec)
    if spec ~= nil and string.sub(spec, 1, 6) == "class=" then
        return Entities:FindAllByClassname(string.sub(spec, 7))
    end
    local e = byName(spec)
    if e ~= nil then
        return { e }
    end
    return {}
end

local function label(e)
    local n = e:GetName()
    if n == nil or n == "" then
        n = "-"
    end
    return "i=" .. e:GetEntityIndex() .. " class=" .. e:GetClassname() .. " name=" .. n
end

local function player()
    local p = Entities:GetLocalPlayer()
    if valid(p) then
        return p
    end
    return Entities:FindByClassname(nil, "player")
end

local function clock()
    if os ~= nil and os.clock ~= nil then
        local ok, t = pcall(os.clock)
        if ok then
            return t
        end
    end
    return nil
end

---------------------------------------------------------------------------
-- Outputs and events

local hooked = 0

-- hlp_hook <target> <output...>: prints every time one of the outputs fires.
Convars:RegisterCommand("hlp_hook", function(_, spec, ...)
    local outs = { ... }
    local list = targets(spec)
    for _, e in ipairs(list) do
        local scope = e:GetOrCreatePrivateScriptScope()
        local lab = label(e)
        for _, out in ipairs(outs) do
            hooked = hooked + 1
            local fname = "HLP_" .. hooked
            scope[fname] = function(args)
                local act = args and args.activator
                local cal = args and args.caller
                emit("HLPOUT", "t=" .. f2(Time()) .. " " .. lab .. " output=" .. out
                    .. " activator=" .. (valid(act) and act:GetClassname() .. "#" .. act:GetEntityIndex() or "none")
                    .. " caller=" .. (valid(cal) and cal:GetClassname() .. "#" .. cal:GetEntityIndex() or "none")
                    .. (valid(e) and (" pos=" .. v3(e:GetAbsOrigin())) or " gone")
                    .. " value=" .. tostring(args and args.value))
            end
            local ok, err = pcall(function() e:RedirectOutput(out, fname, e) end)
            if not ok then
                emit("HLPERR", "what=hook " .. lab .. " output=" .. out .. " err=" .. tostring(err))
            end
        end
    end
    emit("HLPHOOK", "spec=" .. tostring(spec) .. " ents=" .. #list .. " outputs=" .. table.concat(outs, ","))
end, "HM-28: report outputs of an entity or class", 0)

-- hlp_fireout <ent> <output> [value]: fires the entity's output as if the
-- game had (its connections run; the entity's own state is not changed).
Convars:RegisterCommand("hlp_fireout", function(_, name, out, value)
    local e = byName(name)
    if e == nil then
        emit("HLPERR", "what=fireout name=" .. tostring(name))
        return
    end
    local ok, err = pcall(function() e:FireOutput(out, player(), e, value, 0) end)
    emit("HLPFIREOUT", "t=" .. f2(Time()) .. " " .. label(e) .. " output=" .. out .. " ok=" .. tostring(ok)
        .. (ok and "" or " err=" .. tostring(err)))
end, "HM-28: fire an entity's output", 0)

local EVENTS = {
    "item_pickup", "item_released", "item_attachment", "grabbity_glove_pull", "grabbity_glove_catch",
    "grabbity_glove_highlight_start", "grabbity_glove_highlight_stop", "grabbity_glove_locked_on_start",
    "grabbity_glove_locked_on_stop", "player_picked_up_weapon_off_hand", "player_drop_ammo_in_backpack",
    "player_drop_resin_in_backpack", "player_using_healthstation", "health_station_open", "game_saved",
    "player_stored_item_in_itemholder", "player_removed_item_from_itemholder", "player_started_2h_levitate",
    "tripmine_hack_started", "tripmine_hacked", "combine_tank_moved_by_player", "change_level_activated",
    "npc_ragdoll_created", "break_prop", "break_breakable", "entity_killed", "physgun_pickup", "player_use",
    "player_teleport_start", "player_teleport_finish", "primary_hand_changed",
}

local function eventText(data)
    local parts = {}
    for k, v in pairs(data or {}) do
        table.insert(parts, tostring(k) .. "=" .. tostring(v))
    end
    table.sort(parts)
    return table.concat(parts, " ")
end

Convars:RegisterCommand("hlp_events", function()
    local n = 0
    for _, name in ipairs(EVENTS) do
        local ok = pcall(ListenToGameEvent, name, function(data)
            emit("HLPEVENT", "t=" .. f2(Time()) .. " event=" .. name .. " " .. eventText(data))
        end, nil)
        if ok then
            n = n + 1
        else
            emit("HLPERR", "what=listen event=" .. name)
        end
    end
    emit("HLPLISTEN", "n=" .. n)
end, "HM-28: listen to pickup, glove, break and save events", 0)

---------------------------------------------------------------------------
-- Physics state

local function physLine(e)
    local parts = { label(e) }
    table.insert(parts, "pos=" .. v3(e:GetAbsOrigin()))
    table.insert(parts, "ang=" .. v3(get(e, "GetAnglesAsVector")))
    for _, m in ipairs({ "GetVelocity", "GetAngularVelocity", "GetLocalVelocity", "GetLocalAngularVelocity",
        "GetBaseVelocity" }) do
        if e[m] ~= nil then
            table.insert(parts, m .. "=" .. v3(get(e, m)))
        end
    end
    for _, m in ipairs({ "IsAsleep", "IsMotionEnabled", "GetMoveType", "GetSolidType", "GetMass",
        "GetHealth", "GetOwner", "GetMoveParent" }) do
        if e[m] ~= nil then
            local v = get(e, m)
            if type(v) == "table" and v.GetEntityIndex then
                v = v:GetClassname() .. "#" .. v:GetEntityIndex()
            end
            table.insert(parts, m .. "=" .. tostring(v))
        end
    end
    return table.concat(parts, " ")
end

Convars:RegisterCommand("hlp_phys", function(_, ...)
    for _, spec in ipairs({ ... }) do
        for _, e in ipairs(targets(spec)) do
            emit("HLPPHYS", "t=" .. f2(Time()) .. " " .. physLine(e))
        end
    end
end, "HM-28: one line of physics state per entity", 0)

local track = { hz = 0, next = 0, specs = {} }

Convars:RegisterCommand("hlp_track", function(_, hz, ...)
    track.hz = tonumber(hz) or 0
    track.specs = { ... }
    track.next = 0
    emit("HLPTRACK", "hz=" .. track.hz .. " n=" .. #track.specs)
end, "HM-28: print physics state of entities several times a second", 0)

local function trackTick(now)
    if track.hz <= 0 or now < track.next then
        return
    end
    track.next = now + 1 / track.hz
    for _, spec in ipairs(track.specs) do
        for _, e in ipairs(targets(spec)) do
            emit("HLPTR", "t=" .. f2(now) .. " " .. physLine(e))
        end
    end
end

-- hlp_spawnprop <name> <model> <x> <y> <z> [yaw] [class]
Convars:RegisterCommand("hlp_spawnprop", function(_, name, model, x, y, z, yaw, class)
    local kv = {
        targetname = name,
        model = model,
        origin = string.format("%s %s %s", x, y, z),
        angles = "0 " .. (tonumber(yaw) or 0) .. " 0",
    }
    local e = SpawnEntityFromTableSynchronous(class or "prop_physics", kv)
    if valid(e) then
        emit("HLPSPAWN", label(e) .. " pos=" .. v3(e:GetAbsOrigin()))
    else
        emit("HLPERR", "what=spawnprop name=" .. tostring(name))
    end
end, "HM-28: spawn a physics prop", 0)

-- hlp_set <ent> <x> <y> <z> [pitch yaw roll]
Convars:RegisterCommand("hlp_set", function(_, name, x, y, z, p, yw, r)
    local e = byName(name)
    if e == nil then
        emit("HLPERR", "what=set name=" .. tostring(name))
        return
    end
    e:SetAbsOrigin(Vector(tonumber(x), tonumber(y), tonumber(z)))
    if p ~= nil then
        e:SetAngles(tonumber(p), tonumber(yw), tonumber(r))
    end
    emit("HLPSET", "t=" .. f2(Time()) .. " " .. physLine(e))
end, "HM-28: place an entity", 0)

-- hlp_vel <ent> <vx> <vy> <vz> [method]: sets velocity with SetVelocity (or
-- the named method, for example ApplyAbsVelocityImpulse).
Convars:RegisterCommand("hlp_vel", function(_, name, x, y, z, method)
    local e = byName(name)
    if e == nil then
        emit("HLPERR", "what=vel name=" .. tostring(name))
        return
    end
    method = method or "SetVelocity"
    local ok, err = try(e, method, Vector(tonumber(x), tonumber(y), tonumber(z)))
    emit("HLPVEL", "t=" .. f2(Time()) .. " method=" .. method .. " ok=" .. tostring(ok) .. " err=" .. tostring(err)
        .. " " .. physLine(e))
end, "HM-28: give an entity a velocity", 0)

-- hlp_sweep <ent> <x0> <y0> <z0> <x1> <y1> <z1> <seconds>: moves the entity
-- with SetAbsOrigin every frame from one point to another (a client copy of a
-- prop the host moves).
local sweeps = {}

Convars:RegisterCommand("hlp_sweep", function(_, name, x0, y0, z0, x1, y1, z1, secs)
    local e = byName(name)
    if e == nil then
        emit("HLPERR", "what=sweep name=" .. tostring(name))
        return
    end
    sweeps[name] = {
        e = e,
        a = Vector(tonumber(x0), tonumber(y0), tonumber(z0)),
        b = Vector(tonumber(x1), tonumber(y1), tonumber(z1)),
        t0 = Time(),
        len = tonumber(secs) or 2,
    }
    emit("HLPSWEEP", "t=" .. f2(Time()) .. " name=" .. name)
end, "HM-28: move an entity along a line with SetAbsOrigin each frame", 0)

local function sweepTick(now)
    for name, s in pairs(sweeps) do
        if not valid(s.e) then
            sweeps[name] = nil
        else
            local f = (now - s.t0) / s.len
            if f >= 1 then
                f = 1
                sweeps[name] = nil
                emit("HLPSWEEPDONE", "t=" .. f2(now) .. " name=" .. name)
            end
            s.e:SetAbsOrigin(s.a + (s.b - s.a) * f)
        end
    end
end

---------------------------------------------------------------------------
-- Cost of many props

-- hlp_bench <class> <n> <reps> <what>: reads (origin, angles, velocity) or
-- writes (SetAbsOrigin and SetAngles to the same values) n props of a class,
-- reps times in this one call. This Lua has no wall clock (os.clock is
-- missing), so it prints a line before and after and the console log's
-- arrival times give the cost; reps are chosen to take seconds.
Convars:RegisterCommand("hlp_bench", function(_, class, n, reps, what)
    n = tonumber(n) or 30
    reps = tonumber(reps) or 100
    what = what or "read"
    local all = Entities:FindAllByClassname(class or "prop_physics")
    local list = {}
    for i = 1, math.min(n, #all) do
        list[i] = all[i]
    end
    local pos, ang = {}, {}
    for i, e in ipairs(list) do
        pos[i] = e:GetAbsOrigin()
        ang[i] = e:GetAngles()
    end
    emit("HLPBENCHSTART", "class=" .. tostring(class) .. " props=" .. #list .. " reps=" .. reps .. " what=" .. what
        .. " clock=" .. tostring(clock()))
    if what == "read" then
        for _ = 1, reps do
            for i, e in ipairs(list) do
                pos[i] = e:GetAbsOrigin()
                ang[i] = e:GetAngles()
                local _ = e:GetVelocity()
                local _ = e:GetAngularVelocity()
            end
        end
    elseif what == "write" then
        for _ = 1, reps do
            for i, e in ipairs(list) do
                e:SetAbsOrigin(pos[i])
                e:SetAngles(ang[i].x, ang[i].y, ang[i].z)
            end
        end
    end
    emit("HLPBENCHEND", "class=" .. tostring(class) .. " props=" .. #list .. " reps=" .. reps .. " what=" .. what
        .. " clock=" .. tostring(clock()))
end, "HM-28: time reading and moving many props", 0)

-- hlp_globals <filter>: global functions whose names hold the filter.
Convars:RegisterCommand("hlp_globals", function(_, filter)
    local names = {}
    for k, v in pairs(_G) do
        if type(v) == "function" and type(k) == "string"
            and (filter == nil or string.find(string.lower(k), string.lower(filter), 1, true)) then
            table.insert(names, k)
        end
    end
    table.sort(names)
    emit("HLPGLOBALS", "filter=" .. tostring(filter) .. " fns=" .. table.concat(names, ","))
end, "HM-28: list global functions", 0)

-- hlp_moving <class>: how many entities of a class are moving (speed > 1).
Convars:RegisterCommand("hlp_moving", function(_, class)
    local all = Entities:FindAllByClassname(class or "prop_physics")
    local moving = 0
    for _, e in ipairs(all) do
        local v = get(e, "GetVelocity")
        if v ~= nil and v:Length() > 1 then
            moving = moving + 1
            emit("HLPMOVING", physLine(e))
        end
    end
    emit("HLPMOVINGDONE", "class=" .. tostring(class) .. " n=" .. #all .. " moving=" .. moving)
end, "HM-28: list moving props of a class", 0)

---------------------------------------------------------------------------
-- The frame think

thisEntity:SetContextThink("hlp_think", function()
    local now = Time()
    local ok, err = pcall(sweepTick, now)
    if not ok then
        emit("HLPERR", "what=sweep err=" .. tostring(err))
        sweeps = {}
    end
    ok, err = pcall(trackTick, now)
    if not ok then
        emit("HLPERR", "what=track err=" .. tostring(err))
        track.hz = 0
    end
    return 0
end, 0)

emit("HLPHELLO", "map=" .. tostring(GetMapName and GetMapName() or "?"))
