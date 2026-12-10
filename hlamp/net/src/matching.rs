//! Matching a game's own entities to the host's load-time list (HM-26's
//! scheme, `docs/research/chapter.md`).
//!
//! For each class and name: every pair within [`MATCH_RANGE`] units is a
//! candidate, and the closest pairs are taken first; whatever is left of
//! that class and name is paired in walk order (the host's ids are its walk
//! order; the client's `n` is its own). What still has no partner is a
//! leftover on one side or the other, reported to the host, never guessed.

use std::collections::BTreeMap;

use crate::world::{Listed, MatchReport, MATCH_SAMPLES, POS_SCALE};

/// How far apart (game units) two entities of the same class and name may
/// stand and still be matched by place.
pub const MATCH_RANGE: f32 = 16.0;

/// One of this game's entities, as its addon listed it.
#[derive(Clone, Debug, PartialEq)]
pub struct Local {
    /// The entity's place in this game's walk order.
    pub n: u32,
    pub class: String,
    pub name: String,
    pub pos: [f32; 3],
}

/// The outcome: this game's `n` -> the host's id, and the summary for the
/// host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Matched {
    pub ids: BTreeMap<u32, u32>,
    pub by_place: u32,
    pub by_order: u32,
    /// This game's leftovers (`n`) and the host's (`id`).
    pub local_left: Vec<u32>,
    pub host_left: Vec<u32>,
    pub ties: u32,
}

impl Matched {
    /// The summary sent to the host.
    pub fn report(&self, local: &[Local], host: &[Listed]) -> MatchReport {
        let mut samples = Vec::new();
        for n in &self.local_left {
            if let Some(l) = local.iter().find(|l| l.n == *n) {
                samples.push(format!("client:{}/{}", l.class, l.name));
            }
        }
        for id in &self.host_left {
            if let Some(h) = host.iter().find(|h| h.id == *id) {
                samples.push(format!("host:{}/{}", h.class, h.name));
            }
        }
        samples.truncate(MATCH_SAMPLES);
        MatchReport {
            matched: self.ids.len() as u32,
            client_left: self.local_left.len() as u32,
            host_left: self.host_left.len() as u32,
            ties: self.ties,
            samples,
        }
    }
}

fn dist2(a: [f32; 3], b: [i32; 3]) -> f32 {
    (0..3)
        .map(|k| (a[k] - b[k] as f32 / POS_SCALE).powi(2))
        .sum()
}

/// One class and name: the host's entities and ours.
type Group<'a> = (Vec<&'a Listed>, Vec<&'a Local>);

/// Matches `local` (this game's list) to `host` (the host's load-time list).
pub fn match_entities(host: &[Listed], local: &[Local]) -> Matched {
    let mut groups: BTreeMap<(&str, &str), Group> = BTreeMap::new();
    for h in host {
        groups.entry((&h.class, &h.name)).or_default().0.push(h);
    }
    for l in local {
        groups.entry((&l.class, &l.name)).or_default().1.push(l);
    }
    let range2 = MATCH_RANGE * MATCH_RANGE;
    let mut out = Matched::default();
    for (_, (mut hs, mut ls)) in groups {
        // Closest pairs first.
        let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
        for (j, l) in ls.iter().enumerate() {
            let mut in_range = 0;
            for (i, h) in hs.iter().enumerate() {
                let d = dist2(l.pos, h.pos);
                if d <= range2 {
                    pairs.push((d, i, j));
                    in_range += 1;
                }
            }
            if in_range > 1 {
                out.ties += 1;
            }
        }
        pairs.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(hs[a.1].id.cmp(&hs[b.1].id))
                .then(ls[a.2].n.cmp(&ls[b.2].n))
        });
        let mut h_used = vec![false; hs.len()];
        let mut l_used = vec![false; ls.len()];
        for (_, i, j) in pairs {
            if h_used[i] || l_used[j] {
                continue;
            }
            h_used[i] = true;
            l_used[j] = true;
            out.ids.insert(ls[j].n, hs[i].id);
            out.by_place += 1;
        }
        // The rest in walk order.
        let mut k = 0;
        hs.retain(|_| {
            k += 1;
            !h_used[k - 1]
        });
        let mut k = 0;
        ls.retain(|_| {
            k += 1;
            !l_used[k - 1]
        });
        hs.sort_by_key(|h| h.id);
        ls.sort_by_key(|l| l.n);
        let both = hs.len().min(ls.len());
        for i in 0..both {
            out.ids.insert(ls[i].n, hs[i].id);
            out.by_order += 1;
        }
        out.host_left.extend(hs[both..].iter().map(|h| h.id));
        out.local_left.extend(ls[both..].iter().map(|l| l.n));
    }
    out.host_left.sort_unstable();
    out.local_left.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::quantise_pos;

    fn h(id: u32, class: &str, name: &str, pos: [f32; 3]) -> Listed {
        Listed {
            id,
            class: class.into(),
            name: name.into(),
            pos: quantise_pos(pos),
        }
    }

    fn l(n: u32, class: &str, name: &str, pos: [f32; 3]) -> Local {
        Local {
            n,
            class: class.into(),
            name: name.into(),
            pos,
        }
    }

    #[test]
    fn same_class_and_name_match_by_nearest_place() {
        let host = vec![
            h(1, "prop_physics", "", [0.0, 0.0, 0.0]),
            h(2, "prop_physics", "", [10.0, 0.0, 0.0]),
            h(3, "prop_door_rotating", "door", [100.0, 0.0, 0.0]),
        ];
        // The client walked them in another order, slightly off.
        let local = vec![
            l(7, "prop_door_rotating", "door", [100.5, 0.0, 0.0]),
            l(8, "prop_physics", "", [9.0, 0.0, 0.0]),
            l(9, "prop_physics", "", [1.0, 0.0, 0.0]),
        ];
        let m = match_entities(&host, &local);
        assert_eq!(m.ids, BTreeMap::from([(7, 3), (8, 2), (9, 1)]));
        assert_eq!((m.by_place, m.by_order), (3, 0));
        assert_eq!(m.ties, 2, "each prop had both host props in range");
        assert!(m.local_left.is_empty() && m.host_left.is_empty());
    }

    #[test]
    fn moved_entities_fall_back_to_walk_order() {
        // A train moving while the map loads: far from where the host saw it.
        let host = vec![
            h(5, "func_tracktrain", "train", [0.0, 0.0, 0.0]),
            h(6, "func_tracktrain", "train", [500.0, 0.0, 0.0]),
        ];
        let local = vec![
            l(2, "func_tracktrain", "train", [300.0, 0.0, 0.0]),
            l(1, "func_tracktrain", "train", [900.0, 0.0, 0.0]),
        ];
        let m = match_entities(&host, &local);
        assert_eq!(m.ids, BTreeMap::from([(1, 5), (2, 6)]));
        assert_eq!(m.by_order, 2);
    }

    #[test]
    fn leftovers_are_reported_not_guessed() {
        let host = vec![h(1, "baseanimating", "Console1", [0.0; 3])];
        let local = vec![l(1, "baseanimating", "Console2", [0.0; 3])];
        let m = match_entities(&host, &local);
        assert!(m.ids.is_empty());
        assert_eq!(m.local_left, vec![1]);
        assert_eq!(m.host_left, vec![1]);
        let r = m.report(&local, &host);
        assert_eq!((r.matched, r.client_left, r.host_left), (0, 1, 1));
        assert_eq!(
            r.samples,
            vec![
                "client:baseanimating/Console2".to_string(),
                "host:baseanimating/Console1".to_string()
            ]
        );
    }

    #[test]
    fn closest_pairs_win_even_when_listed_later() {
        // Client entity 1 is in range of both, but host 2 is the only one
        // in range of client entity 2: closest-first gives each its own.
        let host = vec![
            h(1, "c", "", [0.0, 0.0, 0.0]),
            h(2, "c", "", [12.0, 0.0, 0.0]),
        ];
        let local = vec![
            l(1, "c", "", [6.5, 0.0, 0.0]),
            l(2, "c", "", [12.0, 1.0, 0.0]),
        ];
        let m = match_entities(&host, &local);
        assert_eq!(m.ids, BTreeMap::from([(1, 1), (2, 2)]));
    }
}
