"""Lists the story cues each map starts, and what starts them (HM-51).

A story cue is an input to an entity whose effect a player sees or hears
in their own game: a choreographed scene (logic_choreographed_scene), a
sound or music cue (point_soundevent, snd_event_point, ambient_generic),
a radio or speech line (point_player_speak), a screen fade (env_fade), a
moving part of a scene (func_movelinear: the train of
a2_quarantine_entrance) and a teleport a scene turns on (trigger_teleport:
the elevator of a1_intro_world). A client's game doesn't run the story
(rule 4): its triggers are disabled and the host's logic decides. So the
host's addon hooks every output wired to a cue and reports the cue when
it fires, and a client's addon renames its own cue entities (so its own
logic can't start them) and plays the host's.

HM-355 added the background events the same way (docs/research/
background-events.md): what map logic does to an animated prop (a pigeon
flying off, a skybox flyby, a footstep prop's crack), particles and
sparks, wired lights, func_brush, func_rotating and env_shake. It also
reads each map's 3D skybox (randomlogic.read_map_all), whose logic runs
in the same game.

This tool reads the maps' entity lumps (as tools/entlump.py does) and
prints, for each map, one line per wiring:

    CUE <kind> <target> <input>(<param>) <- <source class> <source> <output> delay=<s> times=<n>

where <source> is the source's name, or `class@x,y,z` for an unnamed one,
and kind is scene, sound, music, speech, fade, mover, teleport, anim,
particle, light, brush or shake. A source
that is a logic_auto (OnMapSpawn, OnNewGame...) is marked `load`: it runs
in each game at its own load, before the addon starts.

    python tools/storycues.py "<game>/game/hlvr/maps" [map ...]
    python tools/storycues.py "<game>/game/hlvr/maps" --counts
    python tools/storycues.py "<game>/game/hlvr/maps" --lua

--lua prints addon/hlamp/scripts/vscripts/hlamp_storycues.lua, the table
the addon loads (`require`): by map, the wirings the host hooks, one a
line ("source output target input param delay times kind", param
percent-encoded, "-" when none). Load-time wirings are kept, marked by the source `load`: the host
reports those it sees still to come when it lists the map.
Only entity names are printed, never game files.
"""
import os, sys, urllib.parse

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import entlump  # noqa: E402
from randomlogic import clean, maps, read_map_all  # noqa: E402

# HM-355: what map logic changes on an animated prop (docs/research/
# background-events.md): its animation, look, drawn or not, solid or not.
# Not Kill (a removal is the shared world's REMOVED state) and not
# SetParent (the parent's name can be another game's renamed cue or a
# hidden copy of a shared actor).
PROP_INPUTS = ('SetAnimation', 'SetDefaultAnimation', 'SetPlaybackRate', 'SetAnimGraphParameter',
               'Skin', 'SetBodyGroup', 'Color', 'Alpha', 'SetRenderAttribute', 'TurnOn', 'TurnOff',
               'Enable', 'Disable', 'EnableCollision', 'DisableCollision')
LIGHT_INPUTS = ('TurnOn', 'TurnOff', 'Toggle', 'SetLightEnabled', 'SetLightColor', 'SetLightBrightness',
                'SetAppearance', 'SetCustomAppearance')

# Class -> (kind, inputs that start or stop the cue).
CUE_CLASSES = {
    'logic_choreographed_scene': ('scene', ('Start', 'Cancel', 'Pause', 'Resume')),
    'point_soundevent': ('sound', ('StartSound', 'StopSound')),
    'snd_event_point': ('sound', ('StartSound', 'StopSound')),
    'ambient_generic': ('sound', ('PlaySound', 'StopSound', 'ToggleSound')),
    'point_player_speak': ('speech', ('SpeakConcept',)),
    'env_fade': ('fade', ('Fade',)),
    'func_movelinear': ('mover', ('Open', 'Close', 'SetPosition', 'SetSpeed')),
    'trigger_teleport': ('teleport', ('Enable', 'Disable')),
    # HM-355: background events the host's logic starts.
    'prop_dynamic': ('anim', PROP_INPUTS),
    'prop_dynamic_override': ('anim', PROP_INPUTS),
    'point_entity_fader': ('anim', ('Start',)),
    'point_render_attr_curve': ('anim', ('Start',)),
    'hl_vr_texture_based_animatable': ('anim', ('Start', 'Enable', 'Disable')),
    'func_rotating': ('mover', ('Start', 'Stop', 'Toggle', 'SetSpeed', 'Reverse',
                                'StartForward', 'StartBackward')),
    'info_particle_system': ('particle', ('Start', 'Stop', 'StopPlayEndCap', 'DestroyImmediately')),
    'env_spark': ('particle', ('StartSpark', 'StopSpark', 'ToggleSpark', 'SparkOnce')),
    'light_omni': ('light', LIGHT_INPUTS),
    'light_spot': ('light', LIGHT_INPUTS),
    'light_ortho': ('light', LIGHT_INPUTS),
    'light_rect': ('light', LIGHT_INPUTS),
    'light_capsule': ('light', LIGHT_INPUTS),
    'func_brush': ('brush', ('Enable', 'Disable', 'Toggle')),
    'env_shake': ('shake', ('StartShake', 'StopShake')),
}
LOAD_CLASSES = ('logic_auto',)

# HM-361: scripted actors (generic_actor) that only their animgraph drives:
# no scripted sequence moves them, only map logic setting graph parameters
# and looks (a1_intro_world's snark in its jar: asleep, awake, tapped, fed).
# A client's game keeps its own such actor, drawn as it is (the puppet of
# HM-120 can't run the graph), and plays the host's inputs to it as cues.
# The addon's GRAPH_ACTORS (hlamp_npcs.lua) names the same models (a test
# checks).
GRAPH_ACTORS = ('models/creatures/snark/snark.vmdl',)
# Not DisableRandomLookAts: the snark's is wired to its trigger's OnTrigger,
# which fires every frame a player is near (20 cues a second in the
# two-game run); its forced look on OnStartTouch is what shows.
ACTOR_INPUTS = ('SetAnimGraphParameter', 'ForceLookAtTarget', 'ClearForcedLookAtTarget')


def cue_spec(cls, model):
    """(kind, inputs) for a target of class cls with this model, or None."""
    if cls == 'generic_actor' and model in GRAPH_ACTORS:
        return ('anim', ACTOR_INPUTS)
    return CUE_CLASSES.get(cls)


def kind_of(kind, name):
    if kind == 'sound' and 'music' in name.lower():
        return 'music'
    return kind


def num(x):
    try:
        return float(x)
    except Exception:
        return 0.0


def source_spec(props):
    n = clean(props.get('targetname'))
    if n:
        return n
    o = props.get('origin')
    if isinstance(o, (list, tuple)) and len(o) == 3:
        xyz = o
    else:
        xyz = [num(v) for v in str(o or '0 0 0').split()[:3]]
    return '%s@%d,%d,%d' % ((props.get('classname', '?'),) + tuple(int(round(num(v))) for v in xyz))


def scan(path):
    # HM-355: with the map's 3D skybox, whose logic runs in the same game.
    ents, _ = read_map_all(path)
    return rows_from(ents)


def rows_from(ents):
    """The cue wirings among ents ([(props, connections)]), sorted."""
    cls = {}
    spec = {}
    for props, _ in ents:
        n = clean(props.get('targetname'))
        if n and n not in cls:
            cls[n] = props.get('classname', '?')
            spec[n] = cue_spec(cls[n], props.get('model'))
    rows = []
    for props, conns in ents:
        sc = props.get('classname', '?')
        for cn in conns:
            t = clean(cn.get('m_targetName'))
            tc = cls.get(t)
            if spec.get(t) is None or cn.get('m_inputName') not in spec[t][1]:
                continue
            # Percent-encoded: the console splits a command's arguments at
            # spaces and at ":" (speech:barnacle_warning).
            param = urllib.parse.quote(str(cn.get('m_overrideParam') or '').strip(), safe='._-@!') or '-'
            rows.append({
                'kind': kind_of(spec[t][0], t), 'target': t, 'tclass': tc,
                'input': cn.get('m_inputName'), 'param': param,
                'sclass': sc, 'source': source_spec(props), 'output': cn.get('m_outputName'),
                'delay': num(cn.get('m_flDelay')), 'times': int(num(cn.get('m_nTimesToFire') or -1)),
                'load': sc in LOAD_CLASSES,
            })
    rows.sort(key=lambda r: (r['kind'], r['target'], r['source'], r['output'], r['delay']))
    return rows


def main():
    args = sys.argv[1:]
    lua = '--lua' in args
    counts = '--counts' in args
    args = [a for a in args if a not in ('--lua', '--counts')]
    folder, names = args[0], args[1:]
    out = []
    for m, path in maps(folder, names):
        try:
            out.append((m, scan(path)))
        except Exception as e:
            print('-- %s: %s' % (m, e), file=sys.stderr)
    if lua:
        print('-- HLA-MP: the story cues each map wires (HM-51, HM-355). Generated by')
        print('-- python tools/storycues.py "<game>/game/hlvr/maps" --lua')
        print('-- (docs/research/chapter.md, "Story cues"); do not edit by hand.')
        print('-- By map: "source output target input param delay times kind" a line.')
        print('return {')
        for m, rows in out:
            lines = sorted({'%s %s %s %s %s %g %d %s' % ('load' if r['load'] else r['source'], r['output'],
                                                          r['target'], r['input'], r['param'],
                                                          round(r['delay'], 3), r['times'], r['kind'])
                            for r in rows if ' ' not in r['source'] and ' ' not in r['target']})
            if not lines:
                continue
            print('    %s = [[' % m)
            for l in lines:
                print(l)
            print(']],')
        print('}')
        return
    if counts:
        total = 0
        for m, rows in out:
            by = {}
            for r in rows:
                k = r['kind'] + ('(load)' if r['load'] else '')
                by[k] = by.get(k, 0) + 1
            total += len(rows)
            print('%-28s %4d  %s' % (m, len(rows), ' '.join('%s=%d' % kv for kv in sorted(by.items()))))
        print('total %d' % total)
        return
    for m, rows in out:
        print('== %s' % m)
        for r in rows:
            print('CUE %s %s %s(%s) <- %s %s %s delay=%g times=%d%s' % (
                r['kind'], r['target'], r['input'], r['param'], r['sclass'], r['source'], r['output'],
                r['delay'], r['times'], ' load' if r['load'] else ''))


if __name__ == '__main__':
    main()
