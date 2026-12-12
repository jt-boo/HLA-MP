//! Network conditions for the local transport: latency, jitter, loss,
//! reordering and duplication, so tests on one PC see what Steam's relays do.
//!
//! The local transport delivers every packet at once and in order. With
//! [`Conditions`] set, each receiving end holds what arrives in a
//! [`Shaper`] and lets it out later:
//!
//! - every packet waits `latency` plus or minus up to `jitter`;
//! - an unreliable packet may be lost (`loss`), held back extra so later ones
//!   overtake it (`reorder`), or arrive twice (`duplicate`);
//! - a reliable packet is only ever late: never lost, never duplicated, and
//!   never ahead of an earlier reliable packet from the same peer;
//! - a peer's disconnect comes after everything it sent.
//!
//! Every choice comes from a seeded generator per peer, so the same seed and
//! the same packets give the same losses, delays and duplicates: a failing
//! run can be replayed with `seed=N`.

use std::collections::{BinaryHeap, HashMap};
use std::fmt;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::transport::{PeerId, Reliability};

/// How bad the network is. [`Conditions::none`] (the default) is the plain
/// local transport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conditions {
    /// One-way delay of every packet.
    pub latency: Duration,
    /// Each packet's delay varies by up to this much either way.
    pub jitter: Duration,
    /// Chance (0 to 1) an unreliable packet is lost.
    pub loss: f64,
    /// Chance (0 to 1) an unreliable packet is held back so later ones
    /// overtake it.
    pub reorder: f64,
    /// Chance (0 to 1) an unreliable packet arrives twice.
    pub duplicate: f64,
    /// Seeds the choices; the same seed replays the same run.
    pub seed: u64,
}

impl Default for Conditions {
    fn default() -> Conditions {
        Conditions::none()
    }
}

impl Conditions {
    /// A perfect network: everything at once, in order.
    pub const fn none() -> Conditions {
        Conditions {
            latency: Duration::ZERO,
            jitter: Duration::ZERO,
            loss: 0.0,
            reorder: 0.0,
            duplicate: 0.0,
            seed: 0,
        }
    }

    /// A poor connection through the relays: 80 ms +/- 30 one way, 5% of
    /// unreliable packets lost, 5% reordered, 2% duplicated.
    pub fn bad(seed: u64) -> Conditions {
        Conditions {
            latency: Duration::from_millis(80),
            jitter: Duration::from_millis(30),
            loss: 0.05,
            reorder: 0.05,
            duplicate: 0.02,
            seed,
        }
    }

    /// A good connection: 30 ms +/- 5 one way, 0.5% loss, nothing else.
    pub fn good(seed: u64) -> Conditions {
        Conditions {
            latency: Duration::from_millis(30),
            jitter: Duration::from_millis(5),
            loss: 0.005,
            reorder: 0.0,
            duplicate: 0.0,
            seed,
        }
    }

    /// True when nothing is changed (the transport skips the shaper).
    pub fn is_none(&self) -> bool {
        self.latency.is_zero()
            && self.jitter.is_zero()
            && self.loss <= 0.0
            && self.reorder <= 0.0
            && self.duplicate <= 0.0
    }

    /// The same conditions with a seed of their own for end `n` (each bot or
    /// app of one run), still decided by this seed.
    pub fn for_end(&self, n: u64) -> Conditions {
        Conditions {
            seed: splitmix(self.seed ^ n.wrapping_mul(0xA24B_AED4_963E_E407)),
            ..*self
        }
    }

    /// Reads a setting such as `bad`, `off`, `good`, `bad,seed=7` or
    /// `latency=80,jitter=30,loss=5,reorder=5,dup=2,seed=7` (times in ms,
    /// chances in percent). A preset comes first; the rest change it. With
    /// no `seed`, one is picked from the clock (the description shows it).
    pub fn parse(text: &str) -> Result<Conditions, String> {
        let mut c = Conditions::none();
        let mut seed = None;
        for (i, part) in text.split(',').map(str::trim).enumerate() {
            match part {
                "off" | "none" if i == 0 => c = Conditions::none(),
                "bad" if i == 0 => c = Conditions::bad(0),
                "good" if i == 0 => c = Conditions::good(0),
                _ => {
                    let (key, value) = part
                        .split_once('=')
                        .ok_or_else(|| format!("unknown network setting {part:?}"))?;
                    let num: f64 = value
                        .trim()
                        .parse()
                        .ok()
                        .filter(|v: &f64| v.is_finite() && *v >= 0.0)
                        .ok_or_else(|| format!("{key} needs a number of 0 or more"))?;
                    let ms = || Duration::from_secs_f64(num / 1000.0);
                    let pct = || {
                        if num > 100.0 {
                            Err(format!("{key} is a percentage, 0 to 100"))
                        } else {
                            Ok(num / 100.0)
                        }
                    };
                    match key.trim() {
                        "latency" => c.latency = ms(),
                        "jitter" => c.jitter = ms(),
                        "loss" => c.loss = pct()?,
                        "reorder" => c.reorder = pct()?,
                        "dup" | "duplicate" => c.duplicate = pct()?,
                        "seed" => {
                            seed = Some(
                                value
                                    .trim()
                                    .parse()
                                    .map_err(|_| "seed needs a whole number".to_string())?,
                            )
                        }
                        k => return Err(format!("unknown network setting {k:?}")),
                    }
                }
            }
        }
        c.seed = seed.unwrap_or_else(clock_seed);
        Ok(c)
    }
}

/// Reads back with [`Conditions::parse`] to the same conditions.
impl fmt::Display for Conditions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_none() {
            return write!(f, "off");
        }
        write!(
            f,
            "latency={},jitter={},loss={},reorder={},dup={},seed={}",
            self.latency.as_secs_f64() * 1000.0,
            self.jitter.as_secs_f64() * 1000.0,
            self.loss * 100.0,
            self.reorder * 100.0,
            self.duplicate * 100.0,
            self.seed
        )
    }
}

fn clock_seed() -> u64 {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    // Small enough to type back in.
    splitmix(t.as_nanos() as u64) % 1_000_000
}

fn splitmix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// A small seeded generator (SplitMix64).
#[derive(Clone, Debug)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn chance(&mut self, p: f64) -> bool {
        p > 0.0 && self.unit() < p
    }
}

/// Something the shaper holds until it is due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    Connected(PeerId),
    Packet(PeerId, Vec<u8>),
    Disconnected(PeerId),
}

struct Item {
    due: Instant,
    order: u64,
    what: Held,
}

impl PartialEq for Item {
    fn eq(&self, o: &Item) -> bool {
        self.due == o.due && self.order == o.order
    }
}
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Item) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Item {
    // Reversed: the heap's top is the earliest due, then the first taken in.
    fn cmp(&self, o: &Item) -> std::cmp::Ordering {
        o.due.cmp(&self.due).then(o.order.cmp(&self.order))
    }
}

#[derive(Default)]
struct PeerState {
    rng: Option<Rng>,
    /// When the last reliable packet is due: later ones never come sooner.
    last_reliable: Option<Instant>,
    /// When the last of anything is due: a disconnect comes after it.
    last_any: Option<Instant>,
}

/// What the shaper did, for tests and reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShaperStats {
    pub reliable: u64,
    pub unreliable: u64,
    pub lost: u64,
    pub reordered: u64,
    pub duplicated: u64,
}

/// Holds what one end receives and lets it out as [`Conditions`] say.
pub struct Shaper {
    cond: Conditions,
    heap: BinaryHeap<Item>,
    order: u64,
    peers: HashMap<PeerId, PeerState>,
    pub stats: ShaperStats,
}

impl Shaper {
    pub fn new(cond: Conditions) -> Shaper {
        Shaper {
            cond,
            heap: BinaryHeap::new(),
            order: 0,
            peers: HashMap::new(),
            stats: ShaperStats::default(),
        }
    }

    pub fn conditions(&self) -> &Conditions {
        &self.cond
    }

    fn push(&mut self, due: Instant, what: Held) {
        self.order += 1;
        self.heap.push(Item {
            due,
            order: self.order,
            what,
        });
    }

    fn peer(&mut self, peer: PeerId) -> &mut PeerState {
        let seed = self.cond.seed;
        let st = self.peers.entry(peer).or_default();
        st.rng
            .get_or_insert_with(|| Rng::new(splitmix(seed ^ splitmix(peer))));
        st
    }

    /// The delay of one packet: latency plus or minus up to jitter.
    fn delay(&mut self, peer: PeerId) -> Duration {
        let (lat, jit) = (self.cond.latency, self.cond.jitter);
        let rng = self.peer(peer).rng.as_mut().expect("made by peer()");
        let spread = (rng.unit() * 2.0 - 1.0) * jit.as_secs_f64();
        Duration::from_secs_f64((lat.as_secs_f64() + spread).max(0.0))
    }

    /// Takes in something that arrived at `now`.
    pub fn admit(&mut self, now: Instant, what: Held) {
        match what {
            Held::Connected(peer) => {
                let st = self.peer(peer);
                st.last_reliable = Some(now);
                st.last_any = Some(now);
                self.push(now, Held::Connected(peer));
            }
            Held::Disconnected(peer) => {
                let st = self.peer(peer);
                let due = st.last_any.map_or(now, |t| t.max(now));
                self.peers.remove(&peer);
                self.push(due, Held::Disconnected(peer));
            }
            Held::Packet(..) => unreachable!("use admit_packet"),
        }
    }

    /// Takes in a packet that arrived at `now`, sent as `how`.
    pub fn admit_packet(&mut self, now: Instant, peer: PeerId, bytes: Vec<u8>, how: Reliability) {
        let delay = self.delay(peer);
        let c = self.cond;
        match how {
            Reliability::Reliable => {
                self.stats.reliable += 1;
                let st = self.peer(peer);
                let mut due = now + delay;
                if let Some(t) = st.last_reliable {
                    due = due.max(t);
                }
                st.last_reliable = Some(due);
                st.last_any = Some(st.last_any.map_or(due, |t| t.max(due)));
                self.push(due, Held::Packet(peer, bytes));
            }
            Reliability::Unreliable => {
                self.stats.unreliable += 1;
                let rng = self.peer(peer).rng.as_mut().expect("made by peer()");
                let lost = rng.chance(c.loss);
                let held_back = rng.chance(c.reorder);
                let twice = rng.chance(c.duplicate);
                let extra = rng.unit();
                if lost {
                    self.stats.lost += 1;
                    return;
                }
                let mut due = now + delay;
                if held_back {
                    // Long enough for the next few packets to overtake it.
                    self.stats.reordered += 1;
                    due += (c.jitter * 2).max(Duration::from_millis(40));
                }
                let mut last = due;
                if twice {
                    self.stats.duplicated += 1;
                    let again = due
                        + Duration::from_secs_f64(
                            extra * c.jitter.max(Duration::from_millis(10)).as_secs_f64(),
                        );
                    last = again;
                    self.push(again, Held::Packet(peer, bytes.clone()));
                }
                let st = self.peer(peer);
                st.last_any = Some(st.last_any.map_or(last, |t| t.max(last)));
                self.push(due, Held::Packet(peer, bytes));
            }
        }
    }

    /// When the next held thing is due, if anything is held.
    pub fn next_due(&self) -> Option<Instant> {
        self.heap.peek().map(|i| i.due)
    }

    /// The next thing due at `now`, if any.
    pub fn pop_due(&mut self, now: Instant) -> Option<Held> {
        if self.heap.peek()?.due <= now {
            self.heap.pop().map(|i| i.what)
        } else {
            None
        }
    }

    /// True when nothing is held.
    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds `n` packets 10 ms apart (`how` each), then takes everything out
    /// in due order: (packet number, due ms after the start).
    fn run(
        cond: Conditions,
        n: u32,
        how: impl Fn(u32) -> Reliability,
    ) -> Vec<(u32, Reliability, u64)> {
        let t0 = Instant::now();
        let mut s = Shaper::new(cond);
        s.admit(t0, Held::Connected(1));
        for i in 0..n {
            let at = t0 + Duration::from_millis(10 * i as u64);
            let mut b = i.to_le_bytes().to_vec();
            b.push(matches!(how(i), Reliability::Reliable) as u8);
            s.admit_packet(at, 1, b, how(i));
        }
        s.admit(
            t0 + Duration::from_millis(10 * n as u64),
            Held::Disconnected(1),
        );
        let mut out = Vec::new();
        let mut saw_disconnect = false;
        while let Some(due) = s.next_due() {
            match s.pop_due(due).unwrap() {
                Held::Connected(_) => assert!(out.is_empty()),
                Held::Packet(_, b) => {
                    assert!(!saw_disconnect, "nothing after the disconnect");
                    let i = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                    let how = if b[4] == 1 {
                        Reliability::Reliable
                    } else {
                        Reliability::Unreliable
                    };
                    out.push((i, how, due.duration_since(t0).as_millis() as u64));
                }
                Held::Disconnected(_) => saw_disconnect = true,
            }
        }
        assert!(saw_disconnect, "the disconnect comes out last");
        out
    }

    #[test]
    fn no_conditions_means_everything_at_once_in_order() {
        let out = run(Conditions::none(), 100, |i| {
            if i % 2 == 0 {
                Reliability::Reliable
            } else {
                Reliability::Unreliable
            }
        });
        let ids: Vec<u32> = out.iter().map(|o| o.0).collect();
        assert_eq!(ids, (0..100).collect::<Vec<_>>());
        for (i, _, due) in out {
            assert_eq!(due, 10 * i as u64, "no delay");
        }
    }

    #[test]
    fn unreliable_loss_rate_is_within_bounds() {
        let mut c = Conditions::bad(42);
        c.reorder = 0.0;
        c.duplicate = 0.0;
        let n = 20_000;
        let out = run(c, n, |_| Reliability::Unreliable);
        let lost = n as usize - out.len();
        // 5% of 20000 = 1000; 4 standard deviations is about 120.
        assert!((850..=1150).contains(&lost), "lost {lost} of {n}");
    }

    #[test]
    fn reliable_packets_are_late_but_never_lost_and_keep_their_order() {
        let mut c = Conditions::bad(7);
        // Even with every unreliable thing turned up high.
        c.loss = 0.5;
        c.reorder = 0.5;
        c.duplicate = 0.5;
        let out = run(c, 2_000, |_| Reliability::Reliable);
        let ids: Vec<u32> = out.iter().map(|o| o.0).collect();
        assert_eq!(ids, (0..2_000).collect::<Vec<_>>(), "all of them, in order");
        for (i, _, due) in &out {
            assert!(
                *due >= 10 * *i as u64 + 50,
                "packet {i} is late: due {due} ms"
            );
        }
    }

    #[test]
    fn reliable_order_is_kept_among_unreliable_ones() {
        let out = run(Conditions::bad(3), 3_000, |i| {
            if i % 3 == 0 {
                Reliability::Reliable
            } else {
                Reliability::Unreliable
            }
        });
        let rel: Vec<u32> = out
            .iter()
            .filter(|o| o.1 == Reliability::Reliable)
            .map(|o| o.0)
            .collect();
        assert_eq!(rel, (0..3_000).step_by(3).collect::<Vec<_>>());
    }

    #[test]
    fn unreliable_packets_get_reordered_and_duplicated() {
        let out = run(Conditions::bad(11), 5_000, |_| Reliability::Unreliable);
        let ids: Vec<u32> = out.iter().map(|o| o.0).collect();
        let overtaken = ids.windows(2).filter(|w| w[1] < w[0]).count();
        let mut sorted = ids.clone();
        sorted.sort();
        let before = sorted.len();
        sorted.dedup();
        let dups = before - sorted.len();
        assert!(overtaken > 50, "{overtaken} out of order");
        // 2% of what was not lost: about 95.
        assert!((50..=150).contains(&dups), "{dups} duplicates");
        for (i, _, due) in &out {
            let sent = 10 * *i as u64;
            assert!(
                *due >= sent + 50 && *due <= sent + 80 + 30 + 60 + 30 + 1,
                "packet {i}: due {due}"
            );
        }
    }

    #[test]
    fn the_same_seed_replays_the_same_run() {
        let how = |i: u32| {
            if i % 4 == 0 {
                Reliability::Reliable
            } else {
                Reliability::Unreliable
            }
        };
        let a = run(Conditions::bad(99), 2_000, how);
        let b = run(Conditions::bad(99), 2_000, how);
        let c = run(Conditions::bad(100), 2_000, how);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn settings_read_and_print_back() {
        let c = Conditions::parse("bad,seed=7").unwrap();
        assert_eq!(c, Conditions::bad(7));
        let c = Conditions::parse("latency=80,jitter=30,loss=5,reorder=5,dup=2,seed=7").unwrap();
        assert_eq!(c, Conditions::bad(7));
        assert_eq!(Conditions::parse(&c.to_string()).unwrap(), c);
        assert!(Conditions::parse("off").unwrap().is_none());
        assert_eq!(Conditions::parse("bad,loss=0,seed=1").unwrap().loss, 0.0);
        assert!(Conditions::parse("awful").is_err());
        assert!(Conditions::parse("loss=150").is_err());
        assert!(Conditions::parse("latency=-3").is_err());
        assert!(Conditions::parse("good").unwrap().seed < 1_000_000);
        assert_ne!(c.for_end(1).seed, c.for_end(2).seed);
        assert_eq!(c.for_end(1).latency, c.latency);
    }
}
