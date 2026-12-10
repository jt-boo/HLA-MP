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

HLAMP_VERSION = "0.1.0"
HLAMP_PROTOCOL = 1

-- Makes a value safe for a tagged line: no spaces, no "=", no line breaks,
-- at most 64 characters.
local function clean(value)
    local s = tostring(value)
    s = string.gsub(s, "[%s=]", "_")
    if #s > 64 then
        s = string.sub(s, 1, 64)
    end
    if s == "" then
        s = "_"
    end
    return s
end

-- Prints one tagged line. `fields` is a list of {key, value} pairs, so the
-- order is fixed.
local function emit(tag, fields)
    local parts = { "HLAMP", tostring(HLAMP_PROTOCOL), tag }
    for _, kv in ipairs(fields or {}) do
        table.insert(parts, kv[1] .. "=" .. clean(kv[2]))
    end
    print(table.concat(parts, " "))
end

local function mapName()
    local ok, name = pcall(GetMapName)
    if ok and name then
        return name
    end
    return "unknown"
end

-- Console commands. Running this script again (a new map, a second
-- ent_create) replaces them: the game prints "RegisterCommand replacing
-- command already registered", which is harmless. (A global "already done"
-- flag doesn't work: each logic_script runs in its own scope.)

-- hlamp_ping <id>: answers "HLAMP 1 PONG id=<id> map=<map>". The desktop side
-- uses it to check the addon is running and answering.
Convars:RegisterCommand("hlamp_ping", function(_, id)
    emit("PONG", { { "id", id or "" }, { "map", mapName() } })
end, "HLA-MP: answer with a tagged PONG line", 0)

emit("HELLO", { { "version", HLAMP_VERSION }, { "map", mapName() } })
