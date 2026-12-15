"""Tests for the stand-ins' hits, hlamp_standins.lua (HM-321, P-8 m2).

    python tools/test_standins.py

Loads the module in Lua 5.1 (the game's VScript Lua) through lupa, with a
fake HLAMP table and console around it, and checks S.sinHitValue: what a
client's player takes for an enemy's hit on its stand-in, at the player's
values (docs/projects/P-8.md, "Its hits"). Without lupa (pip install lupa)
the tests are skipped, and say so.
"""
import os
import unittest

try:
    from lupa import lua51
except ImportError:  # pragma: no cover
    lua51 = None

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MODULE = os.path.join(ROOT, 'addon', 'hlamp', 'scripts', 'vscripts', 'hlamp_standins.lua')

FAKE_GAME = r'''
function Time() return 0 end
Convars = { RegisterCommand = function(self, name, fn) end }
HLAMP = { emit = function() end, valid = function(e) return e ~= nil end }
_cv = {}
function cv(name, default)
    local v = _cv[name]
    if v == nil then return default end
    return v
end
function hit(class, amount)
    local d, what, blast = HLAMP.sinHitValue(class, amount, cv)
    return d, what, blast
end
'''


@unittest.skipIf(lua51 is None, 'lupa is not installed: pip install lupa')
class HitValues(unittest.TestCase):
    def setUp(self):
        self.lua = lua51.LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute(FAKE_GAME)
        with open(MODULE, encoding='utf-8') as f:
            self.lua.execute(f.read())
        self.hit = self.lua.globals().hit

    def test_player_values_not_the_npc_amount(self):
        # (class, what the stand-in read) -> what the client's player takes
        cases = [
            ('npc_zombie', 20, (20, 'swipe', False)),
            ('npc_headcrab', 10, (10, 'leap', False)),
            ('npc_headcrab_fast', 10, (10, 'leap', False)),
            ('npc_headcrab_armored', 10, (10, 'leap', False)),
            ('npc_headcrab_black', 5, (25, 'bite', False)),
            ('npc_manhack', 1, (15, 'cut', False)),
            ('npc_manhack', 101, (15, 'cut', False)),
        ]
        for class_, read, want in cases:
            with self.subTest(class_=class_, read=read):
                self.assertEqual(self.hit(class_, read), want)

    def test_soldier_bullet_and_grenade(self):
        self.assertEqual(self.hit('npc_combine_s', 7), (7, 'bullet', False))
        self.assertEqual(self.hit('npc_combine_s', 12), (12, 'bullet', False))
        self.assertEqual(self.hit('npc_combine_s', 68), (68, 'grenade', True))
        self.assertEqual(self.hit('npc_combine_s', 3), (3, 'grenade', True))
        self.assertEqual(self.hit('item_hlvr_grenade_frag', 40), (40, 'grenade', True))

    def test_soldier_grenade_bump_not_counted(self):
        # HM-322: its grenade bouncing off the stand-in reads 1 or 2
        self.assertIsNone(self.hit('npc_combine_s', 1)[0])
        self.assertIsNone(self.hit('npc_combine_s', 2)[0])

    def test_skill_cvars_win(self):
        self.lua.execute('_cv.sk_zombie_dmg_one_slash = 5; _cv.sk_npc_dmg_smg1 = 11')
        self.assertEqual(self.hit('npc_zombie', 20), (5, 'swipe', False))
        self.assertEqual(self.hit('npc_combine_s', 11), (11, 'bullet', False))
        self.assertEqual(self.hit('npc_combine_s', 7), (7, 'grenade', True))

    def test_not_counted(self):
        for class_ in ('player', 'trigger_hurt', 'worldent', 'npc_barnacle', 'npc_vr_citizen_male',
                       'npc_zombie_blind', '-'):
            with self.subTest(class_=class_):
                self.assertIsNone(self.hit(class_, 20)[0])


if __name__ == '__main__':
    unittest.main()
