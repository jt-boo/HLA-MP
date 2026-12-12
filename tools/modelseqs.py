"""Lists what a Half-Life: Alyx model can play (HM-94).

Reads a model (.vmdl_c) from the game's pak01 VPK and prints its animgraph,
its attachments and its sequences (one per line: name, then `loop` for one
that loops, and its activities). A puppet (a prop_dynamic) can only play
sequence names its model has: docs/research/enemies.md, "Armored, poison and
fast headcrabs", found each kind's names this way.

    python tools/modelseqs.py models/creatures/headcrab_black/headcrab_black.vmdl
    python tools/modelseqs.py --graph animgraphs/headcrab_black.vanmgrph

`--graph` prints the animgraph's parameter names instead (b_, e_, f_, i_,
v_). `--game DIR` names the game's hlvr folder (default: Steam's usual
place).
"""
import os, re, struct, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from entlump import KV3, read_dir

GAME = r'C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx\game\hlvr'


def extract(game, want):
    want = want if want.endswith('_c') else want + '_c'
    entries, data_start = read_dir(os.path.join(game, 'pak01_dir.vpk'))
    for name, arch, off, ln, pre in entries:
        if name == want:
            if arch == 0x7fff:
                f = open(os.path.join(game, 'pak01_dir.vpk'), 'rb'); f.seek(data_start + off)
            else:
                f = open(os.path.join(game, 'pak01_%03d.vpk' % arch), 'rb'); f.seek(off)
            return pre + f.read(ln)
    raise SystemExit('%s is not in pak01' % want)


def blocks(d):
    bo, bc = struct.unpack_from('<II', d, 8)
    p = 8 + bo
    for _ in range(bc):
        t = d[p:p + 4]; off, sz = struct.unpack_from('<II', d, p + 4)
        s = p + 4 + off
        if d[s:s + 4] == b'\x013VK':
            yield t, KV3(d[s:s + sz])
        p += 12


def main():
    args = sys.argv[1:]
    game, graph = GAME, False
    if '--game' in args:
        i = args.index('--game'); game = args[i + 1]; del args[i:i + 2]
    if '--graph' in args:
        args.remove('--graph'); graph = True
    if len(args) != 1:
        raise SystemExit(__doc__)
    d = extract(game, args[0])
    if graph:
        names = set()
        for _, k in blocks(d):
            names.update(s for s in k.strings if s[:2] in ('b_', 'e_', 'f_', 'i_', 'v_'))
        print('\n'.join(sorted(names)))
        return
    graphs = set()
    for t, k in blocks(d):
        for s in k.strings:
            for g in re.findall(r'animgraphs/[\w/]+\.vanmgrph', s):
                if g not in graphs:
                    graphs.add(g)
                    print('graph', g)
        if t == b'MDAT':
            for a in k.root.get('m_attachments', []):
                v = a.get('value', a) if isinstance(a, dict) else {}
                if isinstance(v, dict) and v.get('m_name'):
                    print('attachment', v['m_name'])
        if t == b'ASEQ':
            for sq in k.root.get('m_localS1SeqDescArray', []):
                flags = sq.get('m_flags', {})
                acts = [a.get('m_name') for a in sq.get('m_activityArray', [])]
                print('seq', sq.get('m_sName'), 'loop' if flags.get('m_bLooping') else '-', ' '.join(acts))


if __name__ == '__main__':
    main()
