//! The scripted motions a bot plays: where its head and hands are at any
//! moment, as a pure function of time, so a check can work out where an
//! avatar should be.

use std::f32::consts::TAU;
use std::fmt;

use hlamp_net::{Pose, Transform};

/// How long one loop of every pattern takes, in seconds.
pub const PERIOD: f32 = 4.0;

/// Radius of the circle pattern, in game units.
pub const CIRCLE_RADIUS: f32 = 30.0;

/// How far the walk pattern goes either side of its centre, in game units.
pub const WALK_HALF: f32 = 35.0;

/// A scripted head and hand motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    /// The head goes round a level circle, facing the way it moves; the
    /// hands go along in front of it.
    Circle,
    /// The head stands still; the right hand waves above the shoulder; the
    /// left hangs down.
    Wave,
    /// The head side-steps back and forth along a line, facing the host and
    /// bobbing a little; the hands swing. (Side steps, so the body never
    /// turns on the spot: a sudden turn would swing the hands faster than
    /// an avatar can follow.)
    Walk,
}

impl Pattern {
    pub const ALL: [Pattern; 3] = [Pattern::Circle, Pattern::Wave, Pattern::Walk];

    pub fn parse(text: &str) -> Option<Pattern> {
        match text.trim().to_ascii_lowercase().as_str() {
            "circle" => Some(Pattern::Circle),
            "wave" => Some(Pattern::Wave),
            "walk" => Some(Pattern::Walk),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Pattern::Circle => "circle",
            Pattern::Wave => "wave",
            Pattern::Walk => "walk",
        }
    }

    /// The pattern a bot in `slot` plays when none is chosen: circle, wave,
    /// walk, circle, ... by slot.
    pub fn for_slot(slot: u8) -> Pattern {
        Pattern::ALL[(slot as usize + 2) % 3]
    }

    /// The pose at `t` seconds into the pattern, around `center` (where the
    /// head stands, or the middle of its path). `seq` is left 0.
    pub fn pose(self, center: [f32; 3], t: f32) -> Pose {
        let w = TAU * (t / PERIOD).rem_euclid(1.0);
        let (head, yaw) = match self {
            Pattern::Circle => (
                add(
                    center,
                    [CIRCLE_RADIUS * w.cos(), CIRCLE_RADIUS * w.sin(), 0.0],
                ),
                // Moving anticlockwise: facing 90 degrees past the radius.
                w.to_degrees() + 90.0,
            ),
            Pattern::Wave => (center, 180.0),
            Pattern::Walk => {
                // From one end (-1) to the other (+1) and back, slowing at the ends.
                let bob = 2.0 * (2.0 * w).sin().abs();
                (add(center, [0.0, -WALK_HALF * w.cos(), bob]), 180.0)
            }
        };
        let (left, right) = match self {
            Pattern::Circle => (
                local(head, yaw, 18.0, 10.0, -22.0),
                local(head, yaw, 18.0, -10.0, -22.0),
            ),
            Pattern::Wave => {
                let side = (3.0 * w).sin();
                (
                    local(head, yaw, 5.0, 15.0, -30.0),
                    local(head, yaw, 10.0, -18.0 + 12.0 * side, 12.0),
                )
            }
            Pattern::Walk => {
                let swing = 6.0 * (2.0 * w).sin();
                (
                    local(head, yaw, 5.0 + swing, 15.0, -30.0),
                    local(head, yaw, 5.0 - swing, -15.0, -30.0),
                )
            }
        };
        let pitch = match self {
            Pattern::Wave => 5.0 * (w).sin(),
            _ => 0.0,
        };
        Pose {
            seq: 0,
            head: Transform {
                pos: head,
                ang: [pitch, wrap(yaw), 0.0],
            },
            left: Some(Transform {
                pos: left,
                ang: [20.0, wrap(yaw - 15.0), 0.0],
            }),
            right: Some(Transform {
                pos: right,
                ang: [20.0, wrap(yaw + 15.0), 0.0],
            }),
            ..Default::default()
        }
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Where the bot in `slot` plays its pattern, given the host player's head
/// (`anchor`): in a row in front of the host, two ranks deep, one place per
/// slot, so ten players don't overlap.
pub fn center_for(anchor: [f32; 3], slot: u8) -> [f32; 3] {
    let s = slot as f32;
    let rank = if slot % 2 == 0 { 180.0 } else { 120.0 };
    add(anchor, [rank, (s - 5.0) * 70.0, 0.0])
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// A point `fwd` ahead, `side` to the left and `up` above `at`, for a body
/// facing `yaw` degrees.
fn local(at: [f32; 3], yaw: f32, fwd: f32, side: f32, up: f32) -> [f32; 3] {
    let (s, c) = yaw.to_radians().sin_cos();
    [
        at[0] + fwd * c - side * s,
        at[1] + fwd * s + side * c,
        at[2] + up,
    ]
}

/// An angle in (-180, 180].
pub fn wrap(a: f32) -> f32 {
    let mut a = a % 360.0;
    if a > 180.0 {
        a -= 360.0;
    } else if a <= -180.0 {
        a += 360.0;
    }
    a
}

/// The largest distance between matching parts of two poses (a part on one
/// side only counts as infinitely far).
pub fn distance(a: &Pose, b: &Pose) -> f32 {
    let d = |x: Option<&Transform>, y: Option<&Transform>| match (x, y) {
        (None, None) => 0.0,
        (Some(x), Some(y)) => (0..3)
            .map(|i| (x.pos[i] - y.pos[i]).powi(2))
            .sum::<f32>()
            .sqrt(),
        _ => f32::INFINITY,
    };
    d(Some(&a.head), Some(&b.head))
        .max(d(a.left.as_ref(), b.left.as_ref()))
        .max(d(a.right.as_ref(), b.right.as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: [f32; 3] = [100.0, -50.0, 64.0];

    fn head(p: &Pose) -> [f32; 3] {
        p.head.pos
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3)
    }

    #[test]
    fn names_parse_back() {
        for p in Pattern::ALL {
            assert_eq!(Pattern::parse(p.name()), Some(p));
        }
        assert_eq!(Pattern::parse(" Wave "), Some(Pattern::Wave));
        assert_eq!(Pattern::parse("dance"), None);
    }

    #[test]
    fn slots_take_turns() {
        assert_eq!(Pattern::for_slot(1), Pattern::Circle);
        assert_eq!(Pattern::for_slot(2), Pattern::Wave);
        assert_eq!(Pattern::for_slot(3), Pattern::Walk);
        assert_eq!(Pattern::for_slot(4), Pattern::Circle);
    }

    #[test]
    fn every_pattern_loops_and_has_hands() {
        for p in Pattern::ALL {
            for t in [0.0, 0.7, 1.3, 2.9] {
                let a = p.pose(C, t);
                let b = p.pose(C, t + PERIOD);
                assert!(distance(&a, &b) < 1e-2, "{p} at {t}s does not loop");
                assert!(a.left.is_some() && a.right.is_some(), "{p} has no hands");
                for ang in [a.head.ang, a.left.unwrap().ang, a.right.unwrap().ang] {
                    assert!(ang.iter().all(|x| *x > -180.0 && *x <= 180.0));
                }
            }
        }
    }

    #[test]
    fn circle_goes_round_its_centre() {
        for i in 0..40 {
            let t = i as f32 * 0.1;
            let h = head(&Pattern::Circle.pose(C, t));
            let r = ((h[0] - C[0]).powi(2) + (h[1] - C[1]).powi(2)).sqrt();
            assert!((r - CIRCLE_RADIUS).abs() < 1e-3);
            assert_eq!(h[2], C[2]);
        }
        // A quarter period later it is a quarter of the way round.
        assert!(near(
            head(&Pattern::Circle.pose(C, 0.0)),
            [130.0, -50.0, 64.0]
        ));
        assert!(near(
            head(&Pattern::Circle.pose(C, 1.0)),
            [100.0, -20.0, 64.0]
        ));
        // Facing the way it moves: at the start that is +y, yaw 90.
        assert!((Pattern::Circle.pose(C, 0.0).head.ang[1] - 90.0).abs() < 1e-3);
    }

    #[test]
    fn wave_keeps_the_head_still_and_moves_the_right_hand() {
        let a = Pattern::Wave.pose(C, 0.0);
        let b = Pattern::Wave.pose(C, PERIOD / 12.0);
        assert!(near(a.head.pos, C) && near(b.head.pos, C));
        assert!(near(a.left.unwrap().pos, b.left.unwrap().pos));
        let moved = distance(
            &Pose {
                left: None,
                right: a.right,
                ..a
            },
            &Pose {
                left: None,
                right: b.right,
                ..a
            },
        );
        assert!(moved > 5.0, "the right hand should wave, moved {moved}");
        // The waving hand is above the head; the other below.
        assert!(a.right.unwrap().pos[2] > C[2]);
        assert!(a.left.unwrap().pos[2] < C[2]);
    }

    #[test]
    fn walk_goes_end_to_end_facing_the_host() {
        let at = |t: f32| head(&Pattern::Walk.pose(C, t));
        assert!((at(0.0)[1] - (C[1] - WALK_HALF)).abs() < 1e-3);
        assert!((at(PERIOD / 2.0)[1] - (C[1] + WALK_HALF)).abs() < 1e-3);
        assert!((at(PERIOD / 4.0)[1] - C[1]).abs() < 1e-3);
        assert_eq!(at(1.0)[0], C[0]);
        assert!(at(PERIOD / 8.0)[2] > C[2], "the head bobs");
        for t in [0.5, 1.9, 2.5, 3.9] {
            assert_eq!(Pattern::Walk.pose(C, t).head.ang[1], 180.0);
        }
    }

    #[test]
    fn patterns_move_at_walking_speed() {
        // Under 80 units a second, so smoothing keeps up within a few units.
        for p in Pattern::ALL {
            for i in 0..400 {
                let t = i as f32 * 0.01;
                let d = distance(&p.pose(C, t), &p.pose(C, t + 0.01));
                assert!(d / 0.01 < 80.0, "{p} moves {} units/s at {t}s", d / 0.01);
            }
        }
    }

    #[test]
    fn ten_players_get_separate_places() {
        let anchor = [0.0, 0.0, 0.0];
        let places: Vec<[f32; 3]> = (1..=9).map(|s| center_for(anchor, s)).collect();
        for (i, a) in places.iter().enumerate() {
            // Well in front of the host.
            assert!(a[0] >= 120.0);
            for b in &places[i + 1..] {
                let d = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
                assert!(d > 2.0 * CIRCLE_RADIUS, "places {a:?} and {b:?} overlap");
            }
        }
    }
}
