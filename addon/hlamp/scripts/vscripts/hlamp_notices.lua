-- HLA-MP: a module of hlamp_main.lua (addon/README.md, "Modules").
--
-- What it holds: the notice panel (HM-374). A few lines of world text that
-- float in front of the player, a little below eye level, and tell them
-- what happens in the session: a player joining or leaving, a level change
-- waiting for someone to load. The app sends each line with
--   hlamp_notice "<text>"
-- and answers NOTICE state=shown lines=<n> (or state=bad for an empty one).
-- A line stays NOTE.SHOW seconds, then fades over NOTE.FADE seconds and is
-- removed; at most NOTE.MAX lines show at once, the newest at the bottom.
-- Its time runs only while the panel can be drawn (our player exists), so
-- a line sent while the map is still starting is still read. The panel
-- follows the view smoothly (yaw only, so it stays level) and each line
-- turns to face the player, as the name tags do (HM-356). The game's own
-- loading screen runs no scripts, so nothing shows during a load itself.

local S = HLAMP
local emit = S.emit
local valid = S.valid

local NOTE = {
    SHOW = 5, -- seconds a line is shown in full
    FADE = 1, -- seconds it then fades
    MAX = 3, -- lines at once
    DIST = 40, -- units in front of the eyes
    DROP = 9, -- units below eye level
    GAP = 3.5, -- units between lines
    HALF = 0.15, -- the panel closes half its distance to the view in this
    SNAP = 120, -- farther than this (a teleport, a respawn) it jumps
}
S.NOTE = NOTE

-- A new hlamp_main starts with no lines: what an earlier one drew was
-- removed as a leftover (hlamp_core.lua, S.LEFTOVER).
for _, n in ipairs(S.notes or {}) do
    if valid(n.ent) then
        UTIL_Remove(n.ent)
    end
end
S.notes = {}
NOTE.at = nil
NOTE.last = nil
S.noteCount = S.noteCount or 0

local function spawnLine(text)
    S.noteCount = S.noteCount + 1
    return SpawnEntityFromTableSynchronous("point_worldtext", {
        origin = "16128 16128 16128",
        targetname = "hlamp_note_" .. S.noteCount,
        message = text,
        font_size = "50",
        world_units_per_pixel = "0.05",
        fullbright = "1",
        color = "255 230 160 255",
        justify_horizontal = "1",
        justify_vertical = "1",
        reorient_mode = "0",
        enabled = "1",
    })
end

local function dropLine(n)
    if valid(n.ent) then
        UTIL_Remove(n.ent)
    end
    n.ent = nil
end

-- Adds a line; the oldest goes when more than NOTE.MAX would show.
local function addNote(text)
    while #S.notes >= NOTE.MAX do
        dropLine(table.remove(S.notes, 1))
    end
    table.insert(S.notes, { text = text, shown = 0 })
end

-- The words a command gave, as one line (a quoted text arrives as one
-- argument, an unquoted one as several).
local function joinWords(...)
    local words = {}
    for i = 1, select("#", ...) do
        local w = select(i, ...)
        if w ~= nil and tostring(w) ~= "" then
            table.insert(words, tostring(w))
        end
    end
    return table.concat(words, " ")
end

-- Where the panel should be now: in front of the eyes along the floor, a
-- little below them. Nil while our player is missing.
local function panelTarget()
    if S.viewRay == nil then
        return nil
    end
    local ok, eye, fwd = pcall(S.viewRay)
    if not ok or eye == nil or fwd == nil then
        return nil
    end
    local fx, fy = fwd.x, fwd.y
    local len = math.sqrt(fx * fx + fy * fy)
    if len < 0.01 then
        -- Looking straight up or down: keep the last direction.
        fx, fy = NOTE.fx or 1, NOTE.fy or 0
    else
        fx, fy = fx / len, fy / len
    end
    NOTE.fx, NOTE.fy = fx, fy
    return eye, { eye.x + fx * NOTE.DIST, eye.y + fy * NOTE.DIST, eye.z - NOTE.DROP }
end

local function noteThink(now)
    local dt = 0
    if NOTE.last ~= nil then
        dt = math.max(0, now - NOTE.last)
    end
    NOTE.last = now
    if #S.notes == 0 then
        NOTE.at = nil
        return
    end
    local eye, want = panelTarget()
    if eye == nil then
        return
    end
    local at = NOTE.at
    if at == nil then
        at = want
    else
        local dx, dy, dz = want[1] - at[1], want[2] - at[2], want[3] - at[3]
        local k = 1 - 0.5 ^ (dt / NOTE.HALF)
        if dx * dx + dy * dy + dz * dz > NOTE.SNAP * NOTE.SNAP then
            k = 1
        end
        at = { at[1] + dx * k, at[2] + dy * k, at[3] + dz * k }
    end
    NOTE.at = at
    local keep = {}
    for _, n in ipairs(S.notes) do
        n.shown = n.shown + dt
        if n.shown >= NOTE.SHOW + NOTE.FADE then
            dropLine(n)
        else
            table.insert(keep, n)
        end
    end
    S.notes = keep
    local yaw = math.deg(math.atan2(eye.y - at[2], eye.x - at[1])) + (S.TAG_TURN or 0)
    local count = #keep
    for i, n in ipairs(keep) do
        if not valid(n.ent) then
            n.ent = spawnLine(n.text)
            n.alpha = nil
        end
        if valid(n.ent) then
            local e = n.ent
            e:SetAbsOrigin(Vector(at[1], at[2], at[3] + (count - i) * NOTE.GAP))
            pcall(function() e:SetAbsAngles(0, yaw, 0) end)
            local alpha = 255
            if n.shown > NOTE.SHOW then
                alpha = math.floor(255 * (1 - (n.shown - NOTE.SHOW) / NOTE.FADE))
            end
            if alpha ~= n.alpha then
                pcall(function() e:SetRenderAlpha(alpha) end)
                n.alpha = alpha
            end
        end
    end
end

-- hlamp_notice <text>: shows a line on the notice panel.
Convars:RegisterCommand("hlamp_notice", function(_, ...)
    local text = joinWords(...)
    if text == "" then
        emit("NOTICE", { { "state", "bad" } })
        return
    end
    addNote(text)
    emit("NOTICE", { { "state", "shown" }, { "lines", #S.notes } })
end, "HLA-MP: show a line on the notice panel", 0)

S.noteThink = noteThink
S.addNote = addNote
