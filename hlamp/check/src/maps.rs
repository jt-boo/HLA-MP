//! A map's entities, read from the map's own `.vpk` (HM-55).
//!
//! The game keeps a map's entities in `.vents_c` lumps inside
//! `<game>/game/hlvr/maps/<map>.vpk`: the map's own and one per spawn
//! template. A script in the game can't read an entity's key values, so this
//! is how the app learns what a `scripted_sequence` plays: which NPC, and the
//! names of its pre-action idle, entry, action and post-action idle
//! animations (`docs/research/enemies.md`, "Scripted animations (HM-55)").
//! The same reader as `tools/entlump.py`, written again in Rust: a VPK
//! directory, LZ4 blocks, binary KeyValues3 and the entity key values.
//!
//! Key names are stored as hashes (MurmurHash2 of the lower-case name); the
//! ones in [`KEYS`] are named, others are kept as `#xxxxxxxx`.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Key names this reader names (the rest keep their hash).
pub const KEYS: &[&str] = &[
    "classname",
    "targetname",
    "origin",
    "angles",
    "model",
    "spawnflags",
    "m_iszentity",
    "m_iszidle",
    "m_iszentry",
    "m_iszplay",
    "m_iszpostidle",
    "m_bloopactionsequence",
    "m_fmoveto",
];

/// One entity: its key values as text (booleans as `1`/`0`, vectors as
/// `x y z`, flags as their number).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entity {
    pub keys: BTreeMap<String, String>,
    /// The lump it came from (`maps/<map>/entities/default_ents.vents_c` for
    /// the map's own entities; other lumps are spawn templates).
    pub lump: String,
}

impl Entity {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.keys.get(key).map(String::as_str)
    }
    /// The class.
    pub fn class(&self) -> &str {
        self.get("classname").unwrap_or("")
    }
    /// The name as the game has it at run time: the compiler's prefab
    /// marker (`[PR#]`) isn't part of it.
    pub fn name(&self) -> String {
        runtime_name(self.get("targetname").unwrap_or(""))
    }
    /// Whether it is one of the map's own entities (not a template's).
    pub fn in_map(&self) -> bool {
        self.lump.ends_with("/default_ents.vents_c")
    }
    fn vec3(&self, key: &str) -> [f32; 3] {
        let mut out = [0.0; 3];
        if let Some(v) = self.get(key) {
            for (o, p) in out.iter_mut().zip(v.split_whitespace()) {
                *o = p.parse().unwrap_or(0.0);
            }
        }
        out
    }
}

/// A name as the game has it at run time (`[PR#]` taken off).
pub fn runtime_name(name: &str) -> String {
    name.replace("[PR#]", "")
}

/// MurmurHash2 with the seed the game uses for key names.
pub fn murmur2(data: &[u8]) -> u32 {
    const M: u32 = 0x5bd1_e995;
    let mut h: u32 = 0x3141_5926 ^ data.len() as u32;
    let mut chunks = data.chunks_exact(4);
    for c in &mut chunks {
        let mut k = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        k = k.wrapping_mul(M);
        k ^= k >> 24;
        k = k.wrapping_mul(M);
        h = h.wrapping_mul(M);
        h ^= k;
    }
    let rest = chunks.remainder();
    if rest.len() == 3 {
        h ^= (rest[2] as u32) << 16;
    }
    if rest.len() >= 2 {
        h ^= (rest[1] as u32) << 8;
    }
    if !rest.is_empty() {
        h ^= rest[0] as u32;
        h = h.wrapping_mul(M);
    }
    h ^= h >> 13;
    h = h.wrapping_mul(M);
    h ^= h >> 15;
    h
}

/// Decompresses one LZ4 block to at most `size` bytes.
pub fn lz4_block(src: &[u8], size: usize) -> Result<Vec<u8>, String> {
    let bad = || "bad LZ4 block".to_string();
    let mut dst: Vec<u8> = Vec::with_capacity(size);
    let mut i = 0;
    let more = |i: &mut usize, n: &mut usize| -> Result<(), String> {
        loop {
            let b = *src.get(*i).ok_or_else(bad)?;
            *i += 1;
            *n += b as usize;
            if b != 255 {
                return Ok(());
            }
        }
    };
    while i < src.len() {
        let tok = src[i];
        i += 1;
        let mut lit = (tok >> 4) as usize;
        if lit == 15 {
            more(&mut i, &mut lit)?;
        }
        dst.extend_from_slice(src.get(i..i + lit).ok_or_else(bad)?);
        i += lit;
        if i >= src.len() || dst.len() >= size {
            break;
        }
        let off = *src.get(i).ok_or_else(bad)? as usize
            | (*src.get(i + 1).ok_or_else(bad)? as usize) << 8;
        i += 2;
        let mut ml = (tok & 15) as usize;
        if ml == 15 {
            more(&mut i, &mut ml)?;
        }
        ml += 4;
        if off == 0 || off > dst.len() {
            return Err(bad());
        }
        let start = dst.len() - off;
        for k in 0..ml {
            let b = dst[start + k];
            dst.push(b);
        }
    }
    Ok(dst)
}

/// One file in a VPK's directory whose data sits in the directory file
/// itself.
struct VpkFile {
    path: String,
    offset: u64,
    len: u32,
    preload: Vec<u8>,
}

fn cstr<R: Read>(r: &mut R) -> Result<String, String> {
    let mut out = Vec::new();
    let mut b = [0u8; 1];
    loop {
        r.read_exact(&mut b).map_err(|e| e.to_string())?;
        if b[0] == 0 {
            return Ok(String::from_utf8_lossy(&out).into_owned());
        }
        out.push(b[0]);
    }
}

fn read_u32<R: Read>(r: &mut R) -> Result<u32, String> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u32::from_le_bytes(b))
}

/// The `.vents_c` files of a VPK (those stored in the directory file).
fn vpk_lumps(r: &mut BufReader<File>) -> Result<Vec<VpkFile>, String> {
    let sig = read_u32(r)?;
    if sig != 0x55aa_1234 {
        return Err("not a VPK".into());
    }
    let ver = read_u32(r)?;
    let tree = read_u32(r)? as u64;
    if ver == 2 {
        let mut skip = [0u8; 16];
        r.read_exact(&mut skip).map_err(|e| e.to_string())?;
    }
    let header = if ver == 2 { 28 } else { 12 };
    let data_start = header + tree;
    let mut out = Vec::new();
    loop {
        let ext = cstr(r)?;
        if ext.is_empty() {
            break;
        }
        loop {
            let dir = cstr(r)?;
            if dir.is_empty() {
                break;
            }
            loop {
                let name = cstr(r)?;
                if name.is_empty() {
                    break;
                }
                let mut e = [0u8; 18];
                r.read_exact(&mut e).map_err(|e| e.to_string())?;
                let pre = u16::from_le_bytes([e[4], e[5]]) as usize;
                let arch = u16::from_le_bytes([e[6], e[7]]);
                let off = u32::from_le_bytes([e[8], e[9], e[10], e[11]]);
                let len = u32::from_le_bytes([e[12], e[13], e[14], e[15]]);
                let mut preload = vec![0u8; pre];
                r.read_exact(&mut preload).map_err(|e| e.to_string())?;
                if ext == "vents_c" && arch == 0x7fff {
                    out.push(VpkFile {
                        path: format!("{dir}/{name}.{ext}"),
                        offset: data_start + off as u64,
                        len,
                        preload,
                    });
                }
            }
        }
    }
    Ok(out)
}

/// A KeyValues3 value (the kinds entity lumps use).
#[derive(Clone, Debug, PartialEq)]
pub enum Kv {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Blob(Vec<u8>),
    List(Vec<Kv>),
    Map(Vec<(String, Kv)>),
}

impl Kv {
    pub fn get(&self, key: &str) -> Option<&Kv> {
        match self {
            Kv::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

/// Binary KeyValues3 (`\x013VK`), as resource DATA blocks hold it.
struct Kv3<'a> {
    b: &'a [u8],
    bin: usize,
    pos: usize,
    eight: usize,
    strings: Vec<String>,
    types: &'a [u8],
    t: usize,
}

fn le32(b: &[u8], p: usize) -> Result<u32, String> {
    b.get(p..p + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| "short KV3".to_string())
}

fn parse_kv3(d: &[u8]) -> Result<Kv, String> {
    if d.get(..4) != Some(b"\x013VK".as_slice()) {
        return Err("not binary KV3".into());
    }
    let comp = le32(d, 20)?;
    let nbin = le32(d, 24)? as usize;
    let nint = le32(d, 28)? as usize;
    let n8 = le32(d, 32)? as usize;
    let buf = if comp == 0 {
        let ln = le32(d, 36)? as usize;
        d.get(40..40 + ln).ok_or("short KV3")?.to_vec()
    } else {
        let usz = le32(d, 36)? as usize;
        lz4_block(d.get(40..).ok_or("short KV3")?, usz)?
    };
    let mut q = (nbin + 3) & !3;
    let nstr = le32(&buf, q)? as usize;
    let pos = q + 4;
    q = pos + nint.saturating_sub(1) * 4;
    q = (q + 7) & !7;
    let eight = q;
    q += n8 * 8;
    let mut strings = Vec::with_capacity(nstr);
    for _ in 0..nstr {
        let end = buf[q..]
            .iter()
            .position(|&c| c == 0)
            .ok_or("short KV3 strings")?
            + q;
        strings.push(String::from_utf8_lossy(&buf[q..end]).into_owned());
        q = end + 1;
    }
    if buf.len() < q + 4 {
        return Err("short KV3 types".into());
    }
    let types_end = buf.len() - 4;
    let mut k = Kv3 {
        b: &buf,
        bin: 0,
        pos,
        eight,
        strings,
        types: &buf[q..types_end],
        t: 0,
    };
    let (t, _) = k.rtype()?;
    k.value(t)
}

impl<'a> Kv3<'a> {
    fn i32(&mut self) -> Result<i32, String> {
        let v = le32(self.b, self.pos)? as i32;
        self.pos += 4;
        Ok(v)
    }
    fn rtype(&mut self) -> Result<(u8, u8), String> {
        let mut t = *self.types.get(self.t).ok_or("short KV3 types")?;
        self.t += 1;
        let mut f = 0;
        if t & 0x80 != 0 {
            t &= 0x3f;
            f = *self.types.get(self.t).ok_or("short KV3 types")?;
            self.t += 1;
        }
        Ok((t, f))
    }
    fn string(&mut self) -> Result<String, String> {
        let id = self.i32()?;
        Ok(if id < 0 {
            String::new()
        } else {
            self.strings
                .get(id as usize)
                .cloned()
                .ok_or("bad KV3 string")?
        })
    }
    fn eight(&mut self) -> Result<[u8; 8], String> {
        let s = self.b.get(self.eight..self.eight + 8).ok_or("short KV3")?;
        self.eight += 8;
        Ok([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
    }
    fn value(&mut self, t: u8) -> Result<Kv, String> {
        Ok(match t {
            1 => Kv::Null,
            2 => {
                let v = *self.b.get(self.bin).ok_or("short KV3")? != 0;
                self.bin += 1;
                Kv::Bool(v)
            }
            3 => Kv::Int(i64::from_le_bytes(self.eight()?)),
            4 => Kv::Int(u64::from_le_bytes(self.eight()?) as i64),
            5 => Kv::Float(f64::from_le_bytes(self.eight()?)),
            6 => Kv::Str(self.string()?),
            7 => {
                let n = self.i32()? as usize;
                let v = self
                    .b
                    .get(self.bin..self.bin + n)
                    .ok_or("short KV3")?
                    .to_vec();
                self.bin += n;
                Kv::Blob(v)
            }
            8 => {
                let n = self.i32()?;
                let mut out = Vec::new();
                for _ in 0..n.max(0) {
                    let (t, _) = self.rtype()?;
                    out.push(self.value(t)?);
                }
                Kv::List(out)
            }
            9 => {
                let n = self.i32()?;
                let mut out = Vec::new();
                for _ in 0..n.max(0) {
                    let key = self.string()?;
                    let (t, _) = self.rtype()?;
                    out.push((key, self.value(t)?));
                }
                Kv::Map(out)
            }
            10 => {
                let n = self.i32()?;
                let (st, _) = self.rtype()?;
                let mut out = Vec::new();
                for _ in 0..n.max(0) {
                    out.push(self.value(st)?);
                }
                Kv::List(out)
            }
            11 => Kv::Int(self.i32()? as i64),
            12 => Kv::Int(self.i32()? as u32 as i64),
            13 => Kv::Bool(true),
            14 => Kv::Bool(false),
            15 => Kv::Int(0),
            16 => Kv::Int(1),
            17 => Kv::Float(0.0),
            18 => Kv::Float(1.0),
            other => return Err(format!("KV3 type {other}")),
        })
    }
}

/// The DATA block of a compiled resource.
fn resource_data(d: &[u8]) -> Result<&[u8], String> {
    let bo = le32(d, 8)? as usize;
    let bc = le32(d, 12)? as usize;
    let mut p = 8 + bo;
    for _ in 0..bc {
        let tag = d.get(p..p + 4).ok_or("short resource")?;
        let off = le32(d, p + 4)? as usize;
        let sz = le32(d, p + 8)? as usize;
        if tag == b"DATA" {
            let s = p + 4 + off;
            return d.get(s..s + sz).ok_or_else(|| "short DATA".to_string());
        }
        p += 12;
    }
    Err("no DATA block".into())
}

/// One entity's key values blob.
fn entity_keys(
    blob: &[u8],
    names: &BTreeMap<u32, &str>,
) -> Result<BTreeMap<String, String>, String> {
    let mut p = 0usize;
    let u32_at = |p: &mut usize| -> Result<u32, String> {
        let v = le32(blob, *p)?;
        *p += 4;
        Ok(v)
    };
    let take = |p: &mut usize, n: usize| -> Result<&[u8], String> {
        let s = blob.get(*p..*p + n).ok_or("short entity")?;
        *p += n;
        Ok(s)
    };
    fn cstr_at(blob: &[u8], p: &mut usize) -> Result<String, String> {
        let end = blob[*p..]
            .iter()
            .position(|&c| c == 0)
            .ok_or("short entity string")?
            + *p;
        let s = String::from_utf8_lossy(&blob[*p..end]).into_owned();
        *p = end + 1;
        Ok(s)
    }
    let value = |p: &mut usize| -> Result<Option<String>, String> {
        let t = u32_at(p)?;
        Ok(Some(match t {
            0 => return Ok(None),
            6 => (take(p, 1)?[0] != 0)
                .then_some("1")
                .unwrap_or("0")
                .to_string(),
            1 => {
                let b = take(p, 4)?;
                format!("{}", f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
            5 | 13 | 36 | 38 => {
                let b = take(p, 4)?;
                format!("{}", i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
            37 => {
                let b = take(p, 4)?;
                format!("{}", u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
            26 | 27 | 34 => {
                let b = take(p, 8)?;
                format!(
                    "{}",
                    i64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
                )
            }
            3 | 14 | 40 | 46 | 47 => {
                let b = take(p, 12)?;
                let f = |i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
                format!("{} {} {}", f(0), f(4), f(8))
            }
            2 | 17 | 29 | 30 | 31 | 54 => cstr_at(blob, p)?,
            9 | 15 | 16 | 39 => {
                take(p, 4)?;
                return Ok(None);
            }
            4 | 28 => {
                take(p, 16)?;
                return Ok(None);
            }
            35 => {
                take(p, 8)?;
                return Ok(None);
            }
            7 => {
                take(p, 2)?;
                return Ok(None);
            }
            8 => {
                take(p, 1)?;
                return Ok(None);
            }
            other => return Err(format!("entity field type {other} at {p}")),
        }))
    };
    u32_at(&mut p)?;
    let nh = u32_at(&mut p)?;
    let ns = u32_at(&mut p)?;
    let mut out = BTreeMap::new();
    for _ in 0..nh {
        let h = u32_at(&mut p)?;
        if let Some(v) = value(&mut p)? {
            let key = names
                .get(&h)
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("#{h:08x}"));
            out.insert(key, v);
        }
    }
    for _ in 0..ns {
        u32_at(&mut p)?;
        let key = cstr_at(blob, &mut p)?.to_lowercase();
        if let Some(v) = value(&mut p)? {
            out.insert(key, v);
        }
    }
    Ok(out)
}

/// The entities of one lump (a `.vents_c` file's bytes).
pub fn lump_entities(data: &[u8], lump: &str) -> Result<Vec<Entity>, String> {
    let names: BTreeMap<u32, &str> = KEYS.iter().map(|k| (murmur2(k.as_bytes()), *k)).collect();
    let root = parse_kv3(resource_data(data)?)?;
    let mut out = Vec::new();
    if let Some(Kv::List(list)) = root.get("m_entityKeyValues") {
        for ent in list {
            if let Some(Kv::Blob(blob)) = ent.get("m_keyValuesData") {
                // An entity using a field type this reader doesn't know is
                // left out (none of the ones read here do).
                if let Ok(keys) = entity_keys(blob, &names) {
                    out.push(Entity {
                        keys,
                        lump: lump.to_string(),
                    });
                }
            }
        }
    }
    Ok(out)
}

/// Every entity in a map's `.vpk`: its own and its templates'.
pub fn vpk_entities(vpk: &Path) -> Result<Vec<Entity>, String> {
    let f = File::open(vpk).map_err(|e| format!("{}: {e}", vpk.display()))?;
    let mut r = BufReader::new(f);
    let lumps = vpk_lumps(&mut r)?;
    let mut out = Vec::new();
    for l in lumps {
        let mut data = l.preload.clone();
        r.seek(SeekFrom::Start(l.offset))
            .map_err(|e| e.to_string())?;
        let mut rest = vec![0u8; l.len as usize];
        r.read_exact(&mut rest).map_err(|e| e.to_string())?;
        data.extend_from_slice(&rest);
        out.extend(lump_entities(&data, &l.path)?);
    }
    Ok(out)
}

/// A map's `.vpk` in the game.
pub fn map_vpk(game_dir: &Path, map: &str) -> PathBuf {
    game_dir
        .join("game")
        .join("hlvr")
        .join("maps")
        .join(format!("{map}.vpk"))
}

/// The `scripted_sequence` flag that starts its idle when the map (or the
/// template) spawns it.
pub const SS_START_ON_SPAWN: u32 = 16;

/// A `scripted_sequence` of the map: the NPC it poses and what it plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScriptSeq {
    /// Its name and its NPC's (`m_iszEntity`), as the game has them.
    pub name: String,
    pub target: String,
    /// The NPC's class, when the map or a template names it.
    pub target_class: String,
    pub flags: u32,
    pub at: [f32; 3],
    pub yaw: f32,
    /// One of the map's own (false: a spawn template's, placed when it spawns).
    pub in_map: bool,
    /// The animations ("" for none): the idle it waits in before the action,
    /// the entry and the action (`m_iszPlay`), and the idle after it.
    pub idle: String,
    pub entry: String,
    pub play: String,
    pub post: String,
    /// The action loops until the sequence is ended.
    pub looped: bool,
}

impl ScriptSeq {
    pub fn starts_on_spawn(&self) -> bool {
        self.flags & SS_START_ON_SPAWN != 0
    }
}

/// The `scripted_sequence`s among a map's entities, with their NPC's class.
pub fn script_seqs(ents: &[Entity]) -> Vec<ScriptSeq> {
    let mut class_of: BTreeMap<String, String> = BTreeMap::new();
    for e in ents {
        let n = e.name();
        if !n.is_empty() && e.class() != "scripted_sequence" {
            class_of.entry(n).or_insert_with(|| e.class().to_string());
        }
    }
    let s = |e: &Entity, k: &str| e.get(k).unwrap_or("").to_string();
    ents.iter()
        .filter(|e| e.class() == "scripted_sequence")
        .map(|e| {
            let target = runtime_name(e.get("m_iszentity").unwrap_or(""));
            ScriptSeq {
                name: e.name(),
                target_class: class_of.get(&target).cloned().unwrap_or_default(),
                target,
                flags: e
                    .get("spawnflags")
                    .and_then(|f| f.parse().ok())
                    .unwrap_or(0),
                at: e.vec3("origin"),
                yaw: e.vec3("angles")[1],
                in_map: e.in_map(),
                idle: s(e, "m_iszidle"),
                entry: s(e, "m_iszentry"),
                play: s(e, "m_iszplay"),
                post: s(e, "m_iszpostidle"),
                looped: e.get("m_bloopactionsequence") == Some("1"),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn murmur2_matches_the_game() {
        // Values from tools/entlump.py (the hashes the game's lumps carry).
        assert_eq!(murmur2(b"classname"), python_murmur2(b"classname"));
        assert_ne!(murmur2(b"m_iszplay"), murmur2(b"m_iszidle"));
    }

    // The same algorithm written the long way, as tools/entlump.py has it.
    fn python_murmur2(data: &[u8]) -> u32 {
        let m: u64 = 0x5bd1e995;
        let mut h: u64 = (0x31415926u64 ^ data.len() as u64) & 0xffff_ffff;
        let mut i = 0;
        let mut len = data.len();
        while len >= 4 {
            let mut k = u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as u64;
            k = (k * m) & 0xffff_ffff;
            k ^= k >> 24;
            k = (k * m) & 0xffff_ffff;
            h = (h * m) & 0xffff_ffff;
            h ^= k;
            i += 4;
            len -= 4;
        }
        if len == 3 {
            h ^= (data[i + 2] as u64) << 16;
        }
        if len >= 2 {
            h ^= (data[i + 1] as u64) << 8;
        }
        if len >= 1 {
            h ^= data[i] as u64;
            h = (h * m) & 0xffff_ffff;
        }
        h ^= h >> 13;
        h = (h * m) & 0xffff_ffff;
        h ^= h >> 15;
        h as u32
    }

    #[test]
    fn lz4_literals_and_matches() {
        // "abcabcabcX": 3 literals, a match of 6 at offset 3, then 1 literal.
        let block = [0x32, b'a', b'b', b'c', 3, 0, 0x10, b'X'];
        assert_eq!(lz4_block(&block, 10).unwrap(), b"abcabcabcX");
        assert!(lz4_block(&[0x10, b'a', 9, 0], 10).is_err());
    }

    #[test]
    fn names_lose_the_prefab_marker() {
        assert_eq!(
            runtime_name("[PR#]4517_ss_zombie_lean_on_pillar"),
            "4517_ss_zombie_lean_on_pillar"
        );
    }

    fn ent(keys: &[(&str, &str)], lump: &str) -> Entity {
        Entity {
            keys: keys
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            lump: lump.to_string(),
        }
    }

    #[test]
    fn sequences_name_their_npc_class() {
        let map = "maps/m/entities/default_ents.vents_c";
        let ents = vec![
            ent(
                &[("classname", "npc_zombie"), ("targetname", "[PR#]z1")],
                map,
            ),
            ent(
                &[
                    ("classname", "scripted_sequence"),
                    ("targetname", "[PR#]ss1"),
                    ("m_iszentity", "[PR#]z1"),
                    ("spawnflags", "240"),
                    ("origin", "-736.875 1068.9558 384.62845"),
                    ("angles", "0 270 0"),
                    ("m_iszidle", "lean_idle"),
                    ("m_iszentry", "lean"),
                    ("m_iszplay", "wander"),
                    ("m_bloopactionsequence", "1"),
                ],
                map,
            ),
            ent(
                &[
                    ("classname", "scripted_sequence"),
                    ("targetname", "ss2"),
                    ("m_iszentity", "crab"),
                ],
                "maps/m/entities/spawn_1.vents_c",
            ),
        ];
        let s = script_seqs(&ents);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].name, "ss1");
        assert_eq!(s[0].target, "z1");
        assert_eq!(s[0].target_class, "npc_zombie");
        assert!(s[0].starts_on_spawn() && s[0].looped && s[0].in_map);
        assert_eq!(
            (s[0].idle.as_str(), s[0].entry.as_str(), s[0].play.as_str()),
            ("lean_idle", "lean", "wander")
        );
        assert_eq!(s[0].yaw, 270.0);
        assert_eq!(s[1].target_class, "");
        assert!(!s[1].in_map && !s[1].starts_on_spawn());
    }

    /// The real map, when the game is installed here: the zombie leaning
    /// on a pillar in a2_pistol (HM-55).
    #[test]
    fn reads_a2_pistol_when_installed() {
        let game = PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx");
        let vpk = map_vpk(&game, "a2_pistol");
        if !vpk.exists() {
            return;
        }
        let ents = vpk_entities(&vpk).unwrap();
        let seqs = script_seqs(&ents);
        let lean = seqs
            .iter()
            .find(|s| s.name == "4517_ss_zombie_lean_on_pillar")
            .unwrap();
        assert_eq!(lean.target, "4517_npc_zombie_leaning_on_wall");
        assert_eq!(lean.target_class, "npc_zombie");
        assert_eq!(lean.idle, "zombie_act_busy_wall_lean_facing_idle");
        assert_eq!(lean.entry, "zombie_act_busy_wall_lean_facing");
        assert!(lean.looped && lean.starts_on_spawn());
        assert!(seqs
            .iter()
            .any(|s| s.name == "ss_vent_headcrab" && !s.in_map));
    }
}
