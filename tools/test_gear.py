"""Tests for other players' fingers and held weapons (HM-357).

    python tools/test_gear.py

Loads hlamp_players.lua and hlamp_commands.lua in Lua 5.1 (the game's
VScript Lua) through lupa, with a fake HLAMP table, console and entities
around them, and checks:
- S.relative, the held weapon's place relative to its hand, against what a
  desktop game reported for a prop parented to a hand (HM-357 probe: hand
  at angles 20,70,-30, the prop given local 3,-1,2 and 10,-40,15 came out
  at 1.10,3.41,1.08 from the hand and angles 5.85,30.33,-20.65);
- hlamp_gear: it bends the avatar's fingers by the hand model's pose
  parameters, puts the weapon's model in the right hand at its place, swaps
  or removes it, and refuses a broken command.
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
_emitted = {}
_commands = {}
_removed = 0
function Time() return 100 end
function Vector(x, y, z) return { x = x, y = y, z = z } end
function UTIL_Remove(e) e.gone = true; _removed = _removed + 1 end
function IsValidEntity(e) return e ~= nil and not e.gone end
Convars = { RegisterCommand = function(self, name, fn) _commands[name] = fn end }
local function newEnt(kv)
    local e = { kv = kv, model = kv.model, params = {}, origin = { 16128, 16128, 16128 },
                angles = { 0, 0, 0 } }
    function e:GetModelName() return self.model end
    function e:SetPoseParameter(n, v) self.params[n] = v end
    function e:SetSequence(n) self.sequence = n end
    function e:FollowEntity(p, merge) self.follows = p end
    function e:SetParent(p, a) self.parent = p end
    function e:SetLocalOrigin(v) self.lorigin = { v.x, v.y, v.z } end
    function e:SetLocalAngles(p, y, r) self.langles = { p, y, r } end
    function e:SetAbsOrigin(v) self.origin = { v.x, v.y, v.z } end
    function e:SetAbsAngles(p, y, r) self.angles = { p, y, r } end
    function e:GetAbsOrigin() return Vector(self.origin[1], self.origin[2], self.origin[3]) end
    function e:GetAnglesAsVector() return Vector(self.angles[1], self.angles[2], self.angles[3]) end
    return e
end
_spawned = {}
function SpawnEntityFromTableSynchronous(class, kv)
    local e = newEnt(kv)
    table.insert(_spawned, e)
    return e
end
local function fmt(t)
    if t == nil then return "none" end
    return string.format("%.2f,%.2f,%.2f,%.2f,%.2f,%.2f", t[1], t[2], t[3], t[4], t[5], t[6])
end
HLAMP = {
    emit = function(tag, fields) table.insert(_emitted, tag) end,
    fmt = fmt,
    wrap = function(a) return a end,
    valid = function(e) return IsValidEntity(e) end,
    transformOf = function(e)
        if e == nil or e.gone then return nil end
        return { e.origin[1], e.origin[2], e.origin[3], e.angles[1], e.angles[2], e.angles[3] }
    end,
    mapName = function() return "a1_intro_world" end,
    slots = {},
    waiting = {},
    AVATAR_PARTS = { "head", "left", "right", "lglove", "rglove", "gun", "tag" },
    holdUntil = 0,
    -- As hlamp_core's: made at once when the model is loaded; this fake
    -- makes it at once.
    spawnReady = function(class, kv, done)
        local e = SpawnEntityFromTableSynchronous(class, kv)
        if done then done(e) end
        return e
    end,
}
function same(a, b) return rawequal(a, b) end
function gear(...) _commands["hlamp_gear"](nil, ...) end
function rel(b1, b2, b3, b4, b5, b6, t1, t2, t3, t4, t5, t6)
    local r = HLAMP.relative({ b1, b2, b3, b4, b5, b6 }, { t1, t2, t3, t4, t5, t6 })
    return r[1], r[2], r[3], r[4], r[5], r[6]
end
'''


@unittest.skipIf(lua51 is None, 'lupa is not installed: pip install lupa')
class Gear(unittest.TestCase):
    def setUp(self):
        self.lua = lua51.LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute(FAKE_GAME)
        for name in ('hlamp_players.lua', 'hlamp_commands.lua'):
            with open(os.path.join(VS, name), encoding='utf-8') as f:
                self.lua.execute(f.read())
        self.g = self.lua.globals()
        self.S = self.g.HLAMP
        self.S.spawnSlot(1, 'bot', None)
        self.av = self.S.slots[1]

    def same(self, a, b):
        self.assertTrue(self.g.same(a, b))

    def gear(self, text):
        self.g.gear(*text.split())

    def emitted(self):
        return list(self.g._emitted.values())

    def test_relative_matches_the_game(self):
        hand = (-216.31, 1984.00, -1847.93, 20.0, 70.0, -30.0)
        gun = (-215.21, 1987.41, -1846.85, 5.85, 30.33, -20.65)
        r = self.g.rel(*hand, *gun)
        want = (3.0, -1.0, 2.0, 10.0, -40.0, 15.0)
        for got, w in zip(r, want):
            self.assertAlmostEqual(got, w, delta=0.11)

    def test_relative_of_itself_is_nothing(self):
        t = (5.0, 6.0, 7.0, -30.0, 120.0, 45.0)
        self.assertEqual(tuple(self.g.rel(*t, *t)), (0, 0, 0, 0, 0, 0))

    def test_fingers_bend_the_hand_models(self):
        av = self.av
        self.same(av.lglove.follows, av.left)
        self.same(av.rglove.follows, av.right)
        self.assertEqual(av.left.model, 'models/hands/alyx_hand_left.vmdl')
        # Finger pose parameters only bend a hand that plays a sequence.
        self.assertEqual((av.left.sequence, av.right.sequence), ('idle', 'idle'))
        self.gear('1 1 0 1 1 1 0.5 0.5 0.5 0.5 0.5 -')
        self.assertEqual(av.left.params['finger_index'], 0)
        self.assertEqual(av.left.params['finger_middle'], 1)
        self.assertEqual(av.left.params['finger_thumb'], 1)
        self.assertEqual(av.right.params['finger_pinky'], 0.5)
        # "-" opens the hand again; numbers past 1 are held to 1.
        self.gear('1 - 2 2 2 2 2 -')
        self.assertEqual(av.left.params['finger_index'], 0)
        self.assertEqual(av.left.params['finger_middle'], 0)
        self.assertEqual(av.right.params['finger_ring'], 1)
        self.assertEqual(self.emitted(), ['SLOT'])

    def test_weapon_goes_in_the_hand_and_away(self):
        av = self.av
        self.gear('1 - - 1 r 3 -1 2 10 -40 15')
        gun = av.gun
        self.assertEqual(gun.model, 'models/weapons/vr_alyxgun/vr_alyxgun.vmdl')
        self.same(gun.parent, av.right)
        self.assertEqual(list(gun.lorigin.values()), [3, -1, 2])
        self.assertEqual(list(gun.langles.values()), [10, -40, 15])
        # Moved to the other hand: the same prop, re-parented.
        self.gear('1 - - 1 l 1 1 1 0 0 0')
        self.same(av.gun, gun)
        self.same(gun.parent, av.left)
        # Another weapon: the old prop goes, a shotgun comes.
        self.gear('1 - - 2 r 0 0 0 0 0 0')
        self.assertTrue(gun.gone)
        self.assertEqual(av.gun.model, 'models/weapons/vr_shotgun/vr_shotgun.vmdl')
        shotgun = av.gun
        # Empty hands, then a code this addon has no model for: nothing held.
        self.gear('1 - - -')
        self.assertTrue(shotgun.gone)
        self.assertIsNone(av.gun)
        self.gear('1 - - 99 r 0 0 0 0 0 0')
        self.assertIsNone(av.gun)
        # Removing the avatar removes its weapon too.
        self.gear('1 - - 4 r 0 0 0 0 0 0')
        tool = av.gun
        self.assertEqual(tool.model, 'models/weapons/vr_alyxtool/alyx_tool.vmdl')
        self.S.removeAvatar(av)
        self.assertTrue(tool.gone and av.lglove.gone and av.rglove.gone)

    def test_waiting_avatar_keeps_its_gear(self):
        self.S.waiting[3] = self.lua.table_from({'name': 'late'})
        self.gear('3 - 1 1 1 1 1 1 r 0 0 0 0 0 0')
        self.S.spawnSlot(3, 'late', None, self.S.waiting[3].gear)
        av = self.S.slots[3]
        self.assertEqual(av.right.params['finger_index'], 1)
        self.same(av.gun.parent, av.right)

    def test_broken_commands_are_refused(self):
        for bad in ('', '1', '1 -', '1 - -', '1 1 1 1 - -', '1 - - 1 x 0 0 0 0 0 0',
                    '1 - - 1 r 0 0 0', '1 - - - extra', '99 - - -', 'x - - -'):
            with self.subTest(bad=bad):
                self.g._emitted = self.lua.table()
                self.gear(bad)
                self.assertEqual(self.emitted(), ['GEAR_BAD'])
        self.assertIsNone(self.av.gun)

    def test_removing_an_avatar_with_no_weapon_removes_its_tag(self):
        # HM-364: the list of parts stopped at the missing weapon, so the
        # name tag after it stayed in the world.
        av = self.av
        self.assertIsNone(av.gun)
        self.S.removeAvatar(av)
        for part in ('head', 'left', 'right', 'lglove', 'rglove', 'tag'):
            self.assertTrue(av[part].gone, part)


if __name__ == '__main__':
    unittest.main()
