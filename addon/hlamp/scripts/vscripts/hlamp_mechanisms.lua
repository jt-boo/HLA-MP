-- HLA-MP: puzzles, a module of hlamp_main.lua (P-5).
--
-- What it holds: puzzles (HM-33: holo hacking plugs, the Combine console,
-- the wire puzzle's paths, wheels and handles, and Combine fences, HM-92),
-- each one STATE the host owns, and the shared world's per-entity console
-- commands that follow them in the old layout: hlamp_wset (the host's state
-- replayed), hlamp_wmove, hlamp_wspawn (with spawnAs and the template
-- wiring a client's copy fires, HM-116, HM-117), hlamp_wdo, hlamp_whook and
-- hlamp_winfo. It hands spawnAs on to the modules after it.
-- hlamp_puzzles.lua is a research probe, not this.
--
-- hlamp_main.lua loads it near its end with DoIncludeScript into its own
-- scope, every time hlamp_main starts (docs/research/lua-modules.md), so it
-- sees the same HLAMP table. It can't see hlamp_main.lua's locals: the
-- helpers it uses come through S, below.

local S = HLAMP
local emit = S.emit
local valid = S.valid
local has = S.has
local fire = S.fire
local fmt = S.fmt
local transformOf = S.transformOf
local hookOut = S.hookOut
local mapName = S.mapName
local health = S.health
local W = S.W
local by = S.by
local playerPoints = S.playerPoints
local assign = S.assign
local TOUCH = S.TOUCH
local PRESS_MERGE = S.PRESS_MERGE
local WF_OPEN = S.WF_OPEN
local WF_LOCKED = S.WF_LOCKED
local WF_SOLVED = S.WF_SOLVED
local WF_ON = S.WF_ON
local WF_REMOVED = S.WF_REMOVED
local WF_BROKEN = S.WF_BROKEN

---------------------------------------------------------------------------
-- Puzzles (HM-33; docs/research/puzzles-and-physics.md, "As built (HM-33)").
--
-- Each puzzle is STATE the host owns, never an event: solved (SOLVED), a
-- wire path powered (ON), a wheel's or handle's turn (`count`, in
-- thousandths). A game applies the host's state only when its own puzzle
-- isn't already that way, and then fires the puzzle's own output once, so
-- the map's wiring (the locker, the door, the tunnel, the roller door) does
-- the rest in every game. A duplicate, a late copy, a repair or a late
-- joiner's snapshot fires nothing twice, and a puzzle a client already
-- solved by its own play is left alone. The puzzle's own outputs are read
-- to know its local state (`w.puz`); a change our player made is reported
-- (WEVENT, WPROG), which on a client is a request the host checks.
--
-- Kinds: holo hacking plugs (OnHackSuccess; a plug next to a crafting
-- station is per player and left alone), the Combine console (OnCompleted),
-- the wire puzzle's paths (OnPowerOn / OnPowerOff), wheels and handles
-- (prop_animinteractable: OnCompletionA, and their turn, read from the
-- cycle and replayed with SetCompletionValue and the Position output that
-- drives what they move).
--
-- In a do-block: the main chunk may hold at most 200 locals at once.
do
local PUZZLES = {
    info_hlvr_holo_hacking_plug = { kind = "hack", outs = { "OnHackSuccess" } },
    item_combine_console = { kind = "console", outs = { "OnCompleted" } },
    info_hlvr_toner_path = { kind = "path", outs = { "OnPowerOn", "OnPowerOff" } },
    prop_animinteractable = { kind = "handle", outs = { "OnCompletionA" } },
    func_combine_barrier = { kind = "fence", outs = {} }, -- HM-92
    point_grabbable = { kind = "aim", outs = {} }, -- HM-361
}
local SOLVED_OUT = { hack = "OnHackSuccess", console = "OnCompleted", handle = "OnCompletionA" }
local CRAFTING_NEAR = 256 -- units: a hacking plug this close to a crafting station is the station's (per player)
local PUZZLE_NEAR = 192   -- units: our player this close to a plug, console or handle is the one playing it
local PATH_NEAR = 2048    -- units: a wire path's power changes when our player turns a junction this close
local PROG_STEP = 0.01    -- a handle's turn must change this much (0 to 1) to be reported
local PROG_GRACE = 0.5    -- seconds a replayed turn may take before our own look counts again
local HANDLE_MAX = 0.999 -- the furthest a handle is set: at 1 its cycle wraps to 0
local PROG_WAIT = 3.0     -- seconds a client keeps its player's turn while the host's state catches up
S.FENCE_GRACE = 2.0 -- seconds a client's own fence change waits for the host's same change

-- A handle's turn, 0 to 1. The cycle wraps to 0 at the end (1 reads 0).
local function handleProg(e, puz)
    local ok, c = pcall(function() return e:GetCycle() end)
    if not ok or type(c) ~= "number" then
        return puz.prog
    end
    if c < 0.005 and (puz.prog or 0) > 0.5 then
        return 1
    end
    return math.max(0, math.min(1, c))
end
S.handleProg = handleProg

-- HM-361: a grab point that aims something (a1_intro_world's tripod
-- camera: a hand moves the point_grabbable `205_2724_grabcam`, and the
-- point_aimat beside it turns the camera toward a target that rides the
-- grab point). Its "turn" is the aimer's yaw, 0 to 1 of a whole turn, and
-- it is set by turning the grab point about the aimer (probe: moving the
-- grab point turned the aimer and the camera within a second). Only the
-- yaw is shared; a grab point with no point_aimat within AIM_NEAR is left
-- each game's own.
local AIM_NEAR = 64 -- units: the point_aimat a grab point steers

local function aimerOf(e)
    -- Every point_aimat by class (a search within a radius found none in
    -- the two-game run: a point entity has no bounds to search by).
    local best, bestD = nil, nil
    local a = Entities:FindByClassname(nil, "point_aimat")
    while a ~= nil do
        local d = (a:GetAbsOrigin() - e:GetAbsOrigin()):Length()
        if d <= AIM_NEAR and (bestD == nil or d < bestD) then
            best, bestD = a, d
        end
        a = Entities:FindByClassname(a, "point_aimat")
    end
    return best
end

-- The yaw (degrees) as a turn, 0 to 1 (1 itself reads 0).
local function yawTurn(yaw)
    return ((yaw % 360) + 360) % 360 / 360
end
S.yawTurn = yawTurn

-- How far apart two turns are; an aim wraps round (0.99 is next to 0.01).
local function turnGap(p, a, b)
    local d = math.abs((a or 0) - (b or 0))
    if p.kind == "aim" then
        d = math.min(d, 1 - d)
    end
    return d
end
S.turnGap = turnGap

local function aimProg(p)
    local a = p.aimer
    local ok, ang = pcall(function() return a:GetAnglesAsVector() end)
    if not valid(a) or not ok or ang == nil then
        return p.prog
    end
    return yawTurn(ang.y)
end

-- Turns grab point e about its aimer so the aimer turns to v (0 to 1).
local function turnAim(e, p, v)
    local a = p.aimer
    local cur = aimProg(p)
    if not valid(a) or not valid(e) or cur == nil then
        return
    end
    local deg = ((v - cur) * 360 + 540) % 360 - 180
    if math.abs(deg) < 0.01 then
        return
    end
    local r = math.rad(deg)
    local c, s = math.cos(r), math.sin(r)
    local pivot = a:GetAbsOrigin()
    local o = e:GetAbsOrigin()
    local dx, dy = o.x - pivot.x, o.y - pivot.y
    e:SetAbsOrigin(Vector(pivot.x + dx * c - dy * s, pivot.y + dx * s + dy * c, o.z))
    local ang = e:GetAnglesAsVector()
    e:SetAngles(ang.x, ang.y + deg, ang.z)
end

-- A turning puzzle's turn now, 0 to 1: a handle's or an aim's.
local function turnOf(e, p)
    if p.kind == "aim" then
        return aimProg(p)
    end
    return handleProg(e, p)
end
S.turnOf = turnOf

-- Turns a turning puzzle to v in this game, as a hand would.
local function turnTo(e, p, v, act)
    if p.kind == "aim" then
        turnAim(e, p, v)
    else
        S.turnHandle(e, v, act)
    end
end

-- HM-119: the turn WINFO gives, in thousandths: a handle's as its game
-- shows it now (HM-118), another puzzle's last recorded one, and the cycle
-- of every prop_animinteractable the addon keeps no puzzle for, so the
-- chapter run compares every shared handle's turn, not only known ones.
function S.winfoProg(w, id, e)
    local p = w.puz and w.puz[id]
    if p then
        local v = ((p.kind == "handle" or p.kind == "aim") and valid(e)) and turnOf(e, p) or nil
        if type(v) ~= "number" then
            v = p.prog or 0
        end
        return math.floor(v * 1000 + 0.5)
    end
    if valid(e) then
        local ok, class = pcall(function() return e:GetClassname() end)
        if ok and class == "prop_animinteractable" then
            local v = handleProg(e, {})
            if type(v) == "number" then
                return math.floor(v * 1000 + 0.5)
            end
        end
    end
    return "-"
end

-- HM-118: a client's copy of a handle holds what it is set to. With its
-- return to completion on (a wheel that springs back, the two-handed lift
-- that settles where its own outputs say), the client's copy would run
-- back by itself while the host's state said otherwise (and, with its
-- player close by, ask the host to turn there). The turn is the host's
-- state, so a client's game turns its return off; the map's own inputs
-- that change it (SetReturnToCompletionAmount, EnableReturnToCompletion)
-- then change nothing that shows, and an Enable that slips through is
-- turned off again at the next look that sees the copy move by itself.
local function holdHandle(w, e)
    if w.role == "client" then
        fire(e, "DisableReturnToCompletion")
    end
end

-- Whether our player is within `r` units of entity e.
local function playerNear(e, r)
    local okC, c = pcall(function() return e:GetCenter() end)
    if not okC then
        return false
    end
    for _, at in ipairs(playerPoints()) do
        if (at - c):Length() <= r then
            return true
        end
    end
    return false
end

-- Who changed a puzzle in this game: the output's activator, or our player
-- close by (a hack, a junction or a crank is played by hand; its outputs
-- don't always name the player).
local function puzzleBy(w, id, e, params)
    if by(params, id) == "player" then
        return "player"
    end
    if S.justMoved() then
        return "world" -- HM-59: a teleport landed next to it
    end
    local p = w.puz[id]
    return playerNear(e, (p and p.kind == "path") and PATH_NEAR or PUZZLE_NEAR) and "player" or "world"
end

-- Stops a hacking plug whose solve was replayed here (the host's, or a
-- client's on the host): its trigger is what a multitool starts a hack on,
-- so without it the solved plug can't be hacked again (gate check: only a
-- real multitool shows it).
local function stopPlug(e)
    local okN, name = pcall(function() return e:GetName() end)
    local found = nil
    if okN and name ~= nil and name ~= "" then
        found = Entities:FindByName(nil, name .. "_trigger")
    end
    if not valid(found) then
        local ok, list = pcall(Entities.FindAllByClassnameWithin, Entities,
            "hlvr_holo_hacking_plug_trigger", e:GetAbsOrigin(), 64)
        found = ok and list and list[1] or nil
    end
    fire(e, "Disable")
    if valid(found) then
        fire(found, "Disable")
        fire(found, "Kill")
        return true
    end
    return false
end

-- A puzzle's output fired in this game: its local state changes. Fired by
-- a replay (or a repeat of what it already shows) it changes nothing and
-- nothing is reported; otherwise it is reported.
local function puzzleOutput(w, id, out, params)
    local p = w.puz[id]
    local e = w.byId[id]
    if p == nil or not valid(e) then
        return
    end
    if out == "OnPowerOn" or out == "OnPowerOff" then
        local on = out == "OnPowerOn"
        if p.on == on then
            return
        end
        p.on = on
    else
        if p.solved then
            return
        end
        -- HM-118: a handle's turn stays what its looks read (it was set
        -- to 1 here, and a wheel that ran back to 0.002 then read as 1, its
        -- cycle's wrap, while the host's state had its true turn).
        p.solved = true
        -- HM-117: a client's copy of a template's puzzle has none of the
        -- map's wiring: solved by our player's own hand (the engine fired
        -- the output, not the addon), it fires its template's wiring here,
        -- as the host's state, coming after, finds it solved and fires
        -- nothing (a2_train_yard's console: its lever and handle).
        S.fireWires(e, out, params and params.activator or nil, nil)
    end
    if w.replaying then
        return
    end
    emit("WEVENT", { { "id", id }, { "out", out }, { "by", puzzleBy(w, id, e, params) } })
end

-- Where the crafting stations are (a hacking plug next to one is per player).
S.craftingStations = function(w)
    local stations = {}
    for id, e in pairs(w.byId) do
        if string.sub(w.classOf[id] or "", 1, 26) == "prop_hlvr_crafting_station" and valid(e) then
            table.insert(stations, e:GetAbsOrigin())
        end
    end
    return stations
end

-- Combine fences (HM-92). A fence is on or off: STATE the host owns (ON),
-- like a wire path. VScript can't read whether a fence is on, nor see the
-- inputs it gets, so each game keeps its fences' state itself: how the map
-- starts each one, then every output wired to it (S.MAP_KEYS.fences: a
-- relay's OnTrigger in every campaign map) as it fires in this game, and
-- every input this addon sends it. The host reports each change (WEVENT
-- OnFenceOn / OnFenceOff, by=world: the map's logic did it); a client's
-- game turns its fence the host's way (Enable / Disable). A client's own
-- logic (its copy of the relay) may change its fence first: if the host's
-- same change hasn't come within FENCE_GRACE seconds it is reported as
-- local drift, which the app puts back.

-- A fence's state changed in this game (`on`), by its map's logic.
S.fenceSet = function(w, id, p, on)
    if p.on == on then
        return
    end
    p.on = on
    if w.replaying then
        return -- the host's state, replayed: its logic runs here too
    end
    if w.role == "host" then
        p.sent = on
        emit("WEVENT", { { "id", id }, { "out", on and "OnFenceOn" or "OnFenceOff" }, { "by", "world" } })
        return
    end
    local known = w.known[id] or { flags = 0 }
    p.drift = (has(known.flags, WF_ON) ~= on) and (Time() + S.FENCE_GRACE) or nil
end

-- One of the fence's feeds fired in this game: on, off or over, now or
-- after its delay.
S.fenceFeed = function(w, id, mode, delay)
    local p = w.puz and w.puz[id]
    if p == nil or p.kind ~= "fence" then
        return
    end
    if delay > 0 then
        table.insert(p.due, { at = Time() + delay, mode = mode, replaying = w.replaying })
        return
    end
    local on = (mode == "on") or (mode == "toggle" and not p.on)
    S.fenceSet(w, id, p, on)
end

-- Sets up a fence: its start, and a hook on each output wired to it.
S.setupFence = function(w, id, e, p)
    local row = S.fenceRow(e)
    p.on = (row == nil) or row.on -- a fence no row names: on, as maps start them
    p.row = row ~= nil
    p.due = {}
    w.fenceHooks = w.fenceHooks or {}
    for _, f in ipairs(row and row.feeds or {}) do
        local srcs = Entities:FindAllByName(f.src) or {}
        for _, src in ipairs(srcs) do
            -- Once per fence, source and output: a fence set up again (a
            -- template's, HM-47) must not count a toggle twice.
            local key = id .. " " .. src:GetEntityIndex() .. " " .. f.out .. " " .. f.mode
            if not w.fenceHooks[key] then
                w.fenceHooks[key] = true
                local mode, delay = f.mode, f.delay
                hookOut(w, src, f.out, function() S.fenceFeed(w, id, mode, delay) end)
            end
        end
    end
end

-- One look at a fence: a feed's delay run out; the host's first report of
-- it (how the map started it); a client's own change the host never made.
S.fenceLook = function(w, id, e, p)
    if #p.due > 0 then
        local keep = {}
        for _, d in ipairs(p.due) do
            if Time() >= d.at then
                local was = w.replaying
                w.replaying = d.replaying
                S.fenceSet(w, id, p, (d.mode == "on") or (d.mode == "toggle" and not p.on))
                w.replaying = was
            else
                table.insert(keep, d)
            end
        end
        p.due = keep
    end
    if w.role == "host" then
        if p.sent ~= p.on then
            p.sent = p.on
            emit("WEVENT", { { "id", id }, { "out", p.on and "OnFenceOn" or "OnFenceOff" }, { "by", "world" } })
        end
        return
    end
    if p.drift ~= nil and Time() >= p.drift then
        p.drift = nil
        local known = w.known[id] or { flags = 0 }
        if has(known.flags, WF_ON) ~= p.on then
            emit("WEVENT", { { "id", id }, { "out", p.on and "OnFenceOn" or "OnFenceOff" }, { "by", "world" } })
        end
    end
end

-- Sets up one shared entity as a puzzle, if it is one (at ready, and
-- HM-47: for one given its id later). Adds to counts.
S.setupPuzzle = function(w, id, e, stations, counts)
    local spec = PUZZLES[w.classOf[id] or ""]
    if spec == nil then
        return
    end
    local mine = false
    if spec.kind == "hack" then
        for _, at in ipairs(stations) do
            if (e:GetAbsOrigin() - at):Length() <= CRAFTING_NEAR then
                mine = true
            end
        end
    end
    if mine then
        counts.own = counts.own + 1 -- the crafting station's: per player
        return
    end
    local aimer = nil
    if spec.kind == "aim" then
        aimer = aimerOf(e)
        if aimer == nil then
            return -- HM-361: it steers nothing: each game's own
        end
    end
    local p = { kind = spec.kind, solved = false, on = false, prog = 0, grace = 0, aimer = aimer }
    w.puz[id] = p
    if spec.kind == "aim" then
        -- HM-361: where it aims at load is the host's state from the start,
        -- or a client would turn its camera to 0 (as HM-118's levers).
        p.prog = aimProg(p) or 0
        p.start = w.role == "host"
    end
    if spec.kind == "handle" then
        p.prog = handleProg(e, p)
        holdHandle(w, e)
        -- HM-118: a handle the map starts part way (a2_train_yard's levers
        -- at 350 and 1000) is that turn in the host's state from the start:
        -- it was 0 there, and the repair turned every client's lever to 0
        -- while the host's stood at 350 (HM-112). Sent at the first look,
        -- after WREADY (the app drops world reports before it).
        p.start = w.role == "host" and p.prog >= PROG_STEP
    end
    for _, out in ipairs(spec.outs) do
        hookOut(w, e, out, function(params) puzzleOutput(w, id, out, params) end)
    end
    if spec.kind == "fence" then
        S.setupFence(w, id, e, p)
    end
    counts[spec.kind] = counts[spec.kind] + 1
end

-- Sets up the puzzles once the ids are known (both roles).
local function setupPuzzles(w)
    w.puz = {}
    local stations = S.craftingStations(w)
    local counts = { hack = 0, console = 0, path = 0, handle = 0, fence = 0, aim = 0, own = 0 }
    for id, e in pairs(w.byId) do
        S.setupPuzzle(w, id, e, stations, counts)
    end
    emit("WPUZZLES", { { "hacks", counts.hack }, { "consoles", counts.console },
        { "paths", counts.path }, { "handles", counts.handle }, { "fences", counts.fence },
        { "aims", counts.aim }, { "per_player", counts.own } })
end
S.setupPuzzles = setupPuzzles

-- HM-47: an entity given its id after the addon became ready (the host's
-- spawn, hlamp_wid; a client's copy of it, hlamp_wspawn; one the desync
-- repair made again) gets the same doors, buttons, triggers and puzzle
-- set-up as a listed one, once per entity. Found when a crank wheel a
-- template made after a level change was shared only as a spawn: turning
-- it changed nothing in the host's state. Answers WLATE id=<id>
-- class=<c> kinds=<door,button,trigger,puzzle or ->.
S.setupLate = function(w, id, e)
    if not w.ready or w.setUp == nil or w.setUp[e] then
        return
    end
    w.setUp[e] = true
    local n = { doors = 0, buttons = 0, triggers = 0, feeds = 0 }
    S.setupKind(w, id, e, S.feedOutputs(w), n)
    local counts = { hack = 0, console = 0, path = 0, handle = 0, fence = 0, aim = 0, own = 0 }
    if w.puz ~= nil then
        w.puz[id] = nil
        S.setupPuzzle(w, id, e, S.craftingStations(w), counts)
    end
    local kinds = {}
    if n.doors > 0 then table.insert(kinds, "door") end
    if n.buttons > 0 then table.insert(kinds, "button") end
    if n.triggers > 0 then table.insert(kinds, "trigger") end
    if w.puz ~= nil and w.puz[id] ~= nil then table.insert(kinds, "puzzle") end
    if #kinds > 0 then
        emit("WLATE", { { "id", id }, { "class", w.classOf[id] or "-" },
            { "kinds", table.concat(kinds, ",") } })
    end
end

-- Turns a handle to `v` (0 to 1) in this game, as a hand would: the handle
-- itself, then its Position output, which drives what it moves (a roller
-- door's SetPosition).
local function turnHandle(e, v, act)
    -- Never quite 1: at 1 the cycle wraps to 0 (HM-33 runs).
    fire(e, "SetCompletionValue", string.format("%.3f", math.min(v, HANDLE_MAX)))
    S.fireOut(e, "Position", act, string.format("%.3f", v))
end
S.turnHandle = turnHandle

-- Applies the host's state of a puzzle here, only where ours differs.
local function applyPuzzle(w, id, e, flags, count, force)
    local p = w.puz[id]
    if SOLVED_OUT[p.kind] ~= nil and has(flags, WF_SOLVED) and not p.solved then
        p.solved = true
        if p.kind == "handle" then
            p.prog = 1
            p.grace = Time() + PROG_GRACE
            turnHandle(e, 1, nil)
        end
        S.fireOut(e, SOLVED_OUT[p.kind], nil, nil)
        if p.kind == "hack" then
            p.stopped = stopPlug(e)
        end
    end
    if p.kind == "fence" and (force or has(flags, WF_ON) ~= p.on) then
        -- HM-92: the host's fence state; the input that gives it from
        -- either state.
        p.on = has(flags, WF_ON)
        p.drift = nil
        fire(e, p.on and "Enable" or "Disable")
    end
    if p.kind == "path" and has(flags, WF_ON) ~= p.on then
        p.on = has(flags, WF_ON)
        S.fireOut(e, p.on and "OnPowerOn" or "OnPowerOff", nil, nil)
    end
    -- HM-118: done or not. A handle still turns once done (a wheel springs
    -- back, the lift settles or is let down), and the host's turn is the
    -- state either way: before, a done handle kept the 1 its solve gave it
    -- here while the host's ran back (the lift's 900, the shotgun bar's
    -- wheel's 2 to 7), and the repair could not put it right.
    if p.kind == "handle" or p.kind == "aim" then -- HM-361: an aim turns as a handle does
        if p.kind == "handle" then
            holdHandle(w, e)
        end
        local v = math.max(0, math.min(1000, count or 0)) / 1000
        if not force and p.want ~= nil and Time() < (p.wantUntil or 0) then
            -- A client keeps the turn its player made until the host's state
            -- has it: the host's game turns there in steps, and its earlier
            -- steps must not turn ours back.
            if turnGap(p, v, p.want) <= PROG_STEP then
                p.want = nil
            end
            return
        end
        p.want = nil
        if force or turnGap(p, v, p.prog) > PROG_STEP / 2 then
            p.prog = v
            p.grace = Time() + PROG_GRACE
            p.turns = (p.turns or 0) + 1
            p.lastTurn = string.format("%.3f%s@%.1f", v, force and "f" or "", Time())
            turnTo(e, p, v, nil)
        end
    end
end
S.applyPuzzle = applyPuzzle

-- One look at a handle: its turn, reported when our game turned it (the
-- host: every change; a client: a change it didn't replay). HM-118: done
-- or not, since a done handle still turns (its return to completion).
local function puzzleLook(w, id, e, p)
    if p.kind == "fence" then
        S.fenceLook(w, id, e, p)
        return
    end
    if p.kind ~= "handle" and p.kind ~= "aim" then
        return
    end
    if p.start then
        p.start = nil
        emit("WPROG", { { "id", id }, { "value", math.floor((p.prog or 0) * 1000 + 0.5) % 1000 }, { "by", "world" } })
    end
    local v = turnOf(e, p)
    if v == nil or turnGap(p, v, p.prog) < PROG_STEP then
        return
    end
    if Time() < (p.grace or 0) then
        return -- a replayed turn still on its way
    end
    p.prog = v
    local who = puzzleBy(w, id, e, nil)
    if who ~= "player" and p.kind == "handle" then
        holdHandle(w, e) -- a client's copy moved by itself: its return back on?
    end
    if w.role == "client" and who == "player" then
        p.want, p.wantUntil = v, Time() + PROG_WAIT
    end
    emit("WPROG", { { "id", id }, { "value", math.floor(v * 1000 + 0.5) }, { "by", who } })
end
S.puzzleLook = puzzleLook

-- Host: a client's request on a puzzle, done in our game as the player
-- would: a solve fires the output (and stops a plug, whose own hack never
-- ran here); a turn turns the handle. HM-110: that player's stand-in is
-- the activator.
local function puzzleRequest(w, id, e, what, arg, slot)
    local p = w.puz[id]
    if what == "progress" then
        local v = math.max(0, math.min(1000, tonumber(arg) or 0)) / 1000
        turnTo(e, p, v, S.standIn(slot))
        return
    end
    S.fireFor(w, e, arg, slot)
    if p.kind == "hack" and arg == "OnHackSuccess" then
        p.stopped = stopPlug(e)
    end
end
S.puzzleRequest = puzzleRequest
end -- puzzles

-- hlamp_wset <id> <flags> <hp|-> <count> <x y z pitch yaw roll|-> [force]:
-- the host's state for an entity, replayed here. It becomes the entity's
-- known state, so it is not reported back. `count` is a button's presses
-- (each new one replayed once), the transform where a door stopped (HM-30).
-- With `force` (HM-41: local drift, or a refused request) every part is
-- applied again, since the game may differ from the state last recorded.
Convars:RegisterCommand("hlamp_wset", function(_, idText, flagsText, hpText, countText, ...)
    local w = W()
    local id = tonumber(idText)
    local flags = tonumber(flagsText) or 0
    local hp = tonumber(hpText)
    local count = tonumber(countText) or 0
    if id == nil then
        return
    end
    local more = { ... }
    local rest, forceText = nil, more[1]
    if more[1] ~= nil and more[1] ~= "-" then
        rest = { tonumber(more[1]), tonumber(more[2]), tonumber(more[3]),
            tonumber(more[4]), tonumber(more[5]), tonumber(more[6]) }
        if rest[6] == nil then
            rest = nil
        end
        forceText = more[7]
    else
        forceText = more[2]
    end
    local old = w.known[id] or { flags = 0 }
    local force = forceText == "force"
    w.known[id] = { flags = flags, hp = hp }
    local e = w.byId[id]
    if not valid(e) then
        if has(flags, WF_REMOVED) and w.weapon ~= nil and w.weapon[id] ~= nil then
            -- HM-111: a found weapon our game lost by itself (drift), which
            -- someone took meanwhile: ours too, as if it had still been here.
            if w.weaponWait ~= nil then
                w.weaponWait[id] = nil
            end
            S.weaponFromHost(w, id)
        end
        return
    end
    w.replaying = true
    local ok, err = pcall(function()
        -- With force (HM-40's repair) an entity the host has gone is removed
        -- even if this game was told so before and kept it.
        if w.role == "client" and has(flags, WF_BROKEN) and not has(old.flags, WF_BROKEN)
            and S.isNade(w.classOf[id]) then
            S.nadeBoom(w, id, e, rest) -- HM-113: the host's grenade exploded
            if not has(flags, WF_REMOVED) then
                w.gone[id] = true
                w.byId[id] = nil
                if w.prop ~= nil then
                    w.prop[id] = nil
                end
                UTIL_Remove(e)
                return
            end
        end
        if has(flags, WF_REMOVED) and (force or not has(old.flags, WF_REMOVED)) then
            w.gone[id] = true
            w.byId[id] = nil
            if w.npc[id] ~= nil or (w.npcDead ~= nil and w.npcDead[id]) then
                -- the host's enemy died (HM-32), unless its health did;
                -- HM-97: a citizen still alive was removed by the map
                S.npcDie(w, id, true)
                -- HM-35: it drops what it carried. HM-113: but what the
                -- host's world has no id for (what a template's enemy
                -- carries) goes: the host's enemy's own, let go, is shared.
                S.dropKids(w, e)
            end
            S.weaponFromHost(w, id) -- HM-91: someone took it; ours too
            UTIL_Remove(e)
            return
        end
        if has(flags, WF_BROKEN) and not has(old.flags, WF_BROKEN) then
            -- A window (func_shatterglass) ignores Break: it is shattered.
            fire(e, w.classOf[id] == "func_shatterglass" and "Shatter" or "Break")
            if w.prop ~= nil and w.prop[id] ~= nil then
                -- A prop breaks here too (its pieces are this game's own);
                -- what is left of it is gone.
                w.gone[id] = true
                w.byId[id] = nil
                w.prop[id] = nil
                return
            end
        end
        if w.door[id] ~= nil then
            S.applyDoor(w, id, e, flags, old.flags, rest, force, count) -- HM-360: count is its side
        else
            if force or has(flags, WF_OPEN) ~= has(old.flags, WF_OPEN) then
                fire(e, has(flags, WF_OPEN) and "Open" or "Close")
            end
            if force or has(flags, WF_LOCKED) ~= has(old.flags, WF_LOCKED) then
                fire(e, has(flags, WF_LOCKED) and "Lock" or "Unlock")
            end
        end
        if w.press[id] ~= nil then
            S.applyPress(w, id, e, count, force)
        end
        if w.puz ~= nil and w.puz[id] ~= nil then
            S.applyPuzzle(w, id, e, flags, count, force) -- HM-33
        end
        if hp ~= nil and w.npc[id] ~= nil and w.role == "client" then
            S.npcHealth(w, id, hp) -- kept above the host's (HM-32)
        elseif hp ~= nil and w.role == "client" and S.barnState ~= nil and S.isBarnacle(w, id) then
            S.barnState(w, id, e, hp) -- HM-353: padded, or dead as the host's
        elseif w.npcDead ~= nil and w.npcDead[id] then
            -- Its death showed already (HM-53): the copy waits, padded, for
            -- the host's removal.
        elseif hp ~= nil and health(e) ~= hp then
            e:SetHealth(hp)
            w.hp[id] = hp
        end
    end)
    w.replaying = false
    if not ok then
        emit("ERROR", { { "where", "wset" }, { "what", err } })
    end
end, "HLA-MP: replay the host's state of an entity", 0)

-- hlamp_wmove <id> <x y z pitch yaw roll>: places an entity where the host
-- has it.
-- A prop (HM-31) another game simulates is frozen here and placed; its
-- velocity <vx vy vz> is kept for a hand-over (our player takes it).
Convars:RegisterCommand("hlamp_wmove", function(_, idText, x, y, z, p, yw, r, vx, vy, vz)
    local w = W()
    local id = tonumber(idText)
    local e = w.byId[id]
    local t = { tonumber(x), tonumber(y), tonumber(z), tonumber(p), tonumber(yw), tonumber(r) }
    if not valid(e) or t[6] == nil then
        return
    end
    if w.role == "client" then
        -- HM-105: still in the enemy's hand in both games: the host's
        -- hand's motion. Otherwise the host's enemy let go of it (HM-77).
        if S.carryFollow(w, id, e, t) then
            w.pos[id] = t
            return
        end
        S.loosenCarried(w, id) -- HM-77: the host's enemy let go of it
    end
    local pr = w.prop and w.prop[id]
    if pr ~= nil and (pr.mode == "mine" or pr.riding) then
        return -- ours to move, or riding a hand
    end
    if pr ~= nil and w.role == "client" and S.stillTied(pr) then
        -- HM-79: a client's copy still held by its constraints is never
        -- frozen and dragged (a nail locked to its hanging board fought
        -- the board's constraints and flung itself away). HM-107: it plays
        -- the host's samples with motion on (a carousel turning, a sign
        -- swinging), set at each and put to sleep there (S.tieFollow).
        -- A sample further off than its constraints let it go is of a prop
        -- that came loose in the host's game before its LOOSE reached us
        -- (S.tieReach): left until hlamp_wloose unties ours.
        if S.tieReach(e, pr, t) then
            w.replaying = true
            S.tieFollow(w, e, pr, t)
            w.replaying = false
            w.pos[id] = t
        end
        return
    end
    w.replaying = true
    local ok, err = pcall(function()
        if pr ~= nil then
            S.followProp(e, pr, t, { tonumber(vx) or 0, tonumber(vy) or 0, tonumber(vz) or 0 })
        else
            e:SetAbsOrigin(Vector(t[1], t[2], t[3]))
            e:SetAngles(t[4], t[5], t[6])
        end
    end)
    w.replaying = false
    if not ok then
        emit("ERROR", { { "where", "wmove" }, { "what", err } })
    end
    w.pos[id] = t
end, "HLA-MP: place an entity where the host has it", 0)

-- HM-47: an entity of our own game with this class and name, within
-- 16 units of t (as the list's matching, docs/research/chapter.md), that
-- has no id yet; or nil.
S.ownUnbound = function(w, class, name, t)
    local ok, list = pcall(Entities.FindAllByName, Entities, name)
    if not ok or list == nil then
        return nil
    end
    local at = Vector(t[1] or 0, t[2] or 0, t[3] or 0)
    for _, e in ipairs(list) do
        if valid(e) and w.idOf[e] == nil and not w.stripped[e] and e:GetClassname() == class
            and (e:GetAbsOrigin() - at):Length() <= 16 then
            return e
        end
    end
    return nil
end

-- HM-116: a client's copy e of a puzzle or button the host's template made
-- (named `name`) gets that template's wiring from S.MAP_KEYS.wires, which
-- S.fireOut fires. A copy has none of the map's connections: a2_drainage's
-- interactive_wheel2, made when the host's relay_install_wheel2 ran its
-- template, turned in the client's game but left its door
-- (2678_4876_verticaldoor_movelinear) shut. Answers WWIRED id=<id>
-- name=<name> wires=<n> when it has any.
S.wireUp = function(w, id, e, name)
    if name == nil or name == "-" or S.MAP_KEYS.wires == nil then
        return
    end
    local map = mapName()
    if S.wireRows == nil or S.wireRows.map ~= map then
        S.wireRows = { map = map, rows = S.keyLines(S.MAP_KEYS.wires[map]) }
    end
    local r = S.wireRows.rows[name]
    if r == nil then
        return
    end
    local wires = {}
    for i = 2, #r do
        local o, target, input, param, delay =
            string.match(r[i], "^([^,]+),([^,]+),([^,]+),([^,]+),([^,]+)$")
        if o ~= nil then
            table.insert(wires, { out = o, target = target, input = input,
                param = param, delay = tonumber(delay) or 0 })
        end
    end
    if #wires == 0 then
        return
    end
    w.wired = w.wired or {}
    w.wired[e] = wires
    emit("WWIRED", { { "id", id }, { "name", name, 128 }, { "wires", #wires } })
end

-- Fires output `out` of e in this game, from activator act with value v
-- (a string, or nil), as the addon replays a puzzle's or button's output:
-- the entity's own connections, and, for a client's copy of a template's
-- entity (S.wireUp), the template's wiring it lacks. A wire with no param
-- passes the output's value, as the map's connection would (a wheel's
-- Position to its door's SetPosition).
S.fireOut = function(e, out, act, v)
    e:FireOutput(out, act, e, v, 0)
    S.fireWires(e, out, act, v)
end

-- HM-117: a puzzle's solved outputs, whose wiring a copy fires once: the
-- addon's replay (S.fireOut) and the copy's own output, played by our
-- player's hand (puzzleOutput), may both come for the same solve.
S.WIRE_ONCE = { OnHackSuccess = true, OnCompleted = true, OnCompletionA = true }

-- Fires the template's wiring (S.wireUp) of output `out` of a client's copy
-- e, if it has any: what the map's connections would do in the host's game.
S.fireWires = function(e, out, act, v)
    local w = W()
    local wires = w ~= nil and w.wired ~= nil and w.wired[e] or nil
    if wires == nil then
        return
    end
    if S.WIRE_ONCE[out] then
        w.wiredOnce = w.wiredOnce or {}
        local done = w.wiredOnce[e] or {}
        if done[out] then
            return
        end
        done[out] = true
        w.wiredOnce[e] = done
    end
    for _, a in ipairs(wires) do
        if a.out == out then
            local p = (a.param == "-") and (v or "") or S.cueParam(a.param)
            if a.target == "!self" then
                pcall(DoEntFireByInstanceHandle, e, a.input, p, a.delay, act, e)
            elseif a.target == "!activator" then
                if valid(act) then
                    pcall(DoEntFireByInstanceHandle, act, a.input, p, a.delay, act, e)
                end
            else
                pcall(DoEntFire, a.target, a.input, p, a.delay, act, e)
            end
        end
    end
end

-- Makes entity `id` of `class` here (the host's spawn, or HM-40's repair of
-- one this game lost): its model and name when known, at transform t. A
-- client's copy of an enemy sleeps, hidden, drawn by a puppet (HM-32).
-- Returns the entity, or nil. reply(e) (if given) is called once with the
-- entity or nil: before spawnAs returns, or, when its model wasn't loaded
-- here yet, once it is made (HM-268).
local SPAWN_WAIT = 5
local finished
local function spawnAs(w, id, class, model, t, name, reply)
    -- HM-47: a client whose own game already made it (its template ran
    -- before its list, the host's after) binds that one, which has the
    -- map's wiring (a crank wheel's Position drives its roller door), rather
    -- than making a second, unwired copy. Not an enemy: a client's own
    -- enemies never think (HM-32).
    if w.role == "client" and name ~= nil and name ~= "-" and S.ownUnbound ~= nil
        and not (S.kindOf ~= nil and S.kindOf(class) ~= nil) then
        local own = S.ownUnbound(w, class, name, t)
        if own ~= nil then
            assign(w, own, id)
            w.known[id] = { flags = 0 }
            emit("WBOUND", { { "id", id }, { "class", class }, { "name", name, 128 } })
            if reply ~= nil then
                reply(own)
            end
            return own
        end
    end
    local kv = {
        origin = string.format("%s %s %s", t[1] or 0, t[2] or 0, t[3] or 0),
        angles = string.format("%s %s %s", t[4] or 0, t[5] or 0, t[6] or 0),
    }
    if model ~= nil and model ~= "-" then
        kv.model = model
    end
    if name ~= nil and name ~= "-" then
        kv.targetname = name
    end
    if class == "item_item_crate" then
        -- HM-48: a crate with no ItemClass deletes itself as it spawns. Its
        -- map's contents when the map names it, else an ammo clip.
        local c = S.keyLines(S.MAP_KEYS.crates[mapName()])[name or ""]
        kv.itemclass = c and c[2] or "item_hlvr_clip_energygun"
        kv.itemcount = c and c[3] or "1"
        kv.crateappearance = c and c[4] or "2"
        kv.ammobalancing_removable = c and c[5] or "1"
    end
    if w.role == "client" and S.kindOf ~= nil and S.kindOf(class) ~= nil then
        kv.sleepstate = "3"
        kv.rendermode = "10"
    end
    -- HM-121: a prop_dynamic_override reads back as prop_dynamic, and a
    -- prop_dynamic of a physics model removes itself within 0.2 s (Lamar's
    -- choreo_bread and choreo_bottle, a template's prop_dynamic_override;
    -- HM-120's slat blinds): made as the override, which stays.
    local made = class == "prop_dynamic" and "prop_dynamic_override" or class
    -- HM-268: one whose model this map hasn't loaded is made once it is
    -- loaded (S.spawnReady). `reply` hears of it then (now, when it is
    -- made now), and a second ask for the same id within SPAWN_WAIT
    -- seconds is left unanswered.
    w.spawning = w.spawning or {}
    if Time() - (w.spawning[id] or -100) < SPAWN_WAIT then
        return nil
    end
    w.spawning[id] = Time()
    local function finish(e)
        w.spawning[id] = nil
        if valid(e) and valid(w.byId[id]) then
            UTIL_Remove(e) -- the id got an entity while this one loaded
            e = nil
        end
        e = finished(w, id, class, name, e)
        if reply ~= nil then
            reply(e)
        end
        return e
    end
    local waiting, now, early = true, false, nil
    w.replaying = true
    S.spawnReady(made, kv, function(late)
        if waiting then
            now, early = true, late
        else
            finish(late)
        end
    end)
    waiting = false
    w.replaying = false
    if now then
        return finish(early)
    end
    return nil
end

-- The rest of spawnAs once entity e (or nil) is made: its id, its guard,
-- its wiring and a grenade's hold. Returns e, or nil.
finished = function(w, id, class, name, e)
    if valid(e) then
        if w.role == "client" and S.guarded(e) then
            S.guard(e)
        end
        assign(w, e, id)
        w.known[id] = { flags = 0 }
        if w.role == "client" then
            S.wireUp(w, id, e, name)
        end
        if w.role == "client" and S.isNade(class) and w.prop ~= nil and w.prop[id] ~= nil then
            -- HM-113: a grenade the host's enemy let go waits frozen where
            -- it was let go for the host's motion (falling by itself, it
            -- left the host's path before the first sample came). A grenade
            -- has no DisableMotion: its body went on falling under the
            -- samples and showed through between them (a run saw two of 57
            -- samples on the floor 500 units off the path), so it is held
            -- on a still anchor of ours, as an enemy holds the one it
            -- carries, and placed there.
            S.setMotion(e, false)
            pcall(S.nadeHold, e)
            w.prop[id].frozen = true
            w.prop[id].nade = true
            w.prop[id].placedAt = Time()
        end
        return e
    end
    return nil
end

-- hlamp_wspawn <id> <class> <model|-> <x y z pitch yaw roll> <name|->: makes
-- an entity the host's game made. Answers WSPAWNED id=<id> ok=<0|1>.
Convars:RegisterCommand("hlamp_wspawn", function(_, idText, class, model, x, y, z, p, yw, r, name)
    local w = W()
    local id = tonumber(idText)
    if id == nil or class == nil then
        return
    end
    local t = { tonumber(x) or 0, tonumber(y) or 0, tonumber(z) or 0,
        tonumber(p) or 0, tonumber(yw) or 0, tonumber(r) or 0 }
    spawnAs(w, id, class, model, t, name, function(e)
        emit("WSPAWNED", { { "id", id }, { "ok", valid(e) and 1 or 0 } })
    end)
end, "HLA-MP: make an entity the host's game made", 0)

-- hlamp_wdo <id> remove | fire <output> [slot] | damage <n> | progress
-- <thousandths>: the host
-- applies a client's request in its own game. Not a replay: what changes is
-- reported as usual, and goes to everyone. A door's OnOpen or OnClose is
-- done with its Open or Close input (a locked door stays shut; HM-360:
-- OnOpenCcw and OnOpenCw open it the way the client's turned); a touch on
-- a trigger is checked first (touchRequest); anything else fires the output
-- with the asking player's stand-in as its activator (HM-30, HM-110).
Convars:RegisterCommand("hlamp_wdo", function(_, idText, what, arg, slotText, a5, a6)
    local w = W()
    local id = tonumber(idText)
    local e = w.byId[id]
    if not valid(e) then
        return
    end
    local ok, err = pcall(function()
        if what == "remove" and w.role == "host" and S.WEAPON[w.classOf[id] or ""] ~= nil then
            S.weaponByClient(w, id, e) -- HM-91: a client's player picked it up
        elseif what == "remove" and w.prop ~= nil and w.prop[id] ~= nil then
            -- A prop a player broke or took (HM-31): broken here too, and
            -- removed if it doesn't break.
            fire(e, "Break")
            w.breakWait[id] = Time() + 0.5
        elseif what == "remove" then
            UTIL_Remove(e)
        elseif what == "fire" and arg ~= nil and w.door[id] ~= nil then
            if arg == "OnOpen" then
                fire(e, "Open")
            elseif arg == "OnOpenCcw" or arg == "OnOpenCw" then
                -- HM-360: the way the client's door turned
                S.openToward(w, id, e, arg == "OnOpenCcw" and 1 or 2)
            elseif arg == "OnClose" then
                fire(e, "Close")
            end
            w.door[id].cause = Time()
        elseif what == "fire" and arg ~= nil and TOUCH[w.classOf[id] or ""]
            and (arg == "OnStartTouch" or arg == "OnEndTouch"
                or (w.classOf[id] == "trigger_look" and (arg == "OnTrigger" or arg == "OnTimeout"))) then
            S.touchRequest(w, id, e, arg, tonumber(slotText))
        elseif what == "fire" and arg == "OnBreak" and w.classOf[id] == "func_shatterglass" then
            fire(e, "Shatter") -- HM-69: a client's player broke this window
        elseif what == "fire" and arg ~= nil and w.press[id] == arg then
            -- A client's press waits a moment: if the host's button is
            -- pressed meanwhile (or just was), it is the same press, done
            -- once (two players pressing at once).
            w.pressWait[id] = { out = arg, asked = Time(), due = Time() + PRESS_MERGE,
                slot = tonumber(slotText) }
        elseif (what == "fire" or what == "progress") and arg ~= nil
            and w.puz ~= nil and w.puz[id] ~= nil then
            S.puzzleRequest(w, id, e, what, arg, tonumber(slotText)) -- HM-33
        elseif what == "fire" and arg ~= nil then
            S.fireFor(w, e, arg, tonumber(slotText)) -- HM-110: its stand-in the activator
        elseif what == "damage" and w.npc[id] ~= nil then
            S.npcDamage(w, id, e, tonumber(arg) or 0) -- HM-32, HM-56
        elseif what == "swing" and arg ~= nil and w.prop ~= nil and w.prop[id] ~= nil then
            S.swingRequest(w, id, e, arg) -- HM-74
        elseif what == "shot" and w.npc[id] ~= nil then
            -- HM-53: shot <n> <part> <x,y,z> <dx,dy,dz>
            S.npcShot(w, id, e, tonumber(arg) or 0, slotText, a5, a6)
        elseif what == "damage" and S.barnHurt ~= nil and S.isBarnacle(w, id) then
            S.barnHurt(w, id, e, tonumber(arg) or 0) -- HM-353: the game's damage
        elseif what == "damage" then
            local n = tonumber(arg) or 0
            local hp = health(e)
            if hp ~= nil then
                e:SetHealth(hp - n)
                if hp - n <= 0 and w.prop ~= nil and w.prop[id] ~= nil then
                    fire(e, "Break") -- SetHealth alone breaks nothing
                end
            end
        end
    end)
    if not ok then
        emit("ERROR", { { "where", "wdo" }, { "what", err } })
    end
end, "HLA-MP: apply a player's request to an entity", 0)

-- hlamp_whook <id> <output>: reports the entity's output as WEVENT (the
-- door, button and puzzle tickets hook what they share).
Convars:RegisterCommand("hlamp_whook", function(_, idText, out)
    local w = W()
    local id = tonumber(idText)
    local e = w.byId[id]
    if not valid(e) or out == nil then
        return
    end
    w.hooks = w.hooks + 1
    local fname = "HLAMP_W" .. w.hooks
    local scope = e:GetOrCreatePrivateScriptScope()
    scope[fname] = function(params)
        if not S.world.replaying then
            local act = params and params.activator
            local by = (S.byPlayer(act) or S.causedBy(id)) and "player" or "world"
            emit("WEVENT", { { "id", id }, { "out", out }, { "by", by } })
        end
    end
    local ok, err = pcall(function() e:RedirectOutput(out, fname, e) end)
    if not ok then
        emit("ERROR", { { "where", "whook" }, { "what", err } })
    end
end, "HLA-MP: report an entity's output", 0)

-- hlamp_winfo <id>: answers WINFO id=<id> valid=<0|1> known=<flags>
-- hp=<n|-> class=<class>, for checks.
Convars:RegisterCommand("hlamp_winfo", function(_, idText)
    local w = W()
    local id = tonumber(idText) or -1
    local e = w.byId[id]
    local k = w.known[id] or { flags = 0 }
    local d = w.door[id]
    emit("WINFO", {
        { "id", id },
        { "valid", valid(e) and 1 or 0 },
        { "known", k.flags },
        { "hp", valid(e) and (health(e) or "-") or "-" },
        { "class", w.classOf[id] or "-" },
        -- HM-63: removed at map load by rule 4 (a client's makers,
        -- templates, autosaves and random pickers).
        { "stripped", w.stripped[id] and 1 or 0 },
        -- HM-51: story cues reported (host) or played (client) on it.
        { "cues", (w.cueN and w.cueN[id]) or 0 },
        -- HM-69: this game's window broke (its own OnBroken fired).
        { "shattered", (w.shattered and w.shattered[id]) and 1 or 0 },
        -- HM-70: who its break was told as made by, and the activator's class.
        { "shatterby", (w.shatterBy and w.shatterBy[id]) or "-" },
        { "door", d and (d.inner .. (d.locked and "+locked" or "")) or "-" },
        { "at", valid(e) and fmt(transformOf(e)) or "none" },
        { "count", w.count[id] or "-" },
        { "opens", d and (d.opens or 0) or "-" },
        { "mode", (w.prop and w.prop[id]) and w.prop[id].mode or "-" },
        { "frozen", (w.prop and w.prop[id] and w.prop[id].frozen) and 1 or 0 },
        { "rest", (w.prop and w.prop[id]) and fmt(w.prop[id].rest) or "none" },
        { "fixes", (w.prop and w.prop[id]) and w.prop[id].fixes or "-" },
        { "moving", (w.prop and w.prop[id] and w.prop[id].moving) and 1 or 0 },
        { "held", (w.prop and w.prop[id] and w.prop[id].held) and 1 or 0 },
        -- HM-44: still held by a constraint (left to this game's physics).
        { "tied", (w.prop and w.prop[id] and S.stillTied(w.prop[id])) and 1 or 0 },
        -- HM-74: who swings a tied prop now (ours, other or -), and how
        -- often it was set back at the host's rest.
        { "swing", (w.prop and w.prop[id] and w.prop[id].swingBy) or "-" },
        { "tfix", (w.prop and w.prop[id] and w.prop[id].tieFixes) or 0 },
        -- HM-131: a client's tied copy held at the host's rest, motion off,
        -- and how often a held copy was found off it all the same.
        { "thold", (w.prop and w.prop[id] and w.prop[id].tieHeld) and 1 or 0 },
        { "tslip", (w.prop and w.prop[id] and w.prop[id].tieSlips) or 0 },
        -- HM-77: held by an enemy (or its puppet), and parked by this
        -- game (frozen at its rest: it crept off it).
        { "carried", (valid(e) and S.carrier(e) ~= nil) and 1 or 0 },
        { "parked", (w.prop and w.prop[id] and w.prop[id].parked) and 1 or 0 },
        -- HM-33: a puzzle's local state, and a model's animation (what a
        -- puzzle opened: a locker, a powered door).
        { "puz", (w.puz and w.puz[id]) and w.puz[id].kind or "-" },
        { "solved", (w.puz and w.puz[id] and w.puz[id].solved) and 1 or 0 },
        { "on", (w.puz and w.puz[id] and w.puz[id].on) and 1 or 0 },
        -- HM-118: a handle's turn as its game shows it now, not the last
        -- one recorded (a done handle recorded 1 in both games while one
        -- had run back, so the chapter run's compare never saw it).
        -- HM-119: and every prop_animinteractable's, puzzle or not.
        { "prog", S.winfoProg(w, id, e) },
        { "stopped", (w.puz and w.puz[id] and w.puz[id].stopped) and 1 or 0 },
        { "turns", (w.puz and w.puz[id]) and ((w.puz[id].turns or 0) .. "," .. (w.puz[id].lastTurn or "-")) or "-" },
        { "seq", valid(e) and (function()
            local ok, s = pcall(function() return e:GetSequence() end)
            return ok and s ~= nil and tostring(s) or "-"
        end)() or "-", 64 },
    })
end, "HLA-MP: print what the addon knows of an entity", 0)

-- For the modules loaded after this one.
S.spawnAs = spawnAs
