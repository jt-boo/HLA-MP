//! The desync digest (HM-40): finding and repairing a game that drifted from
//! the host's world.
//!
//! Even with host authority games drift: a message lost or late, map logic
//! that ran in one game only, a prop nudged by physics, something a script
//! made or removed. So about every [`DIGEST_EVERY`] the host sends everyone a
//! digest of its world for the current map generation: [`BUCKETS`] hashes,
//! each over the entities whose id falls in that bucket (`id % BUCKETS`),
//! of (id, version, whole state) ([`entity_hash`]).
//!
//! A client works out the same digest from its own copy of the host's world,
//! except that every entity its game *shows* differently from that state
//! (read back through the addon: there or gone, a door open or shut, a
//! puzzle's state, a button's presses, where a resting prop is) adds a
//! different hash ([`digest_with`]). It answers with the buckets that differ
//! and the entities it found different; the host sends that client the
//! states of every entity in those buckets again through the snapshot path
//! (versioned, so a missed message is made good) and each entity the client
//! named as a restate, which the client's game is put back to even when the
//! version isn't newer.
//!
//! Entities the client's game has that the host doesn't know (made there by
//! a script) are removed there when they are enemies or physics objects,
//! except what is each game's own ([`unknown_goes`]: break pieces, gibs,
//! ragdolls). The host's own game's new entities of those kinds aren't
//! shared as spawns either ([`spawn_shared`], HM-45).

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use crate::world::{EntState, World};

/// How many hashes a digest has.
pub const BUCKETS: usize = 32;

/// How often the host sends its digest.
pub const DIGEST_EVERY: Duration = Duration::from_secs(2);

/// The bucket an entity's id falls in.
pub fn bucket_of(id: u32) -> usize {
    id as usize % BUCKETS
}

/// FNV-1a, 64 bits: the same on every machine, nothing to install.
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn bytes(&mut self, b: &[u8]) {
        for x in b {
            self.0 ^= *x as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.bytes(s.as_bytes());
    }
}

/// One entity's share of its bucket: a hash of its id, version and whole
/// state (positions are already fixed point, so equal states hash equal on
/// every machine).
pub fn entity_hash(id: u32, ver: u32, s: &EntState) -> u64 {
    let mut h = Fnv::new();
    h.u32(id);
    h.u32(ver);
    h.u32(s.flags as u32);
    h.u32(s.owner as u32);
    match s.health {
        Some(v) => {
            h.u32(1);
            h.i32(v);
        }
        None => h.u32(0),
    }
    match &s.rest {
        Some(r) => {
            h.u32(1);
            for v in r.pos {
                h.i32(v);
            }
            for a in r.ang {
                h.i32(a as i32);
            }
        }
        None => h.u32(0),
    }
    match &s.spawn {
        Some(sp) => {
            h.u32(1);
            h.str(&sp.class);
            h.str(&sp.name);
            h.str(&sp.model);
            for v in sp.at.pos {
                h.i32(v);
            }
        }
        None => h.u32(0),
    }
    h.u32(s.count);
    h.u32(s.epoch as u32);
    match &s.hold {
        Some(o) => {
            h.u32(1 + o.hand as u32);
            for v in o.off.pos {
                h.i32(v);
            }
        }
        None => h.u32(0),
    }
    match &s.look {
        Some(l) => {
            h.u32(1);
            h.str(l);
        }
        None => h.u32(0),
    }
    match &s.script {
        Some(l) => {
            h.u32(1);
            h.str(l);
        }
        None => h.u32(0),
    }
    match &s.cue {
        Some(c) => {
            h.u32(1);
            h.str(c);
        }
        None => h.u32(0),
    }
    h.0
}

/// What an entity whose game shows something else than its state adds
/// instead: never equal to [`entity_hash`] of the same entity.
fn differs_hash(id: u32, ver: u32, s: &EntState) -> u64 {
    // A different seed, so the two can't cancel out within a bucket.
    !entity_hash(id, ver, s) ^ 0x9e37_79b9_7f4a_7c15
}

/// The host's digest of its world: [`BUCKETS`] sums of [`entity_hash`]
/// (a sum, so the order entities are added in doesn't matter).
pub fn digest(world: &World) -> Vec<u64> {
    digest_with(world, &BTreeSet::new())
}

/// A client's digest: as [`digest`], but each entity in `differs` (its game
/// shows something else than the state it has) adds a different hash, so
/// its bucket can't match the host's.
pub fn digest_with(world: &World, differs: &BTreeSet<u32>) -> Vec<u64> {
    let mut out = vec![0u64; BUCKETS];
    for (id, e) in world.entries() {
        let h = if differs.contains(id) {
            differs_hash(*id, e.ver, &e.state)
        } else {
            entity_hash(*id, e.ver, &e.state)
        };
        let b = &mut out[bucket_of(*id)];
        *b = b.wrapping_add(h);
    }
    // A listed entity never changed has no entry; if its game shows it
    // otherwise, its bucket must still differ.
    for id in differs {
        if world.get(*id).is_none() {
            let b = &mut out[bucket_of(*id)];
            *b = b.wrapping_add(differs_hash(*id, 0, &EntState::default()));
        }
    }
    out
}

/// The buckets where two digests differ (a digest of another length counts
/// as different everywhere).
pub fn differing(a: &[u64], b: &[u64]) -> Vec<u8> {
    if a.len() != b.len() {
        return (0..BUCKETS as u8).collect();
    }
    a.iter()
        .zip(b)
        .enumerate()
        .filter(|(_, (x, y))| x != y)
        .map(|(i, _)| i as u8)
        .collect()
}

/// The entities with a state in these buckets: what the host sends again.
pub fn ids_in(world: &World, buckets: &[u8]) -> BTreeSet<u32> {
    let want: BTreeSet<usize> = buckets.iter().map(|b| *b as usize).collect();
    world
        .entries()
        .keys()
        .filter(|id| want.contains(&bucket_of(**id)))
        .copied()
        .collect()
}

/// Words in a model's file name that make an entity a break piece or gib.
const DEBRIS_WORDS: &[&str] = &["piece", "gib", "chunk", "shard", "debris", "broken"];

/// Whether a model is a break piece or gib, by its file name only. Its
/// folders don't count (HM-370): a whole prop in a `misc_debris` folder,
/// such as the shotgun bar of `a2_headcrabs_tunnel`, is no break piece.
fn break_piece(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    let name = m.rsplit(['/', '\\']).next().unwrap_or(&m);
    DEBRIS_WORDS.iter().any(|w| name.contains(w))
}

/// Classes a client's game may not make by itself (HM-40): enemies (only
/// the host's game runs AI) and physics objects (only the host's game makes
/// shared ones). Other classes a client's game makes stay: puzzles and the
/// player's own equipment make entities of their own.
const UNKNOWN_GOES: &[&str] = &["npc_", "prop_physics", "func_physbox"];

/// Whether an entity a client's game made by itself, that the host's world
/// doesn't have, is removed there. Kept: the pieces of something broken and
/// ragdolls (HM-31 rule 7: each game's own), and every class but enemies
/// and physics objects ([`UNKNOWN_GOES`]). The addon also keeps anything
/// of its own player's (held, worn, carried).
pub fn unknown_goes(class: &str, model: &str) -> bool {
    if !UNKNOWN_GOES.iter().any(|p| class.starts_with(p)) {
        return false;
    }
    !break_piece(model)
}

/// Whether an entity the host's game made after the map loaded is shared
/// as a spawn (HM-45). Not shared: ragdolls (a dead enemy becomes a local
/// ragdoll in each game, HM-32) and the pieces of something broken, by
/// model (HM-31 rule 7: each game breaks its own copy and keeps its own
/// pieces). Enemies are always shared, whatever their model.
pub fn spawn_shared(class: &str, model: &str) -> bool {
    if class.starts_with("prop_ragdoll") {
        return false;
    }
    if class.starts_with("npc_") {
        return true;
    }
    !break_piece(model)
}

/// Repairs made in one map, by entity: how many times each was put back.
/// After [`REPAIR_TRIES`] an entity is left as it is (a prop the game's
/// physics won't keep at the host's rest would be put back forever) and
/// logged once.
pub type RepairCounts = BTreeMap<u32, u32>;

/// Most repairs of one entity in one map generation.
pub const REPAIR_TRIES: u32 = 3;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{flags, QTransform};

    fn world() -> World {
        let mut w = World::new();
        w.new_gen("m");
        for id in 1..=100 {
            w.set(
                id,
                EntState {
                    flags: if id % 3 == 0 { flags::OPEN } else { 0 },
                    count: id % 5,
                    rest: (id % 7 == 0).then_some(QTransform {
                        pos: [id as i32, -3, 64],
                        ang: [0, 9000, 0],
                    }),
                    ..EntState::default()
                },
            );
        }
        w
    }

    #[test]
    fn equal_worlds_have_equal_digests() {
        let a = world();
        // The same states set in another order, through a client's apply.
        let mut b = World::new();
        b.enter(a.gen(), "m");
        for (id, e) in a.entries().iter().rev() {
            b.apply(a.gen(), *id, e.ver, e.state.clone());
        }
        assert_eq!(digest(&a), digest(&b));
        assert!(differing(&digest(&a), &digest(&b)).is_empty());
        assert_eq!(digest(&a).len(), BUCKETS);
    }

    #[test]
    fn a_changed_field_shows_in_its_bucket_only() {
        let a = world();
        let mut b = a.clone();
        let mut s = b.state_of(42);
        s.flags ^= flags::OPEN;
        b.set(42, s);
        assert_eq!(
            differing(&digest(&a), &digest(&b)),
            vec![bucket_of(42) as u8]
        );
        // A rest one step away is a change too.
        let mut c = a.clone();
        let mut s = c.state_of(49);
        s.rest.as_mut().unwrap().pos[0] += 1;
        c.set(49, s);
        assert_eq!(
            differing(&digest(&a), &digest(&c)),
            vec![bucket_of(49) as u8]
        );
        // A version the client missed, with the same state, too.
        let mut d = a.clone();
        let e = d.get(7).unwrap().clone();
        d.apply(d.gen(), 7, e.ver + 1, e.state);
        assert_eq!(
            differing(&digest(&a), &digest(&d)),
            vec![bucket_of(7) as u8]
        );
    }

    #[test]
    fn what_a_game_shows_differently_marks_its_bucket() {
        let a = world();
        let differs: BTreeSet<u32> = [37, 200].into_iter().collect();
        let got = differing(&digest(&a), &digest_with(&a, &differs));
        // 200 has no state (a listed entity never changed): still found.
        let mut want = vec![bucket_of(37) as u8, bucket_of(200) as u8];
        want.sort();
        assert_eq!(got, want);
        let ids = ids_in(&a, &got);
        assert!(ids.contains(&37) && ids.contains(&69));
        assert!(ids.iter().all(|id| got.contains(&(bucket_of(*id) as u8))));
    }

    #[test]
    fn another_length_differs_everywhere() {
        assert_eq!(differing(&[1, 2], &[1, 2, 3]).len(), BUCKETS);
    }

    #[test]
    fn local_debris_stays_and_shared_things_go() {
        assert!(!unknown_goes(
            "prop_ragdoll",
            "models/creatures/zombie/zombie.vmdl"
        ));
        assert!(!unknown_goes(
            "prop_physics",
            "models/props/industrial_board_01/piece_03.vmdl"
        ));
        assert!(!unknown_goes(
            "prop_physics",
            "models/props_junk/wood_crate001a_Gib01.vmdl"
        ));
        assert!(!unknown_goes("item_hlvr_clip_energygun", "-"));
        assert!(!unknown_goes(
            "prop_dynamic",
            "models/hacking/holo_hacking_sphere.vmdl"
        ));
        assert!(!unknown_goes("logic_relay", "-"));
        assert!(unknown_goes(
            "prop_physics",
            "models/props/plastic_bucket_001.vmdl"
        ));
        assert!(unknown_goes(
            "prop_physics_override",
            "models/props/plastic_bucket_001.vmdl"
        ));
        assert!(unknown_goes(
            "npc_zombie",
            "models/creatures/zombie/zombie.vmdl"
        ));
        assert!(unknown_goes("npc_headcrab", "-"));
    }

    #[test]
    fn host_spawns_leave_out_pieces_and_ragdolls() {
        // What the HM-35 run saw shared: a board's pieces and ragdolls.
        assert!(!spawn_shared(
            "prop_physics",
            "models/props/industrial_board_01/piece_01.vmdl"
        ));
        assert!(!spawn_shared(
            "prop_physics",
            "models/props_junk/wood_crate001a_Gib01.vmdl"
        ));
        assert!(!spawn_shared(
            "prop_ragdoll",
            "models/creatures/zombie/zombie.vmdl"
        ));
        assert!(!spawn_shared(
            "prop_ragdoll",
            "models/creatures/headcrab_classic/headcrab_classic.vmdl"
        ));
        // Still shared: enemies, whole props, items, doors.
        assert!(spawn_shared("npc_headcrab", "-"));
        assert!(spawn_shared(
            "npc_zombie",
            "models/creatures/zombie/zombie.vmdl"
        ));
        assert!(spawn_shared(
            "prop_physics",
            "models/props/plastic_bucket_001.vmdl"
        ));
        assert!(spawn_shared(
            "item_hlvr_crafting_currency_small",
            "models/items/currency/crafting_currency_small.vmdl"
        ));
        assert!(spawn_shared("item_hlvr_clip_energygun", "-"));
        assert!(spawn_shared(
            "prop_door_rotating_physics",
            "models/props/doors/door_01.vmdl"
        ));
    }

    #[test]
    fn only_the_file_name_makes_a_break_piece() {
        // HM-370: a whole prop in a misc_debris folder is shared.
        let bar = "models/props/misc_debris/vort_winch_pipe.vmdl";
        assert!(spawn_shared("prop_physics", bar));
        assert!(unknown_goes("prop_physics", bar));
        assert!(spawn_shared(
            "prop_physics",
            "models\\props\\misc_debris\\vort_winch_pipe.vmdl"
        ));
        // Real break pieces stay each game's own, wherever they are.
        for piece in [
            "models/props/misc_debris/crate_gib01.vmdl",
            "models/props/glass/window_shard_03.vmdl",
            "models/props/concrete/wall_chunk_02.vmdl",
            "models/props/misc_debris/Pallet_Broken_01.vmdl",
            "models/props/industrial_board_01/piece_01.vmdl",
            "models/props/wood_debris_01.vmdl",
            "models\\props\\crate_gib02.vmdl",
        ] {
            assert!(!spawn_shared("prop_physics", piece), "{piece}");
            assert!(!unknown_goes("prop_physics", piece), "{piece}");
        }
    }
}
