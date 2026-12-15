"""Prints a Half-Life: Alyx map's entities with their outputs (HM-28).

Reads the map's .vpk (game/hlvr/maps/<map>.vpk), finds every entity lump
(.vents_c: the map's own and its templates'), and prints one line per entity
(class, name, origin and the key values it can name) and one line per output
connection ("C OnHackSuccess -> target.Input(param) delay= times="). The
game reads the same lumps at map load; the console can't list connections,
so this is how docs/research/puzzles-and-physics.md found which outputs a
puzzle fires.

    python tools/entlump.py "<game>/game/hlvr/maps/a2_hideout.vpk" > out.txt

Key names are stored as hashes; the ones in KEYS are named, the rest are
left out. A few entities use field types this reader skips (printed as
class=? with an error); none of the puzzle entities do.
"""
import struct, sys

def read_dir(path):
    f = open(path, 'rb')
    sig, ver = struct.unpack('<II', f.read(8))
    assert sig == 0x55aa1234, hex(sig)
    tree_size, = struct.unpack('<I', f.read(4))
    if ver == 2:
        f.read(16)
    hdr = f.tell()
    def cstr():
        b = bytearray()
        while True:
            c = f.read(1)
            if c == b'\0' or not c: return b.decode('utf-8', 'replace')
            b += c
    out = []
    while True:
        ext = cstr()
        if not ext: break
        while True:
            d = cstr()
            if not d: break
            while True:
                n = cstr()
                if not n: break
                crc, pre, arch, off, ln, term = struct.unpack('<IHHIIH', f.read(18))
                pre_data = f.read(pre)
                out.append((f"{d}/{n}.{ext}", arch, off, ln, pre_data))
    return out, hdr + tree_size


def lz4_block(src, size):
    dst = bytearray()
    i = 0
    n = len(src)
    while i < n:
        tok = src[i]; i += 1
        lit = tok >> 4
        if lit == 15:
            while True:
                b = src[i]; i += 1; lit += b
                if b != 255: break
        dst += src[i:i + lit]; i += lit
        if i >= n or len(dst) >= size: break
        off = src[i] | (src[i + 1] << 8); i += 2
        ml = tok & 15
        if ml == 15:
            while True:
                b = src[i]; i += 1; ml += b
                if b != 255: break
        ml += 4
        start = len(dst) - off
        for k in range(ml):
            dst.append(dst[start + k])
    return bytes(dst)

def murmur2(data, seed=0x31415926):
    m = 0x5bd1e995; r = 24
    length = len(data)
    h = (seed ^ length) & 0xffffffff
    i = 0
    while length >= 4:
        k = struct.unpack_from('<I', data, i)[0]
        k = (k * m) & 0xffffffff; k ^= k >> r; k = (k * m) & 0xffffffff
        h = (h * m) & 0xffffffff; h ^= k
        i += 4; length -= 4
    if length == 3: h ^= data[i + 2] << 16
    if length >= 2: h ^= data[i + 1] << 8
    if length >= 1:
        h ^= data[i]; h = (h * m) & 0xffffffff
    h ^= h >> 13; h = (h * m) & 0xffffffff; h ^= h >> 15
    return h

KEYS = """classname targetname origin angles model parentname spawnflags hammeruniqueid
startdisabled start_disabled puzzletype puzzle_type hacking_plug hackingplug
start_hacking hack_difficulty difficulty vscripts thinkfunction target filtername
damagefilter toner_port startactive initial_state initialstate startlocked locked
start_locked speed solid interactas health propername template_name initial_orientation desired_orientation junction_orientation junction_toplogy inset_distance connection_0 connection_1 connection_2 connection_3 start_entity end_entity first_path_node startvisible startportvisible starthacked showintro introvariation hackdifficultyname puzzlespawntarget rack0_active rack1_active rack2_active rack3_active tank0_start_missing tank1_start_missing tank2_start_missing tank3_start_missing locked_on_start returntocompletion completion_value max min startvalue initialvalue
m_iszentity m_iszplay m_iszidle m_iszentry m_iszplayanim m_iszpostidle m_iszcustommove m_isznextscript
m_flradius m_flrepeat m_fmoveto m_bloopactionsequence m_bsynchpostidles m_bignoregravity
m_bdisablenpccollisions m_iszpreidle onplayerdeath m_bprioritizebusy actor busysearchrange
visibleonly type allowteleport seeentity seeentitytimeout sightmethod safezone hinttype
hintactivity nodefov hintgroup ignorefacing minimumstate maximumstate generictype scenefile
target1 target2 target3 target4 schedule forcestate goalent interruptability
subject disposition rank reciprocal
""".split()
HASHES = {murmur2(k.encode()): k for k in KEYS}

class KV3:
    def __init__(self, d):
        assert d[:4] == b'\x013VK', d[:4]
        p = 20
        comp, nbin, nint, n8 = struct.unpack_from('<IIII', d, p); p += 16
        if comp == 0:
            ln = struct.unpack_from('<I', d, p)[0]; p += 4
            buf = d[p:p + ln]
        else:
            usz = struct.unpack_from('<I', d, p)[0]; p += 4
            buf = lz4_block(d[p:], usz)
        self.b = buf
        self.binoff = 0
        q = nbin
        if q % 4: q += 4 - q % 4
        nstr = struct.unpack_from('<I', buf, q)[0]
        self.pos = q + 4
        q = self.pos + (nint - 1) * 4
        if q % 8: q += 8 - q % 8
        self.eoff = q
        q += n8 * 8
        self.strings = []
        for _ in range(nstr):
            e = buf.index(b'\0', q)
            self.strings.append(buf[q:e].decode('utf-8', 'replace')); q = e + 1
        self.types = buf[q:len(buf) - 4]
        self.t = 0
        self.root = self.node(True)[1]

    def i32(self):
        v = struct.unpack_from('<i', self.b, self.pos)[0]; self.pos += 4; return v

    def rtype(self):
        t = self.types[self.t]; self.t += 1; f = 0
        if t & 0x80:
            t &= 0x3f; f = self.types[self.t]; self.t += 1
        return t, f

    def node(self, in_array):
        name = None
        if not in_array:
            sid = self.i32(); name = '' if sid == -1 else self.strings[sid]
        t, f = self.rtype()
        return name, self.value(t, f)

    def value(self, t, f):
        b = self.b
        if t == 1: return None
        if t == 2:
            v = b[self.binoff] != 0; self.binoff += 1; return v
        if t in (3, 4, 5):
            fmt = {3: '<q', 4: '<Q', 5: '<d'}[t]
            v = struct.unpack_from(fmt, b, self.eoff)[0]; self.eoff += 8; return v
        if t == 6:
            sid = self.i32(); return '' if sid == -1 else self.strings[sid]
        if t == 7:
            ln = self.i32(); v = b[self.binoff:self.binoff + ln]; self.binoff += ln; return v
        if t == 8:
            n = self.i32(); return [self.node(True)[1] for _ in range(n)]
        if t == 9:
            n = self.i32(); o = {}
            for _ in range(n):
                k, v = self.node(False); o[k] = v
            return o
        if t == 10:
            n = self.i32(); st, sf = self.rtype()
            return [self.value(st, sf) for _ in range(n)]
        if t in (11, 12):
            fmt = '<i' if t == 11 else '<I'
            v = struct.unpack_from(fmt, b, self.pos)[0]; self.pos += 4; return v
        if t == 13: return True
        if t == 14: return False
        if t == 15: return 0
        if t == 16: return 1
        if t == 17: return 0.0
        if t == 18: return 1.0
        raise ValueError('type %d' % t)

def entity_props(blob):
    p = 0
    def u32():
        nonlocal p
        v = struct.unpack_from('<I', blob, p)[0]; p += 4; return v
    def cstr():
        nonlocal p
        e = blob.index(b'\0', p); s = blob[p:e].decode('utf-8', 'replace'); p = e + 1; return s
    def val():
        nonlocal p
        t = u32()
        if t == 0: return None
        if t == 6: v = blob[p] != 0; p += 1; return v
        if t == 1: v = struct.unpack_from('<f', blob, p)[0]; p += 4; return round(v, 3)
        if t == 9: v = tuple(blob[p:p + 4]); p += 4; return v
        if t in (5, 37 - 1, 38, 13): v = struct.unpack_from('<i', blob, p)[0]; p += 4; return v
        if t in (27, 34): v = struct.unpack_from('<q', blob, p)[0]; p += 8; return v
        if t in (3, 40, 14, 46, 47):
            v = struct.unpack_from('<fff', blob, p); p += 12; return ' '.join('%.2f' % x for x in v)
        if t in (30, 2, 31, 54, 29, 17): return cstr()
        if t == 26:
            v = struct.unpack_from('<q', blob, p)[0]; p += 8; return v
        sizes = { 4: 16, 28: 16, 7: 2, 8: 1, 35: 8, 36: 4, 37: 4, 39: 4, 15: 4, 16: 4}
        if t in sizes:
            v = blob[p:p + sizes[t]].hex(); p += sizes[t]; return 't%d:%s' % (t, v)
        raise ValueError('field type %d at %d' % (t, p))
    u32()
    nh = u32(); ns = u32()
    props = {}
    for _ in range(nh):
        h = u32(); props[HASHES.get(h, '#%08x' % h)] = val()
    for _ in range(ns):
        u32(); k = cstr(); props[k] = val()
    return props


def lump_entities(root):
    for ent in root.get('m_entityKeyValues', []):
        try:
            props = entity_props(ent['m_keyValuesData'])
        except Exception as e:
            props = {'error': str(e)}
        cls = props.get('classname', '?'); name = props.get('targetname', '')
        line = 'E class=%s name=%s origin=%s' % (cls, name or '-', props.get('origin', '-'))
        extra = ' '.join('%s=%s' % (k, v) for k, v in props.items()
                         if k not in ('classname', 'targetname', 'origin') and not k.startswith('#'))
        print(line + ' | ' + extra)
        for c in ent.get('m_connections') or []:
            print('  C %s -> %s.%s(%s) delay=%s times=%s' % (
                c.get('m_outputName'), c.get('m_targetName'), c.get('m_inputName'),
                c.get('m_overrideParam'), c.get('m_flDelay'), c.get('m_nTimesToFire')))


def resource_data(d):
    bo, bc = struct.unpack_from('<II', d, 8)
    p = 8 + bo
    for _ in range(bc):
        t = d[p:p + 4]; off, sz = struct.unpack_from('<II', d, p + 4)
        if t == b'DATA':
            s = p + 4 + off
            return KV3(d[s:s + sz]).root
        p += 12


def main():
    path = sys.argv[1]
    entries, data_start = read_dir(path)
    with open(path, 'rb') as f:
        for name, arch, off, ln, pre in entries:
            if not name.endswith('.vents_c'):
                continue
            if arch != 0x7fff:
                continue
            f.seek(data_start + off)
            data = pre + f.read(ln)
            print('### ' + name)
            lump_entities(resource_data(data))


if __name__ == '__main__':
    main()
