-- HLA-MP: the in-game half (Half-Life: Alyx VScript, Lua).
--
-- Started by the desktop app (or hlamp-check) over VConsole once a map has
-- loaded:
--   ent_create logic_script {targetname hlamp_main vscripts hlamp_main}
--
-- Every line this addon prints for the desktop app is tagged:
--   HLAMP <protocol> <TAG> key=value key=value ...
-- <protocol> is HLAMP_PROTOCOL below; the desktop side refuses lines from a
-- protocol it doesn't know. Values never contain spaces or "=" (see clean()).
-- The format is described in addon/README.md.
--
-- What it does:
-- - reports the local player's head and hands as POSE lines, 30 a second by
--   default (HM-12's rate);
-- - draws other players as avatars in numbered slots (a headset, two gloves
--   and a name tag), moved by hlamp_pose and smoothed between updates;
-- - answers hlamp_ping and hlamp_dump for checks, and hlamp_entdump (every
--   entity in the map) for research.
-- - shares the world (protocol 3): lists the shared entities at map load,
--   reports what happens to them and takes world commands by id (the
--   module hlamp_world.lua).

HLAMP_VERSION = "0.9.0"
HLAMP_PROTOCOL = 3

-- The code is in modules, one file per system (P-5, addon/README.md).
-- This file only starts them: S.include loads each into this script's
-- scope, in order, every time hlamp_main starts
-- (docs/research/lua-modules.md). A module sees HLAMP and thisEntity,
-- but not another file's locals, so helpers are handed across through
-- S.

HLAMP = HLAMP or {}
local S = HLAMP

S.SCOPE = getfenv(1)

-- Loads module `name` (scripts/vscripts/<name>.lua) into this script's
-- scope. A module that fails to load is reported as
-- ERROR where=module name=<name> what=<why>; the game's own lines above it
-- name the file and line.
S.include = function(name)
    local ok, res = pcall(DoIncludeScript, name, S.SCOPE)
    if not ok or res ~= true then
        if S.emit == nil then
            -- hlamp_core, which holds emit, didn't load.
            print("HLAMP " .. tostring(HLAMP_PROTOCOL) .. " ERROR where=module name=" .. name)
            return
        end
        S.emit("ERROR", { { "where", "module" }, { "name", name },
            { "what", ok and "not found" or tostring(res) } })
    end
end

-- The avatar models (hlamp_players.lua), precached so they load even in
-- maps that don't use them.
function Precache(context)
    PrecacheModel(S.MODEL_HEAD, context)
    PrecacheModel(S.MODEL_LEFT, context)
    PrecacheModel(S.MODEL_RIGHT, context)
    PrecacheModel(S.MODEL_HAND_LEFT, context)
    PrecacheModel(S.MODEL_HAND_RIGHT, context)
end

-- The helpers and the state.
S.include("hlamp_core")

-- The local player's pose, avatars and the think.
S.include("hlamp_players")

S.owner = thisEntity
thisEntity:SetContextThink("hlamp_think", S.think, 0)

-- The console commands (hlamp_ping, hlamp_add, hlamp_pose, ...).
S.include("hlamp_commands")

-- The shared world: shared classes, map keys, ids and the listing (HM-29).
S.include("hlamp_world")

-- Doors, buttons and triggers (HM-30).
S.include("hlamp_doors")

-- Puzzles and the per-entity commands (HM-33, HM-92).
S.include("hlamp_mechanisms")

-- The desync repair (HM-40).
S.include("hlamp_repair")

-- Who caused it (HM-41).
S.include("hlamp_cause")

-- Physics props (HM-31).
S.include("hlamp_props")

-- Enemies, what they carry and grenades (HM-32, HM-113).
S.include("hlamp_npcs")

-- Stand-ins for other players in the host's game (P-8, HM-319).
S.include("hlamp_standins")

-- Story cues and the world's look each tick (HM-51).
S.include("hlamp_story")

-- Level changes, checkpoints and respawn (HM-34).
S.include("hlamp_levels")

-- Resin and weapons found in the world (HM-43, HM-91).
S.include("hlamp_items")

-- Barnacles: the host decides which live, each game's own grab (HM-353).
S.include("hlamp_barnacles")

-- The whole-world track recorder for checks, off until asked (P-7, HM-261).
S.include("hlamp_wtrack")

-- Side-by-side hits for checks, idle until used (P-8 m3, HM-336).
S.include("hlamp_hits")

-- The notice panel: joins, leaves and level changes (HM-374).
S.include("hlamp_notices")

S.emit("HELLO", { { "version", HLAMP_VERSION }, { "map", S.mapName() } })
