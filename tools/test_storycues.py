"""Tests for tools/storycues.py's wirings and tools/randomlogic.py's sub-maps
on made-up entities (HM-355).

    python tools/test_storycues.py
"""
import os, re, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import randomlogic  # noqa: E402
import storycues  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STORY_LUA = os.path.join(ROOT, 'addon', 'hlamp', 'scripts', 'vscripts', 'hlamp_story.lua')


def conn(out, target, inp, param='', delay=0, times=-1):
    return dict(m_outputName=out, m_targetName=target, m_inputName=inp,
                m_overrideParam=param, m_flDelay=delay, m_nTimesToFire=times)


def ent(classname, name=None, conns=(), **kv):
    props = dict(classname=classname, **kv)
    if name:
        props['targetname'] = name
    return (props, list(conns))


def rows(ents):
    return [(r['kind'], r['target'], r['input'], r['param'], r['source'], r['output'], r['delay'], r['load'])
            for r in storycues.rows_from(ents)]


class Wirings(unittest.TestCase):
    def test_a_pigeon_flying_off_is_an_anim_cue(self):
        got = rows([
            ent('prop_dynamic', 'pigeon_a'),
            ent('trigger_once', 'pigeon_trigger', [
                conn('OnTrigger', 'pigeon_a', 'SetAnimation', 'fly_off'),
                conn('OnTrigger', 'pigeon_a', 'Kill', delay=5),
            ]),
        ])
        # The fly-off is a cue; the removal stays the shared world's state.
        self.assertEqual(got, [('anim', 'pigeon_a', 'SetAnimation', 'fly_off', 'pigeon_trigger',
                                'OnTrigger', 0.0, False)])

    def test_the_new_classes_and_their_kinds(self):
        targets = [('prop_dynamic_override', 'heli', 'TurnOn', 'anim'),
                   ('info_particle_system', 'fx', 'StopPlayEndCap', 'particle'),
                   ('env_spark', 'spark', 'SparkOnce', 'particle'),
                   ('light_spot', 'lamp', 'TurnOff', 'light'),
                   ('func_brush', 'block', 'Disable', 'brush'),
                   ('env_shake', 'rumble', 'StartShake', 'shake'),
                   ('func_rotating', 'drum', 'Toggle', 'mover'),
                   ('point_entity_fader', 'fader', 'Start', 'anim')]
        ents = [ent(c, n) for c, n, _, _ in targets]
        ents.append(ent('logic_relay', 'relay', [conn('OnTrigger', n, i) for _, n, i, _ in targets]))
        got = {(r[1], r[0]) for r in rows(ents)}
        self.assertEqual(got, {(n, k) for _, n, _, k in targets})

    def test_parent_and_kill_are_never_cues(self):
        got = rows([
            ent('prop_dynamic', 'baton'),
            ent('info_particle_system', 'beam'),
            ent('logic_relay', 'relay', [
                conn('OnTrigger', 'baton', 'SetParent', 'cop'),
                conn('OnTrigger', 'baton', 'SetParentAttachment', 'hand'),
                conn('OnTrigger', 'baton', 'Kill'),
                conn('OnTrigger', 'beam', 'Kill'),
                conn('OnTrigger', 'beam', 'SetControlPoint', '1: target'),
            ]),
        ])
        self.assertEqual(got, [])

    def test_a_load_wiring_is_marked_and_a_param_encoded(self):
        got = rows([
            ent('prop_dynamic', 'sign'),
            ent('logic_auto', None, [conn('OnMapSpawn', 'sign', 'Color', '255 0 0', delay=2)]),
        ])
        self.assertEqual(len(got), 1)
        kind, target, inp, param, source, _, delay, load = got[0]
        self.assertEqual((kind, inp, param, delay, load), ('anim', 'Color', '255%200%200', 2.0, True))
        self.assertTrue(source.startswith('logic_auto@'))

    def test_every_kind_is_known_to_the_addon(self):
        # The addon's S.cueKind says what a late joiner does with each kind;
        # a kind it doesn't name would fall to "once" by accident.
        with open(STORY_LUA, encoding='utf-8') as f:
            lua = f.read()
        body = lua[lua.index('function S.cueKind'):]
        body = body[:body.index('\nend')]
        named = set(re.findall(r'kind == "(\w+)"', body))
        for cls, (kind, _) in storycues.CUE_CLASSES.items():
            if kind in ('scene', 'sound', 'speech', 'fade'):
                continue  # once, or state by input (HM-51)
            self.assertIn(kind, named, cls)

    def test_a_graph_actor_is_an_anim_cue_and_other_actors_are_not(self):
        # HM-361: the snark's graph parameters and look are cues; Olga's
        # (a scene puppet, HM-120) stay hers to the shared world.
        snark = 'models/creatures/snark/snark.vmdl'
        got = rows([
            ent('generic_actor', 'snark', model=snark),
            ent('generic_actor', 'olga', model='models/characters/olga/olga.vmdl'),
            ent('trigger_multiple', 'trigger_cantouch', [
                conn('OnStartTouch', 'snark', 'SetAnimGraphParameter', 'b_hungry=true'),
                conn('OnStartTouch', 'snark', 'ForceLookAtTarget', '!player'),
                conn('OnStartTouch', 'snark', 'Kill'),
                conn('OnStartTouch', 'olga', 'SetAnimGraphParameter', 'b_wave=true'),
            ]),
        ])
        self.assertEqual(sorted((r[0], r[1], r[2], r[3]) for r in got), [
            ('anim', 'snark', 'ForceLookAtTarget', '!player'),
            ('anim', 'snark', 'SetAnimGraphParameter', 'b_hungry%3Dtrue'),
        ])

    def test_the_addon_names_the_same_graph_actors(self):
        npcs = os.path.join(os.path.dirname(STORY_LUA), 'hlamp_npcs.lua')
        with open(npcs, encoding='utf-8') as f:
            lua = f.read()
        body = lua[lua.index('local GRAPH_ACTORS = {'):]
        body = body[:body.index('\n}')]
        self.assertEqual(set(re.findall(r'\["([^"]+)"\] = true', body)), set(storycues.GRAPH_ACTORS))


class SubMaps(unittest.TestCase):
    def test_a_skybox_reference_names_its_sub_map(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, 'm1'))
            open(os.path.join(d, 'm1', 'm1_skybox.vpk'), 'wb').close()
            ents = [ent('skybox_reference', None, **{'#6bbbd269': 'maps/m1/m1_skybox.vmap'}),
                    ent('skybox_reference', None, **{'#6bbbd269': 'maps/m1/missing.vmap'}),
                    ent('prop_dynamic', 'x', model='maps/m1/thing.vmap')]
            self.assertEqual(randomlogic.sub_maps(ents, d), [os.path.join(d, 'm1', 'm1_skybox.vpk')])

    def test_no_skybox_no_sub_map(self):
        self.assertEqual(randomlogic.sub_maps([ent('skybox_reference', None)], '.'), [])


if __name__ == '__main__':
    unittest.main()
