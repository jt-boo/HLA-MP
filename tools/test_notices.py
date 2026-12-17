"""Tests for the notice panel (HM-374).

    python tools/test_notices.py

These load hlamp_notices.lua in Lua 5.1 (the game's VScript Lua) through
lupa, with a fake game around it, and check that hlamp_notice shows a line
in front of the player, keeps at most three, ages them only while the
player is there, fades and removes them, and follows the view.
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
_printed = {}
_commands = {}
_ents = {}
function Vector(x, y, z) return { x = x, y = y, z = z } end
function UTIL_Remove(e) e.gone = true end
function SpawnEntityFromTableSynchronous(class, kv)
    local e = { class = class, kv = kv, alpha = 255 }
    function e:SetAbsOrigin(v) self.at = v end
    function e:SetAbsAngles(p, y, r) self.yaw = y end
    function e:SetRenderAlpha(a) self.alpha = a end
    table.insert(_ents, e)
    return e
end
Convars = {
    RegisterCommand = function(self, name, fn) _commands[name] = fn end,
}
function run(name, ...) _commands[name](nil, ...) end
_eye = Vector(0, 0, 64)
_fwd = Vector(1, 0, 0)
HLAMP = {
    emit = function(tag, kv)
        local parts = { tag }
        for _, p in ipairs(kv) do table.insert(parts, p[1] .. "=" .. tostring(p[2])) end
        table.insert(_printed, table.concat(parts, " "))
    end,
    valid = function(e) return e ~= nil and not e.gone end,
    viewRay = function()
        if _eye == nil then return nil end
        return _eye, _fwd
    end,
}
function live()
    local out = {}
    for _, e in ipairs(_ents) do
        if not e.gone then table.insert(out, e) end
    end
    return out
end
'''


@unittest.skipIf(lua51 is None, 'lupa is not installed: pip install lupa')
class Notices(unittest.TestCase):
    def setUp(self):
        self.lua = lua51.LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute(FAKE_GAME)
        self.g = self.lua.globals()
        with open(os.path.join(VS, 'hlamp_notices.lua'), encoding='utf-8') as f:
            self.lua.execute(f.read())
        self.S = self.g.HLAMP
        self.t = 100.0
        self.S.noteThink(self.t)

    def tick(self, secs, step=0.1):
        end = self.t + secs
        while self.t < end - 1e-9:
            self.t += step
            self.S.noteThink(self.t)

    def live(self):
        return list(self.g.live().values())

    def printed(self):
        return list(self.g._printed.values())

    def test_a_line_shows_in_front_and_below_the_eyes(self):
        self.g.run('hlamp_notice', 'alice joined')
        self.assertEqual(self.printed(), ['NOTICE state=shown lines=1'])
        self.tick(0.1)
        (e,) = self.live()
        self.assertEqual(e['class'], 'point_worldtext')
        self.assertEqual(e.kv.message, 'alice joined')
        self.assertTrue(e.kv.targetname.startswith('hlamp_note_'))
        self.assertAlmostEqual(e.at.x, 40)
        self.assertAlmostEqual(e.at.y, 0)
        self.assertAlmostEqual(e.at.z, 64 - 9)
        # Turned to face the eyes, behind it along -x.
        self.assertAlmostEqual(e.yaw % 360, 180)

    def test_unquoted_words_make_one_line(self):
        self.g.run('hlamp_notice', 'bob', 'left')
        self.tick(0.1)
        self.assertEqual(self.live()[0].kv.message, 'bob left')

    def test_an_empty_notice_is_refused(self):
        self.g.run('hlamp_notice')
        self.assertEqual(self.printed(), ['NOTICE state=bad'])
        self.tick(0.1)
        self.assertEqual(self.live(), [])

    def test_a_line_fades_then_goes(self):
        self.g.run('hlamp_notice', 'one')
        self.tick(4.5)
        (e,) = self.live()
        self.assertEqual(e.alpha, 255)
        self.tick(1.0)
        self.assertLess(e.alpha, 255)
        self.tick(0.6)
        self.assertEqual(self.live(), [])
        self.assertTrue(e.gone)

    def test_at_most_three_lines_newest_at_the_bottom(self):
        for text in ('a', 'b', 'c', 'd'):
            self.g.run('hlamp_notice', text)
        self.tick(0.1)
        lines = sorted(self.live(), key=lambda e: -e.at.z)
        self.assertEqual([e.kv.message for e in lines], ['b', 'c', 'd'])
        self.assertAlmostEqual(lines[0].at.z - lines[2].at.z, 7.0)

    def test_time_waits_for_the_player(self):
        self.g._eye = None
        self.g.run('hlamp_notice', 'loading')
        self.tick(10)
        self.assertEqual(self.live(), [])
        self.g._eye = self.g.Vector(0, 0, 64)
        self.tick(0.1)
        self.assertEqual(len(self.live()), 1)

    def test_the_panel_follows_the_view_smoothly(self):
        self.g.run('hlamp_notice', 'x')
        self.tick(0.1)
        self.g._fwd = self.g.Vector(0, 1, 0)
        self.tick(0.1)
        (e,) = self.live()
        # On its way, not there yet.
        self.assertGreater(e.at.x, 1)
        self.tick(2)
        self.assertAlmostEqual(e.at.x, 0, places=1)
        self.assertAlmostEqual(e.at.y, 40, places=1)

    def test_a_teleport_snaps_it(self):
        self.g.run('hlamp_notice', 'x')
        self.tick(0.1)
        self.g._eye = self.g.Vector(1000, 0, 64)
        self.tick(0.1)
        (e,) = self.live()
        self.assertAlmostEqual(e.at.x, 1040)


if __name__ == '__main__':
    unittest.main()
