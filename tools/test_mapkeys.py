"""Tests for tools/mapkeys.py's trigger rows on made-up entities (HM-110).

    python tools/test_mapkeys.py
"""
import os, sys, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mapkeys  # noqa: E402


def conn(out, target, inp, param='', delay=0):
    return dict(m_outputName=out, m_targetName=target, m_inputName=inp,
                m_overrideParam=param, m_flDelay=delay)


NAMES = {
    'f_cable': dict(classname='filter_activator_model', targetname='f_cable'),
    'f_ammo': dict(classname='filter_activator_class', filterclass='item_hlvr_clip_shotgun_multiple'),
    'f_player': dict(classname='filter_activator_class', filterclass='player'),
    'f_not_player': dict(classname='filter_activator_class', filterclass='player', negated='1'),
    'f_hand': dict(classname='filter_activator_class', filterclass='hl_prop_vr_hand'),
    'f_crow': dict(classname='filter_activator_name', filtername='[PR#]crow'),
    'f_or': dict(classname='filter_multi', filter_type='1', filter1='f_cable', filter2='f_player'),
    'f_and': dict(classname='filter_multi', filter_type='0', filter1='f_cable', filter2='f_player'),
    'f_odd': dict(classname='filter_damage_type'),
}

KILL = [conn('OnTrigger', '!activator', 'Kill')]


class TriggerRows(unittest.TestCase):
    def rows(self, *found):
        return mapkeys.trigger_rows(list(found), NAMES)

    def test_a2_headcrabs_tunnel_shotgun_triggers_are_refused(self):
        # Physics objects only (8), filtered to the shotgun's cable: a
        # player never sets them off, so the host never fires them for one.
        r = self.rows(('unnamed_1', 8, 'f_cable', KILL), ('unnamed_2', 8, 'f_ammo', KILL))
        self.assertEqual(r, {'unnamed_1': 'no', 'unnamed_2': 'no'})

    def test_spawnflags_without_clients_are_refused(self):
        self.assertEqual(self.rows(('npc_only', 4098, '', KILL)), {'npc_only': 'no'})

    def test_a_filter_that_refuses_a_player_is_refused(self):
        r = self.rows(('a', 64, 'f_cable', KILL), ('b', 4097, 'f_crow', KILL),
                      ('c', 1, 'f_not_player', KILL), ('d', 1, 'f_and', KILL))
        self.assertEqual(set(r.values()), {'no'})

    def test_a_player_trigger_s_activator_outputs_are_listed(self):
        r = self.rows(('elev', 4097, '', [
            conn('OnStartTouch', '!activator', 'SetAnchorParent', '[PR#]elev base', 0.25),
            conn('OnStartTouch', 'relay', 'Trigger'),
            conn('OnEndTouch', '!activator', 'ClearAnchorParent')]))
        self.assertEqual(r, {'elev': 'act OnStartTouch,SetAnchorParent,elev%20base,0.25 '
                                     'OnEndTouch,ClearAnchorParent,-,0'})

    def test_a_zombie_clip_s_teleport_moves_only_its_toucher(self):
        # HM-366: a2_pistol's teleport clip fires a point_teleport aimed at
        # !player; the elevator's scene teleport (design question 9) and a
        # teleport of a named actor are not per toucher.
        names = dict(NAMES)
        names['5432_teleport_player_away_from_zombie'] = dict(
            classname='point_teleport', target='!player')
        names['elevator_teleport'] = dict(classname='point_teleport', target='!player')
        names['gary_teleport_player_away_from_zombie'] = dict(
            classname='point_teleport', target='gary')
        r = mapkeys.trigger_rows([
            ('clip', 4097, '', [
                conn('OnTrigger', '[PR#]5432_teleport_player_away_from_zombie', 'Teleport', '', 0.1),
                conn('OnTrigger', '[PR#]5432_fade_telport', 'Fade', '', 0.1)]),
            ('elev', 4097, '', [conn('OnStartTouch', 'elevator_teleport', 'Teleport')]),
            ('actor', 4097, '', [conn('OnTrigger', 'gary_teleport_player_away_from_zombie', 'Teleport')]),
        ], names)
        self.assertEqual(r, {'clip': 'act OnTrigger,HLAMP_Teleport,'
                                     '5432_teleport_player_away_from_zombie,0.1'})

    def test_a_player_trigger_with_nothing_for_the_activator_is_left_out(self):
        r = self.rows(('plain', 1, '', [conn('OnTrigger', 'relay', 'Trigger')]),
                      ('player_filter', 1, 'f_player', []), ('either', 1, 'f_or', []))
        self.assertEqual(r, {})

    def test_hand_and_unknown_filters_are_left_to_the_game(self):
        # A hand trigger: the client's body stands in, as before; its
        # outputs aimed at the hand aren't sent to the player.
        r = self.rows(('hand', 4105, 'f_hand', [conn('OnTrigger', '!activator', 'SetBrightness', '0')]),
                      ('odd', 1, 'f_odd', []), ('missing', 1, 'f_gone', []))
        self.assertEqual(r, {})

    def test_two_triggers_sharing_a_model_with_different_rows_are_left_out(self):
        r = self.rows(('shared', 8, '', KILL), ('shared', 1, '', [
            conn('OnTrigger', '!activator', 'SetHealth', '1')]))
        self.assertEqual(r, {})


class FenceRows(unittest.TestCase):
    """HM-92: each Combine fence's start and the outputs that turn it."""

    def test_a_fence_s_relays_and_start(self):
        feeds = [('relay_off', 'OnTrigger', 'fence', 'Disable', 0),
                 ('relay_on', 'OnTrigger', 'fence', 'Enable', 0.5),
                 ('relay_on', 'OnTrigger', 'other', 'Enable', 0),
                 ('flip', 'OnUser1', 'fence', 'Toggle', 0),
                 ('mode', 'OnTrigger', 'fence', 'SetBarrierState', 0),
                 ('', 'OnTrigger', 'fence', 'Enable', 0)]
        r = mapkeys.fence_rows([('fence', 'fence', False)], feeds)
        self.assertEqual(r, {'fence': 'off flip,OnUser1,toggle,0 relay_off,OnTrigger,off,0 '
                                      'relay_on,OnTrigger,on,0.5'})

    def test_an_unnamed_fence_is_kept_by_place_with_no_feeds(self):
        r = mapkeys.fence_rows([('', '@1,2,3', True)], [('x', 'OnTrigger', '', 'Enable', 0)])
        self.assertEqual(r, {'@1,2,3': 'on -'})

    def test_two_fences_at_one_place_that_differ_are_left_out(self):
        r = mapkeys.fence_rows([('', '@1,2,3', True), ('', '@1,2,3', False)], [])
        self.assertEqual(r, {})


class WireRows(unittest.TestCase):
    """HM-116: a template's puzzle's wiring, for a client's copy of it."""

    def test_a2_drainage_s_wheel_drives_its_door(self):
        r = mapkeys.wire_rows([('interactive_wheel2', [
            conn('OnCompletionA', 'relay_disable_wheel', 'Trigger'),
            conn('Position', '2678_4876_verticaldoor_movelinear', 'SetPosition')])])
        self.assertEqual(r, {'interactive_wheel2': 'OnCompletionA,relay_disable_wheel,Trigger,-,0 '
                                                   'Position,2678_4876_verticaldoor_movelinear,SetPosition,-,0'})

    def test_a_param_is_quoted_and_a_delay_kept(self):
        r = mapkeys.wire_rows([('lever', [conn('OnCompletionA', 'push', 'SetPushSpeed', 'a b', 0.5)])])
        self.assertEqual(r, {'lever': 'OnCompletionA,push,SetPushSpeed,a%20b,0.5'})

    def test_one_name_two_wirings_is_left_out_and_no_outputs_is_skipped(self):
        r = mapkeys.wire_rows([('w', [conn('Position', 'd1', 'SetPosition')]),
                               ('w', [conn('Position', 'd2', 'SetPosition')]),
                               ('same', [conn('OnUser1', 'x', 'Trigger')]),
                               ('same', [conn('OnUser1', 'x', 'Trigger')]),
                               ('bare', [])])
        self.assertEqual(r, {'same': 'OnUser1,x,Trigger,-,0'})

    def test_only_puzzles_and_buttons_are_wired(self):
        self.assertTrue(mapkeys.wired('prop_animinteractable'))
        self.assertTrue(mapkeys.wired('prop_hlvr_holo_hacking_plug'))
        # HM-117: a2_train_yard's console comes from a template.
        self.assertTrue(mapkeys.wired('item_combine_console'))
        self.assertFalse(mapkeys.wired('item_hlvr_combine_console_tank'))
        self.assertFalse(mapkeys.wired('npc_zombie'))
        self.assertFalse(mapkeys.wired('logic_relay'))

    # HM-328: a template's physics props, which the host shares as spawns.
    def test_a2_headcrabs_tunnel_s_shotgun_bar_is_made(self):
        r = mapkeys.made_rows([('12712_shotgun_bar_for_wheel', 'prop_physics')], set())
        self.assertEqual(r, {'12712_shotgun_bar_for_wheel': 'prop_physics'})

    def test_a_name_the_map_s_own_lump_has_or_with_a_space_is_left_out(self):
        r = mapkeys.made_rows([('wheel_physics', 'prop_physics'),
                               ('567_2743_explosion debris', 'prop_physics'),
                               ('', 'prop_physics')], {'wheel_physics'})
        self.assertEqual(r, {})

    def test_one_name_two_classes_is_left_out(self):
        r = mapkeys.made_rows([('a', 'prop_physics'), ('a', 'prop_physics_override'),
                               ('b', 'prop_physics'), ('b', 'prop_physics')], set())
        self.assertEqual(r, {'b': 'prop_physics'})


if __name__ == '__main__':
    unittest.main()
