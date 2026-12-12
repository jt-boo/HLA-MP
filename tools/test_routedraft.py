"""Tests for tools/routedraft.py on small made-up entity lumps (HM-84).

    python tools/test_routedraft.py
"""
import os, sys, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import routedraft  # noqa: E402


def ent(cls, origin, name=None, box=None, conns=(), **kv):
    p = dict(classname=cls, origin='%g %g %g' % tuple(origin), **kv)
    if name:
        p['targetname'] = name
    if box:
        p['_box'] = box
    return p, [dict(m_outputName='OnTrigger', m_targetName=t, m_inputName=i) for t, i in conns]


def trig(name, x, y, z=0, cls='trigger_once', half=32, conns=(), **kv):
    """A trigger volume 64 wide and 128 high whose floor is z."""
    b = ([x - half, y - half, z], [x + half, y + half, z + 128])
    return ent(cls, (x, y, z + 64), name, b, conns, **kv)


def boxof(p):
    return p.get('_box')


def names(pts, order):
    return [pts[k]['name'] for k in order]


class Ordering(unittest.TestCase):
    def test_nearest_next(self):
        ents = [trig('far', 300, 0), trig('near', 100, 0), trig('mid', 200, 0)]
        pts, _ = routedraft.walk_points(ents, boxof)
        self.assertEqual(names(pts, routedraft.order_points([0, 0, 0], pts)), ['near', 'mid', 'far'])

    def test_a_trigger_comes_after_the_trigger_that_enables_it(self):
        ents = [trig('opener', 400, 0, conns=[('gate', 'Enable')]),
                trig('gate', 100, 0, startdisabled='true')]
        pts, _ = routedraft.walk_points(ents, boxof)
        self.assertEqual(names(pts, routedraft.order_points([0, 0, 0], pts)), ['opener', 'gate'])

    def test_a_side_room_is_done_before_the_far_end(self):
        # Nearest next goes up the corridor first (the next corridor point is
        # nearer than the side room) and would come back for the room; the
        # level change is at the corridor's end, so the room comes first.
        ents = [trig('c1', 0, 300), trig('c2', 0, 600), trig('c3', 0, 900),
                trig('room', 450, 0)]
        pts, _ = routedraft.walk_points(ents, boxof)
        order = routedraft.order_points([0, 0, 0], pts, end=[0, 1200, 0])
        self.assertEqual(names(pts, order), ['room', 'c1', 'c2', 'c3'])

    def test_big_volumes_are_left_out(self):
        ents = [trig('small', 100, 0), trig('huge', 0, 0, half=2000)]
        pts, big = routedraft.walk_points(ents, boxof)
        self.assertEqual([q['name'] for q in pts], ['small'])
        self.assertEqual(big, ['trigger_once huge'])

    def test_a_point_stands_on_the_floor_the_lump_shows(self):
        ents = [trig('t', 0, 0, z=-40), ent('prop_physics', (10, 5, -38))]
        pts, _ = routedraft.walk_points(ents, boxof)
        self.assertEqual(pts[0]['at'], [0, 0, -38])
        self.assertTrue(pts[0]['floor'])
        ents = [trig('t', 0, 0, z=-40), ent('npc_barnacle', (10, 5, 60))]
        pts, _ = routedraft.walk_points(ents, boxof)
        self.assertEqual(pts[0]['at'], [0, 0, 24])  # the middle: a barnacle is on a ceiling
        self.assertFalse(pts[0]['floor'])


def change_map(trigger_name, floor_z, landmark_z, floor=True):
    b = ([-100, -100, -200], [100, 100, 100])
    ents = [ent('trigger_changelevel', (0, 0, 0), trigger_name, b, map='b_map', landmark='lm'),
            ent('info_landmark', (50, 0, landmark_z), 'lm')]
    if floor:
        ents.append(ent('path_corner', (0, 0, floor_z)))
    return ents


class ChangeLines(unittest.TestCase):
    def line(self, ents):
        trig_, b, lm = routedraft.level_change(ents, boxof, 'b_map')
        return routedraft.change_line(ents, 'b_map', trig_, b, lm).splitlines()[-1]

    def test_standing_in_the_middle_on_its_floor(self):
        self.assertEqual(self.line(change_map('to_b', 0, 30)), 'change b_map 0 0 0')

    def test_a_middle_in_the_air_fires_the_trigger_from_its_landmark(self):
        self.assertEqual(self.line(change_map('to_b', -190, 0)), 'change b_map 50 0 0 to_b')
        self.assertEqual(self.line(change_map('to_b', 0, 0, floor=False)), 'change b_map 50 0 0 to_b')

    def test_a_trigger_with_no_name_is_stood_in(self):
        # On its landmark when the landmark is inside it, else in its middle.
        self.assertEqual(self.line(change_map(None, 0, 0, floor=False)), 'change b_map 50 0 0')
        line = self.line(change_map(None, 0, 400, floor=False))
        self.assertTrue(line.startswith('change b_map 0 0 -50   # CHECK'), line)

    def test_a_map_command_is_fired_and_loaded(self):
        """HM-90: a1_intro_world's end: a relay sends `map ...` to a
        point_clientcommand; the draft fires the relay and loads the map."""
        relay = ent('logic_relay', (0, 0, 0), 'relay_stun_player')
        relay[1].append(dict(m_outputName='OnTrigger', m_targetName='command_change_level',
                             m_inputName='Command', m_overrideParam='map b_map', m_flDelay=1.5))
        ents = [relay, ent('point_clientcommand', (0, 0, 0), 'command_change_level')]
        self.assertEqual(routedraft.load_lines(ents, 'b_map')[1:],
                         ['fire host relay_stun_player Trigger', 'load b_map'])
        self.assertIsNone(routedraft.load_lines(ents, 'c_map'))
        lines, _ = routedraft.draft_map('a_map', ents, boxof, [0, 0, 0], '', 'b_map')
        self.assertIn('load b_map', lines)
        self.assertFalse(any('CHECK' in ln for ln in lines if 'trigger_changelevel' in ln))

    def test_an_enabled_trigger_is_taken_first(self):
        ents = change_map('to_b', 0, 30)
        ents.insert(0, ent('trigger_changelevel', (900, 0, 0), 'old', ([890] * 3, [910] * 3),
                           map='b_map', landmark='lm', startdisabled='true'))
        self.assertEqual(routedraft.level_change(ents, boxof, 'b_map')[0].get('targetname'), 'to_b')


class WholeDraft(unittest.TestCase):
    def maps(self):
        a = [ent('info_player_start', (0, 0, 0)),
             trig('a_one', 200, 0),
             ent('prop_door_rotating_physics', (220, 30, 0), 'a_door', locked='true'),
             ent('npc_zombie', (230, -40, 0), 'a_zombie'),
             ent('trigger_changelevel', (600, 0, 64), 'to_b', ([550, -50, 0], [650, 50, 128]),
                 map='b_map', landmark='lm'),
             ent('info_landmark', (600, 0, 0), 'lm'),
             ent('path_corner', (600, 0, 0))]
        # In b_map the shared landmark is somewhere else; the walk starts there.
        b = [ent('info_landmark', (-1000, 0, 0), 'lm'),
             trig('b_far', -1000, 900), trig('b_near', -1000, 300),
             ent('info_hlvr_holo_hacking_plug', (-1000, 320, 10), 'b_plug', puzzletype='1')]
        return {'a_map': (a, boxof), 'b_map': (b, boxof)}

    def test_draft(self):
        maps = self.maps()
        text = routedraft.draft(['a_map', 'b_map'], maps.__getitem__)
        lines = [ln for ln in text.splitlines()]
        self.assertTrue(lines[0].startswith('# DRAFT route'))
        code = [ln.split('#')[0].strip() for ln in lines if ln.split('#')[0].strip()]
        self.assertEqual(code[0], 'map a_map')
        self.assertEqual(code[1:4], ['step 1: trigger_once a_one', 'go 200 0 64',
                                     'step level change to b_map'])
        self.assertEqual(code[4], 'change b_map 600 0 0')
        self.assertEqual(code[5:9], ['step 1: trigger_once b_near', 'go -1000 300 64',
                                     'step 2: trigger_once b_far', 'go -1000 900 64'])
        self.assertIn('#   near: door a_door (locked)', lines)
        self.assertIn('#   near: enemy npc_zombie a_zombie', lines)
        self.assertIn('#   near: hack b_plug (point-search)', lines)
        self.assertIn('# from landmark lm at -1000 0 0', lines)
        # b_map is no campaign map: no level change after it.
        self.assertEqual(code[-1], 'go -1000 900 64')

    def test_route_rules(self):
        """The draft keeps route.rs's rules: one `map` first, every action
        inside a step, go and change with numbers."""
        text = routedraft.draft(['a_map', 'b_map'], self.maps().__getitem__)
        seen_map = in_step = False
        for raw in text.splitlines():
            w = raw.split('#')[0].split()
            if not w:
                continue
            if w[0] == 'map':
                self.assertFalse(seen_map)
                seen_map = True
                continue
            self.assertTrue(seen_map)
            if w[0] == 'step':
                self.assertGreater(len(w), 1)
                in_step = True
                continue
            self.assertTrue(in_step)
            self.assertIn(w[0], ('go', 'change'))
            nums = w[1:4] if w[0] == 'go' else w[2:5]
            [float(x) for x in nums]

    def test_against(self):
        text = routedraft.draft(['a_map', 'b_map'], self.maps().__getitem__)
        rows = routedraft.compare('map a_map\nstep s\ngo 210 0 64\nchange b_map 600 0 0\n', text)
        self.assertEqual([r.split()[-2] for r in rows], ['10', '0'])


if __name__ == '__main__':
    unittest.main()
