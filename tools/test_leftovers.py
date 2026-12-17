"""Tests for what an earlier hlamp_main leaves behind (HM-364).

    python tools/test_leftovers.py

Loading a save brings back every entity the save kept, the old hlamp_main
logic_script and its avatars included, and the app then starts a new
hlamp_main beside them. These tests load hlamp_core.lua in Lua 5.1 (the
game's VScript Lua) through lupa, with a fake world around it, and check
that at start it removes every other hlamp_main and every avatar part,
fingertip probe and stand-in it doesn't hold, prints LEFTOVER removed=<n>,
and leaves itself, the avatars it holds and the shared world's own hlamp_*
entities alone.
Without lupa (pip install lupa) the tests are skipped, and say so.
"""
import os
import unittest

try:
    from lupa import lua51
except ImportError:  # pragma: no cover
    lua51 = None

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VS = os.path.join(ROOT, 'addon', 'hlamp', 'scripts', 'vscripts')

FAKE_GAME = r'''
HLAMP_PROTOCOL = 3
_printed = {}
function print(s) table.insert(_printed, s) end
function Time() return 100 end
function GetMapName() return "a1_intro_world" end
function UTIL_Remove(e) e.gone = true end
function IsValidEntity(e) return e ~= nil and not e.gone end
_ents = {}
_next = 1
function ent(name)
    local e = { name = name, idx = _next }
    _next = _next + 1
    function e:entindex() return self.idx end
    table.insert(_ents, e)
    return e
end
local function matches(name, pat)
    if string.sub(pat, -1) == "*" then
        local pre = string.sub(pat, 1, -2)
        return string.sub(name, 1, #pre) == pre
    end
    return name == pat
end
Entities = {
    FindAllByName = function(self, pat)
        local out = {}
        for _, e in ipairs(_ents) do
            if not e.gone and matches(e.name, pat) then
                table.insert(out, e)
            end
        end
        return out
    end,
}
function gone(name)
    local n = 0
    for _, e in ipairs(_ents) do
        if e.name == name and e.gone then n = n + 1 end
    end
    return n
end
function alive(name)
    local n = 0
    for _, e in ipairs(_ents) do
        if e.name == name and not e.gone then n = n + 1 end
    end
    return n
end
'''


@unittest.skipIf(lua51 is None, 'lupa is not installed: pip install lupa')
class Leftovers(unittest.TestCase):
    def setUp(self):
        self.lua = lua51.LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute(FAKE_GAME)
        self.g = self.lua.globals()
        with open(os.path.join(VS, 'hlamp_core.lua'), encoding='utf-8') as f:
            self.core = f.read()

    def start(self, slots=None):
        """Starts a new hlamp_main: its entity, then hlamp_core."""
        self.g.thisEntity = self.g.ent('hlamp_main')
        self.lua.execute('HLAMP = HLAMP or {}')
        if slots is not None:
            self.g.HLAMP.slots = slots
        self.lua.execute(self.core)

    def printed(self):
        return [p for p in self.g._printed.values() if ' LEFTOVER ' in p]

    def test_a_save_load_leaves_one_set(self):
        # What the save brought back: the old script and slot 1's avatar.
        old = ['hlamp_main', 'hlamp_head_1', 'hlamp_left_1', 'hlamp_right_1',
               'hlamp_lglove_1', 'hlamp_rglove_1', 'hlamp_gun_1', 'hlamp_tag_1',
               'hlamp_tipprobe_hand_1', 'hlamp_sin_1', 'hlamp_note_3']
        for name in old:
            self.g.ent(name)
        self.start()
        for name in old:
            self.assertEqual(self.g.alive(name), 1 if name == 'hlamp_main' else 0, name)
        # The one left is the new script itself.
        self.assertFalse(self.g.thisEntity.gone)
        self.assertEqual(self.printed(), ['HLAMP 3 LEFTOVER removed=%d' % len(old)])

    def test_a_clean_start_prints_nothing(self):
        self.start()
        self.assertEqual(self.g.alive('hlamp_main'), 1)
        self.assertEqual(self.printed(), [])

    def test_the_shared_world_is_left_alone(self):
        for name in ('hlamp_npc_5', 'hlamp_rag_7', 'hlamp_sinrel_hate_1', 'hlamp_door_away_2'):
            self.g.ent(name)
        self.start()
        for name in ('hlamp_npc_5', 'hlamp_rag_7', 'hlamp_sinrel_hate_1', 'hlamp_door_away_2'):
            self.assertEqual(self.g.alive(name), 1, name)
        self.assertEqual(self.printed(), [])

    def test_avatars_it_holds_are_kept(self):
        parts = {k: self.g.ent('hlamp_%s_2' % n) for k, n in (
            ('head', 'head'), ('left', 'left'), ('right', 'right'),
            ('lglove', 'lglove'), ('rglove', 'rglove'), ('tag', 'tag'))}
        av = self.lua.table_from(parts)
        stray = self.g.ent('hlamp_head_2')
        self.start(self.lua.table_from({2: av}))
        self.assertTrue(stray.gone)
        for e in parts.values():
            self.assertFalse(e.gone)
        self.assertEqual(self.printed(), ['HLAMP 3 LEFTOVER removed=1'])


if __name__ == '__main__':
    unittest.main()
