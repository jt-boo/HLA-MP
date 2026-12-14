"""Tests for the addon's whole-world track recorder, hlamp_wtrack.lua (HM-261).

    python tools/test_wtrack.py

Runs the module in Lua 5.1 (the game's VScript Lua) through lupa, with a
fake game around it: a clock, a console that collects printed lines, a
list of fake entities and the main script's think. It checks the sample
format, the skip-if-unchanged rule, which entities are recorded, the keys,
spreading a sample over frames, and that the recorder only ever calls an
entity's Get* methods. Without lupa (pip install lupa) the tests are
skipped, and say so.
"""
import os
import unittest

try:
    from lupa import lua51
except ImportError:  # pragma: no cover
    lua51 = None

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VSCRIPTS = os.path.join(ROOT, 'addon', 'hlamp', 'scripts', 'vscripts')

FAKE_GAME = r'''
_t = 0
function Time() return _t end
function GetMapName() return "testmap" end
function IsValidEntity(e) return e ~= nil and rawget(e, "_valid") == true end
function UTIL_Remove(e) end
HLAMP_PROTOCOL = 3
_out = {}
function print(s) table.insert(_out, s) end
_cmds = {}
Convars = { RegisterCommand = function(self, name, fn) _cmds[name] = fn end }
_thinks = {}
thisEntity = { SetContextThink = function(self, name, fn, d) _thinks[name] = fn end }
_ents = {}
Entities = {
    First = function(self) return _ents[1] end,
    Next = function(self, e)
        for i, x in ipairs(_ents) do
            if x == e then return _ents[i + 1] end
        end
        return nil
    end,
}
_touched = {}
local function vec(x, y, z) return { x = x, y = y, z = z } end
local methods = {
    GetClassname = function(e) return e._c end,
    GetName = function(e) return e._n end,
    GetEntityIndex = function(e) return e._i end,
    GetAbsOrigin = function(e) return vec(e._o[1], e._o[2], e._o[3]) end,
    GetAnglesAsVector = function(e) return vec(-0.01, e._yaw, 0) end,
    GetSequence = function(e) return e._s end,
    GetCycle = function(e) return e._y end,
    GetRenderAlpha = function(e) return e._al end,
    GetMoveParent = function(e) return rawget(e, "_p") end,
    GetAttachmentOrigin = function(e, n)
        local a = rawget(e, "_at") or { 0, 0, 0 }
        return vec(e._o[1] + a[1], e._o[2] + a[2], e._o[3] + a[3])
    end,
}
local meta = { __index = function(e, k)
    _touched[k] = true
    return methods[k]
end }
_nexti = 100
function mk(c, n, x, y, z)
    _nexti = _nexti + 1
    local e = setmetatable({ _valid = true, _c = c, _n = n, _i = _nexti, _o = { x, y, z }, _yaw = 0,
        _s = "idle", _y = 0, _al = 255 }, meta)
    table.insert(_ents, e)
    return e
end
function kill(e)
    e._valid = false
    for i, x in ipairs(_ents) do
        if x == e then table.remove(_ents, i) break end
    end
end
function think() return _thinks.hlamp_wtrack() end
function cmd(...) _cmds.hlamp_wtrack(nil, ...) end
function take()
    local o = _out
    _out = {}
    return o
end
'''


def load(lua, name):
    with open(os.path.join(VSCRIPTS, name + '.lua'), encoding='utf-8') as f:
        lua.execute(f.read())


@unittest.skipIf(lua51 is None, 'lupa is not installed (pip install lupa): the recorder is not tested')
class WtrackTest(unittest.TestCase):
    def setUp(self):
        self.lua = lua51.LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute(FAKE_GAME)
        self.lua.execute('HLAMP = {}')
        load(self.lua, 'hlamp_core')
        self.lua.execute('HLAMP.owner = thisEntity')
        load(self.lua, 'hlamp_wtrack')
        self.g = self.lua.globals()

    def run_lua(self, code):
        return self.lua.execute(code)

    def lines(self):
        return list(self.g.take().values())

    def tick(self, t):
        self.g._t = t
        return self.g.think()

    def sample(self, t):
        """One think at game time t; the TRK* lines it printed (tag, fields)."""
        self.tick(t)
        out = []
        for line in self.lines():
            parts = line.split(' ')
            self.assertEqual(parts[:2], ['HLAMP', '3'], line)
            fields = dict(p.split('=', 1) for p in parts[3:])
            out.append((parts[2], fields))
        return out

    def test_nothing_runs_until_started(self):
        self.run_lua('mk("prop_physics", "box", 1, 2, 3)')
        self.assertIsNone(self.g._thinks.hlamp_wtrack)
        self.assertEqual(self.lines(), [])

    def test_first_sample_sends_every_visible_entity_in_the_format(self):
        self.run_lua('''
            heli = mk("npc_furniture", "205_6575_heli", 141.5, 1246.9, 823.0)
            heli._at = { 14.8, 394.7, 9.7 }; heli._s = "vista"; heli._y = 0.02
            mk("logic_relay", "relay_helicopter_buzz", 0, 0, 0)
            mk("trigger_once", "t", 0, 0, 0)
            mk("prop_dynamic", "hlamp_head_1", 0, 0, 0)
            sky = mk("skybox_reference", "@skybox_reference", 3547.8, 1297.9, 0)
            train = mk("func_movelinear", "@traincar_movelinear", 2107.8, 4785.9, 800)
            sky._p = train
            HLAMP.world = { role = "host", idOf = { [heli] = 42 } }
        ''')
        self.run_lua('cmd("start", "5", "the_opening")')
        out = self.sample(0.0)
        tags = [t for t, _ in out]
        self.assertEqual(tags[0], 'TRKSTART')
        self.assertEqual(out[0][1]['label'], 'the_opening')
        self.assertEqual(out[0][1]['role'], 'host')
        ents = {f['key']: f for t, f in out if t == 'TRKE'}
        self.assertEqual(sorted(ents), ['func_movelinear/@traincar_movelinear/1',
                                        'npc_furniture/205_6575_heli/1',
                                        'skybox_reference/@skybox_reference/1'])
        self.assertEqual(ents['skybox_reference/@skybox_reference/1']['pk'],
                         'func_movelinear/@traincar_movelinear/1')
        self.assertEqual(ents['npc_furniture/205_6575_heli/1']['w0'], '1')
        self.assertEqual(ents['npc_furniture/205_6575_heli/1']['bo'], '141.5,1246.9,823.0')
        trk = [f for t, f in out if t == 'TRK']
        self.assertEqual(len(trk), 3)
        heli = next(f for f in trk if f['i'] == ents['npc_furniture/205_6575_heli/1']['i'])
        self.assertEqual(heli, {'t': '0.00', 'i': heli['i'], 'o': '141.5,1246.9,823.0', 'a': '0.0,0.0,0.0',
                                's': 'vista', 'y': '0.02', 'al': '255', 'p': '-', 'at': '14.8,394.7,9.7',
                                'id': '42'})
        sky = next(f for f in trk if f['i'] == ents['skybox_reference/@skybox_reference/1']['i'])
        self.assertEqual(sky['p'], 'func_movelinear/@traincar_movelinear/1')
        # Every TRKE comes before its entity's first TRK line.
        first = {}
        for n, (t, f) in enumerate(out):
            first.setdefault((t, f.get('i')), n)
        for f in trk:
            self.assertLess(first[('TRKE', f['i'])], first[('TRK', f['i'])])
        self.assertEqual(tags[-1], 'TRKSAMPLE')
        self.assertEqual(out[-1][1]['n'], '3')
        self.assertEqual(out[-1][1]['changed'], '3')

    def test_only_what_changed_is_sent(self):
        self.run_lua('''
            a = mk("prop_dynamic", "heli_01", 0, 0, 0)
            b = mk("prop_physics", "box", 5, 5, 5)
            c = mk("func_door", "door", 9, 9, 9)
        ''')
        self.run_lua('cmd("start")')
        self.sample(0.0)
        # Before the period is up: nothing.
        self.assertEqual(self.sample(0.1), [])
        # Nothing changed: only the sample's own line.
        out = self.sample(0.2)
        self.assertEqual([t for t, _ in out], ['TRKSAMPLE'])
        self.assertEqual(out[0][1]['changed'], '0')
        # A change under the printed precision is no change.
        self.run_lua('b._o[1] = 5.01')
        out = self.sample(0.4)
        self.assertEqual([t for t, _ in out], ['TRKSAMPLE'])
        # One moves, one plays on, one turns invisible: three lines, no TRKE again.
        self.run_lua('a._y = 0.25; b._o[3] = 40; c._al = 0')
        out = self.sample(0.65)
        self.assertEqual([t for t, _ in out], ['TRK', 'TRK', 'TRK', 'TRKSAMPLE'])
        by_i = {f['i']: f for t, f in out if t == 'TRK'}
        self.assertEqual(by_i[str(self.g.a._i)]['y'], '0.25')
        self.assertEqual(by_i[str(self.g.b._i)]['o'], '5.0,5.0,40.0')
        self.assertEqual(by_i[str(self.g.c._i)]['al'], '0')

    def test_gone_and_new_entities(self):
        self.run_lua('a = mk("prop_physics", "gib", 0, 0, 0)')
        self.run_lua('cmd("start", "5")')
        self.sample(0.0)
        self.run_lua('kill(a); b = mk("prop_physics", "gib", 50, 0, 0)')
        out = self.sample(0.2)
        gone = [f for t, f in out if t == 'TRKGONE']
        self.assertEqual(gone, [{'t': '0.20', 'i': str(self.g.a._i), 'key': 'prop_physics/gib/1'}])
        new = [f for t, f in out if t == 'TRKE']
        self.assertEqual(len(new), 1)
        self.assertEqual(new[0]['key'], 'prop_physics/gib/2')
        self.assertEqual(new[0]['w0'], '0')
        self.assertEqual(new[0]['born'], '0.20')

    def test_angles_print_the_same_in_both_games(self):
        self.run_lua('a = mk("npc_furniture", "heli", 0, 0, 0); a._yaw = 355')
        self.run_lua('b = mk("npc_furniture", "heli2", 0, 0, 0); b._yaw = -5')
        self.run_lua('cmd("start")')
        out = self.sample(0.0)
        angles = [f['a'] for t, f in out if t == 'TRK']
        self.assertEqual(angles, ['0.0,-5.0,0.0', '0.0,-5.0,0.0'])

    def test_the_clients_cue_copies_have_the_hosts_key(self):
        self.run_lua('mk("prop_dynamic", "traincar_door_prop_hlampcue", 0, 0, 0)')
        self.run_lua('cmd("start")')
        out = self.sample(0.0)
        e = next(f for t, f in out if t == 'TRKE')
        self.assertEqual(e['key'], 'prop_dynamic/traincar_door_prop/1')
        self.assertEqual(e['n'], 'traincar_door_prop_hlampcue')

    def test_a_sample_is_spread_over_frames(self):
        self.run_lua('for k = 1, 300 do mk("prop_physics", "p" .. k, k, 0, 0) end')
        self.run_lua('cmd("start", "5")')
        out = self.sample(0.0)
        # The first frame reads the minimum chunk (no frame time known yet).
        self.assertEqual(len([1 for t, _ in out if t == 'TRK']), 64)
        self.assertNotIn('TRKSAMPLE', [t for t, _ in out])
        # At 20 frames a second a 0.2 s period has 4 frames: 75 a frame.
        total = 64
        frames = 1
        t = 0.0
        while True:
            t += 0.05
            out = self.sample(t)
            frames += 1
            total += len([1 for k, _ in out if k == 'TRK'])
            done = [f for k, f in out if k == 'TRKSAMPLE']
            if done:
                break
        self.assertEqual(total, 300)
        self.assertEqual(done[0]['frames'], str(frames))
        self.assertLessEqual(frames, 5)

    def test_full_and_restart_send_everything_again(self):
        self.run_lua('a = mk("prop_physics", "box", 0, 0, 0)')
        self.run_lua('cmd("start")')
        self.sample(0.0)
        self.run_lua('cmd("full")')
        self.lines()
        out = self.sample(0.2)
        self.assertEqual([t for t, _ in out], ['TRK', 'TRKSAMPLE'])
        self.run_lua('cmd("start", "5", "next_step")')
        out = [l.split(' ')[2] for l in self.lines()]
        self.assertEqual(out, ['TRKSTOP', 'TRKSTART'])
        out = self.sample(0.4)
        self.assertEqual([t for t, _ in out], ['TRKE', 'TRK', 'TRKSAMPLE'])

    def test_stop_ends_the_think_and_reports(self):
        self.run_lua('mk("prop_physics", "box", 0, 0, 0)')
        self.run_lua('cmd("start")')
        self.sample(0.0)
        self.g._t = 1.5
        self.run_lua('cmd("stop")')
        out = self.lines()
        self.assertEqual(len(out), 1)
        fields = dict(p.split('=', 1) for p in out[0].split(' ')[3:])
        self.assertEqual(out[0].split(' ')[2], 'TRKSTOP')
        self.assertEqual(fields['samples'], '1')
        self.assertEqual(fields['why'], 'asked')
        self.assertEqual(fields['secs'], '1.50')
        self.assertIsNone(self.tick(1.6))
        self.assertEqual(self.lines(), [])

    def test_it_only_reads(self):
        self.run_lua('''
            local t = mk("func_movelinear", "train", 0, 0, 0)
            local s = mk("skybox_reference", "sky", 0, 0, 0); s._p = t
            mk("npc_furniture", "heli", 1, 1, 1)
        ''')
        self.run_lua('cmd("start")')
        for k in range(5):
            self.run_lua('_ents[3]._o[1] = _ents[3]._o[1] + 10')
            self.sample(k * 0.2)
        touched = sorted(self.g._touched.keys())
        self.assertTrue(touched)
        for name in touched:
            self.assertTrue(name.startswith('Get'), 'the recorder used ' + name)


if __name__ == '__main__':
    unittest.main()
