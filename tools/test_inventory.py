"""Tests for tools/inventory.py on small made-up entity lists (HM-272).

    python tools/test_inventory.py
"""
import os, struct, sys, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import entlump  # noqa: E402
import inventory  # noqa: E402


class Kinds(unittest.TestCase):
    def test_each_kind(self):
        for cls, k in (('npc_headcrab', 'npc'), ('npc_zombie_blind', 'npc'),
                       ('ai_relationship', 'npc'), ('trigger_blind_zombie_sound_area', 'npc'),
                       ('npc_furniture', 'logic'), ('scripted_sequence', 'logic'),
                       ('logic_relay', 'logic'), ('func_tracktrain', 'logic'),
                       ('prop_dynamic', 'logic'), ('prop_physics_override', 'touch'),
                       ('item_hlvr_weapon_shotgun', 'touch'), ('phys_hinge', 'touch'),
                       ('prop_door_rotating_physics', 'touch'), ('env_fade', 'effects'),
                       ('snd_soundscape', 'effects'), ('light_spot', 'effects'),
                       ('trigger_once', 'triggers'), ('filter_multi', 'triggers'),
                       ('logic_autosave', 'triggers'), ('logic_handsup_listener', 'triggers'),
                       ('info_landmark', 'triggers'), ('info_hlvr_equip_player', 'player'),
                       ('info_notepad', 'editor'), ('env_cubemap_box', 'editor')):
            self.assertEqual(inventory.kind(cls), k, cls)

    def test_exact_beats_prefix(self):
        # logic_ is map logic, but the autosave and hands-up listener are checks.
        self.assertEqual(inventory.kind('logic_timer'), 'logic')
        self.assertEqual(inventory.kind('logic_autosave'), 'triggers')
        # env_ is effects, but cubemaps are baked.
        self.assertEqual(inventory.kind('env_shake'), 'effects')
        self.assertEqual(inventory.kind('env_cubemap'), 'editor')

    def test_unknown_is_unsorted(self):
        self.assertEqual(inventory.kind('made_up_thing'), 'unsorted')
        inv = inventory.inventory([('m1', 1, ['made_up_thing'])])
        self.assertEqual(inv['made_up_thing']['kind'], 'unsorted')


MAPS = [
    ('a', 1, ['logic_relay', 'prop_physics', 'prop_physics', 'npc_headcrab_x']),
    ('b', 1, ['prop_physics', 'trigger_once']),
    ('c', 2, ['trigger_once', 'npc_zombie', 'logic_relay', 'logic_relay', 'logic_relay']),
    ('d', 4, ['npc_strider', 'prop_physics']),
]


class FirstAppearance(unittest.TestCase):
    def test_first_map_and_order(self):
        inv = inventory.inventory(MAPS)
        self.assertEqual(list(inv), ['logic_relay', 'npc_headcrab_x', 'prop_physics',
                                     'trigger_once', 'npc_zombie', 'npc_strider'])
        self.assertEqual(inv['trigger_once']['first'], (1, 'b'))
        self.assertEqual(inv['npc_zombie']['first'], (2, 'c'))
        self.assertEqual(inv['npc_strider']['first'], (4, 'd'))

    def test_counts_per_map(self):
        inv = inventory.inventory(MAPS)
        self.assertEqual(dict(inv['prop_physics']['counts']), {'a': 2, 'b': 1, 'd': 1})
        self.assertEqual(dict(inv['logic_relay']['counts']), {'a': 1, 'c': 3})

    def test_range(self):
        self.assertEqual(inventory.parse_range('1-3'), (1, 3))
        self.assertEqual(inventory.parse_range('4'), (4, 4))
        self.assertTrue(inventory.in_range(3, (1, 3)))
        self.assertFalse(inventory.in_range(4, (1, 3)))
        self.assertTrue(inventory.in_range(9, None))


PAGE = """# Requirements

## Chapters 1 to 3

### Things a player touches (HM-273)

#### `prop_physics`, `prop_physics_override`

- **First in:** a (chapter 1).

### Map logic (HM-274)

- `logic_relay` (a)
- `trigger_once` (b)
- see `npc_zombie` later: a line that doesn't start with a class

## Nothing to replicate

- `info_notepad`: a note for the map's makers.
- `no_such_class`: a typo.
"""


class Check(unittest.TestCase):
    def test_entries(self):
        have = inventory.page_entries(PAGE)
        self.assertEqual(have, {'prop_physics', 'prop_physics_override', 'logic_relay',
                                'trigger_once', 'info_notepad', 'no_such_class'})

    def test_missing_in_range_only(self):
        inv = inventory.inventory(MAPS + [('e', 1, ['info_notepad'])])
        missing, unknown = inventory.check(inv, PAGE, (1, 3))
        # npc_strider is chapter 4: out of range, not missing.
        self.assertEqual(missing, ['npc_headcrab_x', 'npc_zombie'])
        self.assertEqual(unknown, ['no_such_class', 'prop_physics_override'])

    def test_removing_an_entry_is_reported(self):
        inv = inventory.inventory(MAPS)
        missing, _ = inventory.check(inv, PAGE.replace('- `trigger_once` (b)\n', ''), (1, 1))
        self.assertIn('trigger_once', missing)

    def test_complete_page(self):
        inv = inventory.inventory(MAPS)
        page = PAGE + '- `npc_headcrab_x` (a)\n- `npc_zombie` (c)\n'
        self.assertEqual(inventory.check(inv, page, (1, 3))[0], [])


def soldier(model, **kw):
    return dict(classname='npc_combine_s', model='models/characters/%s/%s.vmdl' % (model, model), **kw)


# HM-285: maps with whole entities, for the variants.
VMAPS = [
    ('a', 1, [soldier('combine_grunt'), soldier('combine_grunt'),
              dict(classname='npc_zombie', revivable=False), dict(classname='prop_physics')]),
    ('b', 4, [soldier('combine_grunt'), soldier('combine_captain'),
              # A key the shared reader can't name comes as its hash.
              {'classname': 'npc_zombie',
               '#%08x' % entlump.murmur2(b'revivable'): True},
              dict(classname='npc_strider', model='models/strider.vmdl'),
              dict(classname='item_hlvr_prop_battery', interactas='Battery_Special')]),
    ('c', 5, [soldier('combine_captain'), soldier('combine_suppressor'),
              dict(classname='npc_strider', model='models/strider_b.vmdl'),
              dict(classname='item_hlvr_prop_battery', interactas='battery_special')]),
]


def vinv():
    inv = inventory.inventory([(m, ch, [str(p['classname']) for p in ents])
                               for m, ch, ents in VMAPS])
    return inv, inventory.variants(VMAPS)


class Variants(unittest.TestCase):
    def test_values_first_seen_and_counts(self):
        _, var = vinv()
        cap = ('npc_combine_s', 'model', 'combine_captain')
        self.assertEqual(var[cap]['first'], (4, 'b'))
        self.assertEqual(dict(var[cap]['counts']), {'b': 1, 'c': 1})
        self.assertEqual(dict(var[('npc_combine_s', 'model', 'combine_grunt')]['counts']),
                         {'a': 2, 'b': 1})
        # By its hash, and in lower case.
        self.assertEqual(var[('npc_zombie', 'revivable', 'true')]['first'], (4, 'b'))
        self.assertIn(('npc_zombie', 'revivable', 'false'), var)
        # Spelt two ways in the maps: one variant.
        self.assertEqual(dict(var[('item_hlvr_prop_battery', 'interactas', 'battery_special')]
                              ['counts']), {'b': 1, 'c': 1})

    def test_only_listed_classes_and_keys(self):
        _, var = vinv()
        self.assertFalse([v for v in var if v[0] in ('npc_strider', 'prop_physics')])

    def test_new_variants_are_of_older_classes(self):
        inv, var = vinv()
        new = inventory.new_variants(inv, var, (4, 6))
        # npc_strider is new in 4: its models are its own entry's business.
        # The battery class is new in 4 too.
        self.assertEqual(new, [('npc_combine_s', 'model', 'combine_captain'),
                               ('npc_zombie', 'revivable', 'true'),
                               ('npc_combine_s', 'model', 'combine_suppressor')])
        self.assertEqual(inventory.new_variants(inv, var, (5, 5)),
                         [('npc_combine_s', 'model', 'combine_suppressor')])
        self.assertEqual(inventory.new_variants(inv, var, (1, 3)), [])


VPAGE = """# Requirements

## Chapters 4 to 6

#### `npc_combine_s` `model=combine_captain`, `npc_combine_s` `model=combine_suppressor`

- `npc_zombie` `revivable=True` (b): the reviver's zombie.
- `npc_combine_s` `model=no_such_model`: a typo.
- `npc_strider` (b)
- see `npc_zombie` `revivable=true` later: not an entry
"""


class CheckVariants(unittest.TestCase):
    def test_heads(self):
        names, vs = inventory.page_heads(VPAGE)
        # A variant entry isn't a class entry.
        self.assertEqual(names, {'npc_strider'})
        self.assertEqual(vs, {('npc_combine_s', 'model', 'combine_captain'),
                              ('npc_combine_s', 'model', 'combine_suppressor'),
                              ('npc_zombie', 'revivable', 'true'),
                              ('npc_combine_s', 'model', 'no_such_model')})

    def test_complete_page(self):
        inv, var = vinv()
        missing, unknown = inventory.check_variants(inv, var, VPAGE, (4, 6))
        self.assertEqual(missing, [])
        self.assertEqual(unknown, [('npc_combine_s', 'model', 'no_such_model')])

    def test_removing_a_variant_is_reported(self):
        inv, var = vinv()
        page = VPAGE.replace('- `npc_zombie` `revivable=True` (b): the reviver\'s zombie.\n', '')
        missing, _ = inventory.check_variants(inv, var, page, (4, 6))
        self.assertEqual(missing, [('npc_zombie', 'revivable', 'true')])

    def test_class_line_does_not_cover_a_variant(self):
        inv, var = vinv()
        page = '- `npc_combine_s` (a)\n- `npc_zombie` (a)\n'
        missing, _ = inventory.check_variants(inv, var, page, (4, 6))
        self.assertEqual(len(missing), 3)

    def test_several_variants_on_one_line(self):
        names, vs = inventory.page_heads(
            '- `npc_zombie` `revivable=true` `waitforrevival=true`: the reviver.\n')
        self.assertEqual(names, set())
        self.assertEqual(vs, {('npc_zombie', 'revivable', 'true'),
                              ('npc_zombie', 'waitforrevival', 'true')})

    def test_class_check_unchanged(self):
        # The page's class entries still count as before.
        self.assertEqual(inventory.page_entries(PAGE),
                         {'prop_physics', 'prop_physics_override', 'logic_relay',
                          'trigger_once', 'info_notepad', 'no_such_class'})


def conn(target, inp, delay=0.0):
    return dict(m_outputName='OnTrigger', m_targetName=target, m_inputName=inp, m_flDelay=delay)


class Scripted(unittest.TestCase):
    def test_one_offs(self):
        ents = [
            (dict(classname='func_tracktrain', targetname='train'), []),
            (dict(classname='func_tracktrain'), []),                      # unnamed: left out
            (dict(classname='logic_relay', targetname='now'), [conn('x', 'Open')]),
            (dict(classname='logic_relay', targetname='later'), [conn('x', 'Open', 2.5)]),
            (dict(classname='prop_dynamic', targetname='ship'), []),
            (dict(classname='prop_dynamic', targetname='crate'), []),
            (dict(classname='logic_auto'), [conn('ship', 'SetAnimation')]),
            (dict(classname='scripted_sequence', targetname='[PR#]ss_walk'), []),
        ]
        self.assertEqual(inventory.scripted(ents), {
            'func_tracktrain': ['train'], 'logic_relay': ['later'],
            'prop_dynamic': ['ship'], 'scripted_sequence': ['ss_walk']})


class Recover(unittest.TestCase):
    def test_class_and_name_from_a_blob_the_reader_cant_read(self):
        def key(k, s):
            return (struct.pack('<II', entlump.murmur2(k.encode()), 30)
                    + s.encode() + b'\0')
        blob = struct.pack('<III', 1, 3, 0) + key('classname', 'item_hlvr_prop_flashlight') \
            + struct.pack('<II', 7, 99999) + key('targetname', 'torch')
        with self.assertRaises(Exception):
            entlump.entity_props(blob)
        self.assertEqual(inventory.recover(blob),
                         {'classname': 'item_hlvr_prop_flashlight', 'targetname': 'torch'})

    def test_nothing_found(self):
        self.assertEqual(inventory.recover(b'\0' * 16), {'classname': '?'})


if __name__ == '__main__':
    unittest.main()
