-- HLA-MP: items every player gets, a module of hlamp_main.lua (P-5).
--
-- What it holds: resin (HM-43: what a resin item was worth goes to every
-- player) and weapons found in the world (HM-91: every player gets a found
-- weapon when anyone picks it up), with their console commands
-- (hlamp_resin_add, hlamp_resinq, hlamp_wresin, hlamp_wtake, hlamp_wvanish,
-- hlamp_wweapons).
--
-- hlamp_main.lua loads it near its end with DoIncludeScript into its own
-- scope, every time hlamp_main starts (docs/research/lua-modules.md), so it
-- sees the same HLAMP table. It can't see hlamp_main.lua's locals: the
-- helpers it uses come through S, below.

local S = HLAMP
local emit = S.emit
local valid = S.valid
local has = S.has
local hookOut = S.hookOut
local localPlayer = S.localPlayer
local WF_REMOVED = S.WF_REMOVED

---------------------------------------------------------------------------
-- Resin (HM-43; docs/projects/P-1.md, "Every player gets all the resin").
--
-- A resin item is shared like any other item (whoever stores it removes it
-- for everyone), and what it was worth goes to every player: when our
-- player stores a listed resin item in the backpack, this game says
-- WRESIN id=<id> n=<what our player's count went up by>, and the app asks
-- the host to count it once for everyone. The app gives our player what
-- others found with hlamp_resin_add <n> (the game's hlvr_addresources;
-- cheats are on, HM-34), confirmed with RESINADD; that rise is never taken
-- for a find.
--
-- Our player's count is the response criterion current_crafting_currency
-- (read with GatherCriteria; no other script call or command reads it).
-- An item stored in the backpack is gone from the game while our player
-- held it lately (WGONE by=player); the count goes up within moments of
-- that, either side. A rise with no such item (a crafting refund) and such
-- an item with no rise (thrown away, broken) are each dropped after
-- S.resin.MATCH seconds. Without VR nobody can store anything, so
-- hlamp_wresin <id> stands in: it does what storing does (our player's
-- count up by what the item is worth, the item gone, our player the cause).
---------------------------------------------------------------------------

-- Fields of one table, not locals: the main chunk may hold at most 200
-- locals at once, and it is full.
S.resin = {
    MATCH = 1.5, -- seconds a gone item and a rise wait for each other
    POLL = 0.1,
    SETTLE = 0.3, -- seconds the count stays put before a rise is matched
    -- What an item adds when hlamp_wresin stands in for storing it. Storing
    -- in VR adds what the game adds (WRESIN says what it was).
    WORTH = {
        item_hlvr_crafting_currency_small = 1,
        item_hlvr_crafting_currency_large = 5,
    },
    last = nil,     -- the count at the last look
    expect = 0,     -- given by the app, not yet seen
    expectAt = 0,   -- when the last give was sent (expect lapses after EXPECT)
    EXPECT = 3.0,
    rise = 0,       -- seen, not yet matched to an item
    riseAt = 0,
    pending = {},   -- {id, at} of our resin items gone, not yet matched
    outAt = -100,   -- when our player's count last went down
    acks = {},      -- {n, at} gives to confirm
    nextLook = 0,
}

S.resin.isResin = function(class)
    return class ~= nil and string.sub(class, 1, 27) == "item_hlvr_crafting_currency"
end

-- Our player's resin count, or nil without a player.
S.resin.count = function()
    local p = localPlayer()
    if p == nil then
        return nil
    end
    local t = {}
    local ok = pcall(function() p:GatherCriteria(t) end)
    if not ok then
        return nil
    end
    return tonumber(t.current_crafting_currency)
end

S.resinGone = function(w, id)
    if S.resin.isResin(w.classOf[id]) then
        table.insert(S.resin.pending, { id = id, at = Time() })
    end
end

-- Whether e is resin our player took out of the backpack just now (the
-- count went down within MATCH seconds and e is near our player).
S.resinFromBackpack = function(e)
    local R = S.resin
    if not R.isResin(e:GetClassname()) or Time() - R.outAt > R.MATCH then
        return false
    end
    local p = localPlayer()
    return p ~= nil and (e:GetAbsOrigin() - p:GetAbsOrigin()):Length() < 128
end

S.resinThink = function(now)
    local R = S.resin
    if now < R.nextLook then
        return
    end
    R.nextLook = now + R.POLL
    local n = R.count()
    if n == nil then
        return
    end
    if R.last ~= nil then
        local d = n - R.last
        if d > 0 then
            local mine = math.min(d, R.expect)
            R.expect = R.expect - mine
            d = d - mine
            if d > 0 then
                R.rise = R.rise + d
                R.riseAt = now
            end
        elseif d < 0 then
            R.outAt = now -- spent, or taken out of the backpack
        end
    end
    R.last = n
    if R.expect > 0 and now - R.expectAt > R.EXPECT then
        R.expect = 0 -- a give seen before our first look, or never landed
    end
    local w = S.world
    -- Matched once the count has stopped rising for SETTLE seconds (a give
    -- lands a frame or more after its command), so several items stored at
    -- once share one rise: each gets its share, the first what is left over.
    if R.rise > 0 and #R.pending > 0 and now - R.riseAt >= R.SETTLE then
        local k = #R.pending
        local each = math.floor(R.rise / k)
        local first = R.rise - each * (k - 1)
        for i = 1, k do
            local p = table.remove(R.pending, 1)
            local n = (i == 1) and first or each
            if n > 0 and w ~= nil and w.ready then
                emit("WRESIN", { { "id", p.id }, { "n", n } })
            end
        end
        R.rise = 0
    end
    if R.rise > 0 and now - R.riseAt > R.MATCH then
        R.rise = 0
    end
    while #R.pending > 0 and now - R.pending[1].at > R.MATCH do
        table.remove(R.pending, 1)
    end
    local i = 1
    while i <= #R.acks do
        local a = R.acks[i]
        if now >= a.at then
            table.remove(R.acks, i)
            emit("RESINADD", { { "n", a.n }, { "now", n } })
        else
            i = i + 1
        end
    end
end

-- hlamp_resin_add <n>: the app gives our player n resin others found.
Convars:RegisterCommand("hlamp_resin_add", function(_, n)
    n = math.floor(tonumber(n) or 0)
    if n <= 0 then
        return
    end
    local R = S.resin
    if R.last == nil then
        R.last = R.count() -- the count before the give, so its rise is seen
    end
    R.expect = R.expect + n
    R.expectAt = Time()
    SendToConsole("hlvr_addresources 0 0 0 " .. n)
    table.insert(S.resin.acks, { n = n, at = Time() + 0.3 })
end, "HLA-MP: give our player resin others found (HM-43)", 0)

-- hlamp_resinq: answers RESIN n=<our player's count> (checks).
Convars:RegisterCommand("hlamp_resinq", function()
    emit("RESIN", { { "n", S.resin.count() or "-" } })
end, "HLA-MP: print our player's resin (checks)", 0)

-- hlamp_wresin <id>: stands in for our player storing resin item id in the
-- backpack (no VR, no backpack): our player's count goes up by what the
-- item is worth and the item is gone, our player its cause.
Convars:RegisterCommand("hlamp_wresin", function(_, idText)
    local w = S.world
    local id = tonumber(idText)
    local e = w and id and w.byId[id]
    local class = id and w and w.classOf[id]
    if not valid(e) or not S.resin.isResin(class) then
        emit("WRESINSTORE", { { "id", id or "-" }, { "ok", 0 } })
        return
    end
    w.cause[id] = Time()
    local worth = S.resin.WORTH[class] or 1
    SendToConsole("hlvr_addresources 0 0 0 " .. worth)
    UTIL_Remove(e)
    -- Reported gone here, as the next look would (our player its cause),
    -- so a slow look can't lose the cause.
    local k = w.known[id] or { flags = 0 }
    w.byId[id] = nil
    w.gone[id] = true
    if not has(k.flags, WF_REMOVED) then
        w.known[id] = { flags = k.flags + WF_REMOVED, hp = k.hp }
    end
    emit("WGONE", { { "id", id }, { "by", "player" } })
    S.resinGone(w, id)
    emit("WRESINSTORE", { { "id", id }, { "ok", 1 }, { "n", worth } })
end, "HLA-MP: stand in for storing resin in the backpack (checks)", 0)

---------------------------------------------------------------------------
-- Weapons found in the world (HM-91; docs/guide.md, "What is shared").
--
-- A weapon lying in the world (the pistol in a1_intro_world_2, the shotgun
-- in a2_headcrabs_tunnel, the SMG later) is an item, shared as one: there
-- is one of it, and whoever picks it up removes it for everyone. Each
-- player's weapons are their own, so without more the others would never
-- get that weapon. Instead every player gets it when anyone picks it up,
-- and the pickup's outputs (OnPlayerPickup: Russell's nags, the shotgun
-- zombies' scene) run once, in the host's game:
--
-- - Our player picks it up (either role): the game gives the weapon and
--   fires OnPlayerPickup as in single player; it is gone by=player only on
--   an explicit sign (HM-111, S.weaponTaken: the item_pickup event, its
--   OnPlayerPickup with our player the activator, or our player gaining a
--   gun of its kind). Gone with none, it is this game's drift (by=world):
--   the host's state puts it back and nobody is given anything.
-- - Host, a client's player picked it up (hlamp_wdo <id> remove): the host
--   fires its OnPlayerPickup with that player's stand-in as the activator
--   (HM-110: the client avatar nearest it), gives
--   its own player the weapon, and removes it; its removal goes out as state.
-- - Client, the host's state says it is gone (hlamp_wset, removed): our
--   player is given the weapon unless they took it themselves.
--
-- A weapon is given with an info_hlvr_equip_player (the entity the game's
-- maps use; EquipNow, allow_removal off, so nothing is taken away), made
-- and removed at once, never shared. A client's game never plays the
-- pickup's story cues by itself (S.cueHookOwn leaves found weapons out);
-- the host's come as cues. Without VR nobody can pick anything up, so
-- hlamp_wtake <id|name> stands in for it, and hlamp_wweapons tells checks
-- what each game did.
---------------------------------------------------------------------------

-- Found weapon item class -> its info_hlvr_equip_player key.
S.WEAPON = {
    item_hlvr_weapon_energygun = "energygun",
    item_hlvr_weapon_shotgun = "shotgun",
    item_hlvr_weapon_rapidfire = "rapidfire",
}

-- This map's found weapons: id -> {class, given = nil|"own"|"client"|"host", picks}.
S.weapons = function(w)
    w.weapon = w.weapon or {}
    return w.weapon
end

-- At ready, or when the host's spawn (or a copy the desync repair made
-- again) is given its id (S.setupKind, once per entity).
S.weaponSetup = function(w, id, e)
    local list = S.weapons(w)
    if list[id] == nil then
        -- picks: the times this game ran its OnPlayerPickup (counted where
        -- it is run; the hook below leaves those runs out).
        list[id] = { class = w.classOf[id], picks = 0 }
    end
    local wp = list[id]
    wp.had = S.weaponHave(wp.class)
    wp.ours = 0 -- runs of ours the old copy's hook never saw
    if not valid(e) then
        return
    end
    -- HM-111: the game's own pickup fires OnPlayerPickup with our player
    -- as the activator: an explicit sign our player took it (on its own
    -- hook name, so the story cue's hook on the output stays).
    hookOut(w, e, "OnPlayerPickup", function(params)
        if (wp.ours or 0) > 0 then
            wp.ours = wp.ours - 1 -- one this addon ran (S.weaponPickup)
        elseif not S.world.replaying and S.byPlayer(params and params.activator) then
            w.cause[id] = Time()
        end
    end)
end

-- HM-111: how many of our player's guns of found weapon item class
-- `class` this game has (hlvr_weapon_energygun for the pistol's item).
S.weaponHave = function(class)
    local key = S.WEAPON[class or ""]
    if key == nil then
        return 0
    end
    local ok, list = pcall(Entities.FindAllByClassname, Entities, "hlvr_weapon_" .. key)
    return (ok and list) and #list or 0
end

-- Runs found weapon id's pickup outputs in this game, our player the
-- activator (the game does this itself when our player picks it up), or
-- `act` (HM-110: the stand-in of the client's player who picked it up).
S.weaponPickup = function(w, id, e, act)
    local wp = S.weapons(w)[id]
    wp.picks = wp.picks + 1
    wp.ours = (wp.ours or 0) + 1 -- the hook in S.weaponSetup leaves it out
    e:FireOutput("OnPlayerPickup", act or Entities:GetLocalPlayer(), e, nil, 0)
end

-- Gives our player the weapon of item class `class` (once per item).
S.weaponGive = function(w, id, why)
    local wp = S.weapons(w)[id]
    if wp == nil or wp.given ~= nil then
        return
    end
    wp.given = why
    local key = S.WEAPON[wp.class or ""]
    local ok, err = pcall(function()
        local kv = { equip_on_mapstart = false, allow_removal = false }
        kv[key] = true
        local q = SpawnEntityFromTableSynchronous("info_hlvr_equip_player", kv)
        w.seen[q] = true -- ours alone, never a shared spawn
        DoEntFireByInstanceHandle(q, "EquipNow", "", 0, nil, nil)
        DoEntFireByInstanceHandle(q, "Kill", "", 0.5, nil, nil)
    end)
    emit("WWEAPON", { { "id", id }, { "weapon", key or "-" }, { "why", why }, { "ok", ok and 1 or 0 } })
    if not ok then
        emit("ERROR", { { "where", "weapon" }, { "what", err } })
    end
end

-- HM-111: whether found weapon id, gone from this game, was picked up by
-- our player, from an explicit sign only: the VR item_pickup event or its
-- own OnPlayerPickup with our player the activator (both mark w.cause), or
-- our player now having one more gun of its kind than while it lay there.
-- Never from where it was: gone from beside our player by the map's logic,
-- a template, physics or a missed late join, it is this game's drift.
S.weaponTaken = function(w, id)
    local wp = w.weapon and w.weapon[id]
    if wp == nil or wp.given ~= nil then
        return false
    end
    return S.causedBy(id) or S.weaponHave(wp.class) > (wp.had or 0)
end

-- A found weapon still lying in this game: our player's guns of its kind
-- now (so a gun gained when it goes is told from one they had before).
S.weaponLook = function(w, id)
    local wp = w.weapon and w.weapon[id]
    if wp ~= nil and wp.given == nil then
        wp.had = S.weaponHave(wp.class)
    end
end

-- HM-111: a found weapon gone with no sign yet waits S.WEAPON_WAIT seconds
-- for one (the gun may be given a moment after the item goes) before it is
-- reported gone: by our player with a sign, else by the world (drift, put
-- back to the host's state). Called each look.
S.WEAPON_WAIT = 1.0
S.weaponWaits = function(w)
    for id, t in pairs(w.weaponWait or {}) do
        local taken = S.weaponTaken(w, id)
        if taken or Time() - t > S.WEAPON_WAIT then
            w.weaponWait[id] = nil
            emit("WGONE", { { "id", id }, { "by", taken and "player" or "world" } })
            if taken then
                S.weaponMine(w, id)
            end
        end
    end
end

-- Our player picked found weapon id up: the game gave it already.
S.weaponMine = function(w, id)
    local wp = w.weapon and w.weapon[id]
    if wp ~= nil and wp.given == nil then
        wp.given = "own"
        wp.picks = wp.picks + 1 -- the game ran its pickup outputs
        emit("WWEAPON", { { "id", id }, { "weapon", S.WEAPON[wp.class or ""] or "-" }, { "why", "own" },
            { "ok", 1 } })
    end
end

-- Host: a client's player picked found weapon id up.
S.weaponByClient = function(w, id, e)
    local wp = S.weapons(w)[id]
    if wp == nil then
        S.weaponSetup(w, id, e)
        wp = S.weapons(w)[id]
    end
    if wp.given == nil then
        -- HM-110: the activator is the stand-in of the client's player
        -- nearest the weapon (a removal names no slot).
        S.weaponPickup(w, id, e, S.standIn(S.nearestSlot(e)))
        S.weaponGive(w, id, "client")
    end
    UTIL_Remove(e)
end

-- Client: the host's state removes found weapon id (someone picked it up).
S.weaponFromHost = function(w, id)
    if w.role == "client" and w.weapon ~= nil and w.weapon[id] ~= nil then
        S.weaponGive(w, id, "host")
    end
end

-- hlamp_wtake <id|name>: stands in for our player picking up found weapon
-- id (no VR, no hands): the game's pickup outputs run in this game, our
-- player is given the weapon, and the item is gone, our player its cause.
-- Answers WTAKE id= ok=.
Convars:RegisterCommand("hlamp_wtake", function(_, what)
    local w = S.world
    local id = tonumber(what)
    if w ~= nil and id == nil and what ~= nil then
        for i, n in pairs(w.nameOf) do
            if n == what and w.weapon ~= nil and w.weapon[i] ~= nil and valid(w.byId[i]) then
                id = i
            end
        end
    end
    local e = w and id and w.byId[id]
    local wp = w and id and w.weapon and w.weapon[id]
    if not valid(e) or wp == nil then
        emit("WTAKE", { { "id", id or "-" }, { "ok", 0 } })
        return
    end
    w.cause[id] = Time()
    S.weaponPickup(w, id, e)
    S.weaponGive(w, id, "own")
    UTIL_Remove(e)
    -- Reported gone here, as the next look would (our player its cause).
    local k = w.known[id] or { flags = 0 }
    w.byId[id] = nil
    w.gone[id] = true
    if not has(k.flags, WF_REMOVED) then
        w.known[id] = { flags = k.flags + WF_REMOVED, hp = k.hp }
    end
    emit("WGONE", { { "id", id }, { "by", "player" } })
    emit("WTAKE", { { "id", id }, { "ok", 1 } })
end, "HLA-MP: stand in for our player picking up a found weapon (checks)", 0)

-- hlamp_wvanish <id> (HM-111, checks): removes shared entity id from this
-- game with no pickup, hit or cause, as the map's own logic would; the
-- addon finds it gone on its next look, as it would that. Answers WVANISH
-- id= ok=.
Convars:RegisterCommand("hlamp_wvanish", function(_, idText)
    local w = S.world
    local id = tonumber(idText)
    local e = w and id and w.byId[id]
    if not valid(e) then
        emit("WVANISH", { { "id", id or "-" }, { "ok", 0 } })
        return
    end
    UTIL_Remove(e)
    emit("WVANISH", { { "id", id }, { "ok", 1 } })
end, "HLA-MP: remove a shared entity as the map's logic would (checks)", 0)

-- hlamp_wweapons: answers WWEAPONS list=<id:class:given:picks,...> (checks).
Convars:RegisterCommand("hlamp_wweapons", function()
    local w = S.world
    local parts = {}
    for id, wp in pairs((w and w.weapon) or {}) do
        table.insert(parts, string.format("%d:%s:%s:%d", id, S.WEAPON[wp.class or ""] or "-",
            wp.given or "-", wp.picks))
    end
    table.sort(parts)
    emit("WWEAPONS", { { "list", #parts > 0 and table.concat(parts, ",") or "-", 400 } })
end, "HLA-MP: print this map's found weapons (checks)", 0)
