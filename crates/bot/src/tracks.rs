//! P-7 (HM-262): the whole-world compare over time.
//!
//! The addon's recorder (`hlamp_wtrack`, HM-261; format in
//! `addon/README.md`, "The whole-world track recorder") prints a `TRK*`
//! line for what a player could see of every entity of a visible kind,
//! 5 times a second, only when it changed. This module reads both games'
//! lines for one step and reports every difference in what a player would
//! see, over the whole step, not only at its end:
//!
//! 1. [`parse_game`] turns one game's lines into per-entity tracks, with
//!    its game times moved onto the bot's clock (when each line arrived).
//! 2. [`compare`] matches entities across the games (class, name without
//!    the client's `_hlampcue`, nearest place within [`MATCH_DIST`] at
//!    first sight, then the order each game saw them; map and run-time
//!    entities apart) and compares each pair at matching times: the
//!    client's game [`DELAY_MS`] later for an entity the host shares (the
//!    client plays the host's samples that far behind, HM-76), both at the
//!    same time for one each game runs alone. Fields: exists, visible,
//!    alpha, place, attachment, angles, parent, sequence, cycle and
//!    playback (stopped in one game). The client's hidden copy of a shared
//!    actor is seen through its puppet, and its ragdoll of a dead enemy
//!    takes the enemy's name ([`stand_ins`], HM-270).
//! 3. What is meant to differ comes from `crates/bot/routes/expected.txt`
//!    ([`EXPECTED_FILE`], [`parse_expected`]), rules with a reason; each
//!    rule is printed with what it covered, so a run shows what it didn't
//!    compare. Differences with an open ticket still go through
//!    `known.txt` (HM-215, [`crate::known`]): [`Report::differences`] are
//!    plain lines for it.
//!
//! See `docs/systems/bots.md`, "The whole-world compare".

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

pub use hlamp_net::props::DELAY_MS;

/// Place apart (units) beyond which an entity's origin or attachment
/// differs. Tight: the shared world's own compare holds props to about a
/// unit at rest; 8 leaves room only for the recorder's one decimal, the
/// clock's few hundredths of a second at a train's or flyby's speed, and
/// sampling, so a train 20 units behind or a flyby on another path shows.
pub const POS_TOL: f64 = 8.0;

/// Angles apart (degrees, any of pitch, yaw, roll) beyond which they
/// differ: a turning train or a flyby's banking, not the recorder's one
/// decimal.
pub const ANG_TOL: f64 = 5.0;

/// Animation cycle apart (fraction of the sequence, wrapped) beyond which
/// it differs: a tenth of a loop, about 0.1 s of a one-second idle.
pub const CYCLE_TOL: f64 = 0.1;

/// A difference must last this long (seconds, about 2.5 samples at 5 a
/// second) before it counts, so one sample's jitter doesn't show and a
/// flyby on a different path or a train behind for a second does.
pub const MIN_SPAN: f64 = 0.5;

/// How often the tracks are compared (seconds): half the recorder's
/// default period, so a span is measured to a tenth of a second.
pub const GRID: f64 = 0.1;

/// The other game is looked at this much before and after (seconds): what
/// the clocks can't line up (a line's way through the console, a sample
/// spread over a few frames). Small, so a track behind by a fifth of a
/// second still shows.
pub const SLACK: f64 = 0.05;

/// Two lines of one entity this far apart (in samples) or closer are a
/// track in motion and are drawn as a line between them; farther apart,
/// the entity held still in between (only changes are sent).
pub const INTERP_SAMPLES: f64 = 2.0;

/// Playback counts as running when the cycle moved this much in
/// [`STALL_WINDOW`].
pub const STALL_EPS: f64 = 0.005;

/// How far back (seconds) to look for the cycle moving: two samples.
pub const STALL_WINDOW: f64 = 0.4;

/// Map entities of the same class and name are matched across games by
/// their place at first sight when within this many units (the id scheme
/// of `docs/research/chapter.md`), then by the order each game saw them.
pub const MATCH_DIST: f64 = 16.0;

/// The recorder's default rate, when a recording doesn't say.
const DEFAULT_HZ: f64 = 5.0;

/// The rules file next to the routes.
pub const EXPECTED_FILE: &str = "expected.txt";

/// What can differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    Exists,
    Visible,
    Alpha,
    Place,
    Attachment,
    Angles,
    Parent,
    Sequence,
    Cycle,
    Playback,
}

impl Field {
    pub const ALL: [Field; 10] = [
        Field::Exists,
        Field::Visible,
        Field::Alpha,
        Field::Place,
        Field::Attachment,
        Field::Angles,
        Field::Parent,
        Field::Sequence,
        Field::Cycle,
        Field::Playback,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Field::Exists => "exists",
            Field::Visible => "visible",
            Field::Alpha => "alpha",
            Field::Place => "place",
            Field::Attachment => "attachment",
            Field::Angles => "angles",
            Field::Parent => "parent",
            Field::Sequence => "sequence",
            Field::Cycle => "cycle",
            Field::Playback => "playback",
        }
    }

    pub fn from_name(s: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|f| f.name() == s)
    }
}

/// One `TRK` line: what a player could see of an entity from `t` on.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    /// On the bot's clock (seconds).
    pub t: f64,
    pub o: Option<[f64; 3]>,
    pub a: Option<[f64; 3]>,
    pub s: Option<String>,
    pub y: Option<f64>,
    pub al: Option<i64>,
    /// The parent's key in this game.
    pub p: Option<String>,
    /// Attachment 1's offset from the origin.
    pub at: Option<[f64; 3]>,
    /// The shared id, when the entity is shared.
    pub id: Option<String>,
}

/// One entity's track in one game.
#[derive(Clone, Debug)]
pub struct Ent {
    /// `class/name/k`, this game's key.
    pub key: String,
    pub class: String,
    /// The name without the client's `_hlampcue`.
    pub name: String,
    /// Seen in the map's first walk.
    pub w0: bool,
    /// Where it was first seen.
    pub bo: Option<[f64; 3]>,
    /// Its order among its class and name (the key's `k`).
    pub k: u32,
    pub samples: Vec<Sample>,
    /// When it went (bot's clock).
    pub gone: Option<f64>,
    /// HM-270: a client's copy whose track is its puppet's ([`stand_ins`]).
    pub puppet: bool,
}

impl Ent {
    /// HM-270: its sequence never changes and its cycle stays 0 the whole
    /// recording: what a script reads of an actor whose animation graph
    /// plays what it shows (`docs/research/enemies.md`, "What a script
    /// reads": a citizen reads `idle_subtle` and cycle 0 in a scene or
    /// walking). Such a read says nothing about its animation.
    fn reads_no_animation(&self) -> bool {
        let Some(first) = self.samples.first() else {
            return false;
        };
        self.samples
            .iter()
            .all(|s| s.s == first.s && s.y.map_or(true, |y| y == 0.0))
    }

    fn first(&self) -> Option<f64> {
        self.samples.first().map(|s| s.t)
    }

    fn shared(&self) -> bool {
        self.samples.iter().any(|s| s.id.is_some())
    }

    fn exists(&self, t: f64) -> bool {
        self.first().is_some_and(|f| f <= t) && self.gone.map_or(true, |g| t < g)
    }

    /// The last sample at or before `t`.
    fn idx(&self, t: f64) -> Option<usize> {
        let n = self.samples.partition_point(|s| s.t <= t);
        n.checked_sub(1)
    }

    fn at(&self, t: f64) -> Option<&Sample> {
        self.idx(t).map(|i| &self.samples[i])
    }

    /// A vector field at `t`: along the line to the next sample while the
    /// entity is in motion, held otherwise.
    fn vec_at(
        &self,
        t: f64,
        period: f64,
        get: fn(&Sample) -> Option<[f64; 3]>,
        angles: bool,
    ) -> Option<[f64; 3]> {
        let i = self.idx(t)?;
        let a = get(&self.samples[i])?;
        let Some(next) = self.samples.get(i + 1) else {
            return Some(a);
        };
        let gap = next.t - self.samples[i].t;
        if gap <= 0.0 || gap > INTERP_SAMPLES * period + 1e-6 {
            return Some(a);
        }
        let Some(b) = get(next) else { return Some(a) };
        let f = (t - self.samples[i].t) / gap;
        let mut out = [0.0; 3];
        for j in 0..3 {
            let d = if angles {
                wrap(b[j] - a[j])
            } else {
                b[j] - a[j]
            };
            out[j] = a[j] + d * f;
        }
        Some(out)
    }

    fn origin(&self, t: f64, period: f64) -> Option<[f64; 3]> {
        self.vec_at(t, period, |s| s.o, false)
    }

    fn angles(&self, t: f64, period: f64) -> Option<[f64; 3]> {
        self.vec_at(t, period, |s| s.a, true)
    }

    /// Attachment 1 in the world: origin plus its offset.
    fn attach(&self, t: f64, period: f64) -> Option<[f64; 3]> {
        let o = self.origin(t, period)?;
        let at = self.vec_at(t, period, |s| s.at, false)?;
        Some([o[0] + at[0], o[1] + at[1], o[2] + at[2]])
    }

    /// The cycle at `t`, along the loop to the next sample (forward, so
    /// 0.9 then 0.1 passes 1.0) when the sequence stays the same.
    fn cycle(&self, t: f64, period: f64) -> Option<f64> {
        let i = self.idx(t)?;
        let cur = &self.samples[i];
        let a = cur.y?;
        let Some(next) = self.samples.get(i + 1) else {
            return Some(a);
        };
        let gap = next.t - cur.t;
        if gap <= 0.0 || gap > INTERP_SAMPLES * period + 1e-6 || next.s != cur.s {
            return Some(a);
        }
        let Some(mut b) = next.y else { return Some(a) };
        if b < a {
            b += 1.0;
        }
        let v = a + (b - a) * (t - cur.t) / gap;
        Some(v - v.floor())
    }

    fn visible(&self, t: f64) -> bool {
        self.at(t).map_or(true, |s| s.al != Some(0))
    }
}

/// One game's recording of a step.
#[derive(Clone, Debug, Default)]
pub struct Game {
    pub ents: Vec<Ent>,
    /// When the recording began, its first full sample ended, and it
    /// stopped (bot's clock).
    pub start: f64,
    pub ready: f64,
    pub stop: f64,
    /// Seconds between samples.
    pub period: f64,
    /// The bot's clock minus this game's `Time()`: measured as the least
    /// of (arrival - game time) over the lines, the line that came fastest.
    pub offset: f64,
    /// Lines that couldn't be read (a `TRK` for an index with no `TRKE`,
    /// a field missing): counted, never silently dropped.
    pub bad: usize,
}

fn fields(rest: &[&str]) -> HashMap<String, String> {
    rest.iter()
        .filter_map(|t| t.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn num(f: &HashMap<String, String>, k: &str) -> Option<f64> {
    f.get(k).and_then(|v| v.parse().ok())
}

fn vec3(v: Option<&String>) -> Option<[f64; 3]> {
    let v = v?;
    let mut it = v.split(',').map(|x| x.parse::<f64>());
    let out = [it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?];
    if it.next().is_some() {
        return None;
    }
    Some(out)
}

fn opt(v: Option<&String>) -> Option<String> {
    v.filter(|s| s.as_str() != "-").cloned()
}

const TAGS: [&str; 7] = [
    "TRKSTART",
    "TRKE",
    "TRK",
    "TRKGONE",
    "TRKSAMPLE",
    "TRKSTOP",
    "TRKSTATE",
];

/// Reads one game's lines for a step: `(arrival, line)`, the arrival on
/// the bot's clock in seconds, the line as the console printed it (any
/// prefix before the `TRK*` tag, such as `HLAMP 3`, is skipped; lines
/// without one are ignored). A `TRKSTART` begins afresh, so the last
/// recording in the lines is the one read.
pub fn parse_game<S: AsRef<str>>(lines: &[(f64, S)]) -> Game {
    let mut g = Game {
        offset: f64::INFINITY,
        ..Game::default()
    };
    let mut hz = DEFAULT_HZ;
    let mut start: Option<f64> = None;
    let mut ready: Option<f64> = None;
    let mut stop: Option<f64> = None;
    let mut last_t: Option<f64> = None;
    let mut by_index: HashMap<String, usize> = HashMap::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (wall, line) in lines {
        let toks: Vec<&str> = line.as_ref().split_whitespace().collect();
        let Some(pos) = toks.iter().position(|t| TAGS.contains(t)) else {
            continue;
        };
        let tag = toks[pos];
        let f = fields(&toks[pos + 1..]);
        let t = num(&f, "t").or_else(|| num(&f, "t1"));
        if let Some(t) = t {
            g.offset = g.offset.min(wall - t);
            last_t = Some(last_t.map_or(t, |l: f64| l.max(t)));
        }
        match tag {
            "TRKSTART" => {
                g.ents.clear();
                by_index.clear();
                by_key.clear();
                start = t;
                ready = None;
                stop = None;
                hz = num(&f, "hz").filter(|h| *h > 0.0).unwrap_or(DEFAULT_HZ);
            }
            "TRKE" => {
                let (Some(key), Some(i)) = (f.get("key"), f.get("i")) else {
                    g.bad += 1;
                    continue;
                };
                let n = f.get("n").map(String::as_str).unwrap_or("_");
                let name = n.strip_suffix("_hlampcue").unwrap_or(n).to_string();
                let k = key
                    .rsplit('/')
                    .next()
                    .and_then(|k| k.parse().ok())
                    .unwrap_or(0);
                let at = *by_key.entry(key.clone()).or_insert_with(|| {
                    g.ents.push(Ent {
                        key: key.clone(),
                        class: f.get("c").cloned().unwrap_or_else(|| "_".into()),
                        name,
                        w0: f.get("w0").is_some_and(|v| v == "1"),
                        bo: vec3(f.get("bo")),
                        k,
                        samples: Vec::new(),
                        gone: None,
                        puppet: false,
                    });
                    g.ents.len() - 1
                });
                by_index.insert(i.clone(), at);
            }
            "TRK" => {
                let (Some(t), Some(&e)) = (t, f.get("i").and_then(|i| by_index.get(i))) else {
                    g.bad += 1;
                    continue;
                };
                g.ents[e].samples.push(Sample {
                    t,
                    o: vec3(f.get("o")),
                    a: vec3(f.get("a")),
                    s: opt(f.get("s")),
                    y: num(&f, "y"),
                    al: f.get("al").and_then(|v| v.parse().ok()),
                    p: opt(f.get("p")),
                    at: vec3(f.get("at")),
                    id: opt(f.get("id")),
                });
                g.ents[e].gone = None;
            }
            "TRKGONE" => {
                match (t, f.get("key").and_then(|k| by_key.get(k))) {
                    (Some(t), Some(&e)) => g.ents[e].gone = Some(t),
                    _ => g.bad += 1,
                }
                if let Some(i) = f.get("i") {
                    by_index.remove(i);
                }
            }
            "TRKSAMPLE" => {
                if ready.is_none() {
                    ready = t;
                }
            }
            "TRKSTOP" => stop = t,
            _ => {}
        }
    }
    if !g.offset.is_finite() {
        g.offset = 0.0;
    }
    g.period = 1.0 / hz;
    let start = start.unwrap_or(0.0);
    g.start = start + g.offset;
    g.ready = ready.unwrap_or(start + g.period) + g.offset;
    g.stop = stop.or(last_t).unwrap_or(start) + g.offset;
    let off = g.offset;
    for e in &mut g.ents {
        for s in &mut e.samples {
            s.t += off;
        }
        if let Some(gone) = &mut e.gone {
            *gone += off;
        }
    }
    g
}

/// What an expected-difference rule names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// `class:PATTERN`
    Class(String),
    /// `name:PATTERN` (the name without `_hlampcue`)
    Name(String),
}

/// One rule of `expected.txt`: a kind of difference that is meant to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expected {
    /// Every part must match (HM-270: `class:X name:Y` names both).
    pub what: Vec<What>,
    /// The fields it covers; empty means all.
    pub fields: Vec<Field>,
    pub reason: String,
    /// Its line in the file (from 1).
    pub line: usize,
}

/// `*` matches any run of characters; everything else itself.
pub fn glob(pat: &str, s: &str) -> bool {
    let parts: Vec<&str> = pat.split('*').collect();
    if parts.len() == 1 {
        return pat == s;
    }
    let mut rest = s;
    let first = parts[0];
    let Some(r) = rest.strip_prefix(first) else {
        return false;
    };
    rest = r;
    let last = parts[parts.len() - 1];
    for p in &parts[1..parts.len() - 1] {
        match rest.find(p) {
            Some(i) => rest = &rest[i + p.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

impl Expected {
    pub fn covers(&self, class: &str, name: &str, field: Field) -> bool {
        let who = self.what.iter().all(|w| match w {
            What::Class(p) => glob(p, class),
            What::Name(p) => glob(p, name),
        });
        who && (self.fields.is_empty() || self.fields.contains(&field))
    }

    pub fn describe(&self) -> String {
        let what = self
            .what
            .iter()
            .map(|w| match w {
                What::Class(p) => format!("class:{p}"),
                What::Name(p) => format!("name:{p}"),
            })
            .collect::<Vec<_>>()
            .join(" ");
        let fields = if self.fields.is_empty() {
            "*".to_string()
        } else {
            self.fields
                .iter()
                .map(|f| f.name())
                .collect::<Vec<_>>()
                .join(",")
        };
        format!("{EXPECTED_FILE} line {}: {what} | {fields}", self.line)
    }
}

/// Reads the rules: `WHAT | FIELDS | REASON` per line, WHAT `class:PAT` or
/// `name:PAT` (`*` any run of characters), FIELDS `*` or a comma list of
/// [`Field`] names. A broken line is an error naming it, never skipped.
pub fn parse_expected(text: &str) -> Result<Vec<Expected>, String> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = i + 1;
        let f: Vec<&str> = line.split('|').map(str::trim).collect();
        if f.len() != 3 {
            return Err(format!(
                "{EXPECTED_FILE} line {at}: expected WHAT | FIELDS | REASON, found {} field(s)",
                f.len()
            ));
        }
        let mut what = Vec::new();
        for part in f[0].split_whitespace() {
            let w = if let Some(p) = part.strip_prefix("class:") {
                What::Class(p.to_string())
            } else if let Some(p) = part.strip_prefix("name:") {
                What::Name(p.to_string())
            } else {
                return Err(format!(
                    "{EXPECTED_FILE} line {at}: WHAT must be class:PATTERN, name:PATTERN or both, not {}",
                    f[0]
                ));
            };
            if matches!(&w, What::Class(p) | What::Name(p) if p.is_empty() || p == "*") {
                return Err(format!(
                    "{EXPECTED_FILE} line {at}: a pattern that covers everything hides everything"
                ));
            }
            what.push(w);
        }
        if what.is_empty() {
            return Err(format!("{EXPECTED_FILE} line {at}: WHAT is empty"));
        }
        let fields = if f[1] == "*" {
            Vec::new()
        } else {
            let mut v = Vec::new();
            for n in f[1].split(',').map(str::trim) {
                match Field::from_name(n) {
                    Some(x) => v.push(x),
                    None => return Err(format!("{EXPECTED_FILE} line {at}: unknown field {n}")),
                }
            }
            v
        };
        if f[2].is_empty() {
            return Err(format!("{EXPECTED_FILE} line {at}: REASON is empty"));
        }
        out.push(Expected {
            what,
            fields,
            reason: f[2].to_string(),
            line: at,
        });
    }
    Ok(out)
}

/// The rules next to the route at `route_path`; none when there's no file.
pub fn load_expected_for(route_path: &Path) -> Result<Vec<Expected>, String> {
    let file = route_path.with_file_name(EXPECTED_FILE);
    if !file.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&file)
        .map_err(|e| format!("could not read {}: {e}", file.display()))?;
    parse_expected(&text)
}

/// Settings for [`compare`].
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Seconds the client's game plays a shared entity behind the host's.
    pub client_delay: f64,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            client_delay: DELAY_MS / 1000.0,
        }
    }
}

/// One difference: an entity's field differing for a while.
#[derive(Clone, Debug, PartialEq)]
pub struct Difference {
    pub class: String,
    pub name: String,
    pub host_key: Option<String>,
    pub client_key: Option<String>,
    pub field: Field,
    /// Both values at the worst moment.
    pub host: String,
    pub client: String,
    /// Seconds into the step (from the host's recording start).
    pub from: f64,
    pub to: f64,
    /// How long it differed in all, and in how many spans.
    pub secs: f64,
    pub spans: usize,
}

impl Difference {
    pub fn line(&self) -> String {
        format!(
            "track {}: {} {} [host {} | client {}]: host {}, client {}; for {:.1} s between {:.1} s and {:.1} s ({} span{})",
            self.field.name(),
            self.class,
            self.name,
            self.host_key.as_deref().unwrap_or("-"),
            self.client_key.as_deref().unwrap_or("-"),
            self.host,
            self.client,
            self.secs,
            self.from,
            self.to,
            self.spans,
            if self.spans == 1 { "" } else { "s" },
        )
    }
}

/// What a compare found.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Differences no rule covers, in time order.
    pub found: Vec<Difference>,
    /// Per rule (same order as the rules given): the differences it
    /// covered.
    pub covered: Vec<Vec<Difference>>,
    pub host_ents: usize,
    pub client_ents: usize,
    pub matched: usize,
    pub host_offset: f64,
    pub client_offset: f64,
    /// The compared span, seconds into the step.
    pub window: (f64, f64),
    pub bad_lines: usize,
}

impl Report {
    /// One line per difference no rule covers, for `known.txt` labelling.
    pub fn differences(&self) -> Vec<String> {
        self.found.iter().map(Difference::line).collect()
    }

    /// The summary, then each rule with what it covered, so a run shows
    /// what it didn't compare.
    pub fn summary(&self, rules: &[Expected]) -> Vec<String> {
        let mut out = vec![format!(
            "track compare: {} entities in the host's game, {} in the client's, {} matched; compared {:.1} s to {:.1} s; clocks: host's game time + {:.2} s, client's + {:.2} s; {} difference(s), {} expected; {} unreadable line(s)",
            self.host_ents,
            self.client_ents,
            self.matched,
            self.window.0,
            self.window.1,
            self.host_offset,
            self.client_offset,
            self.found.len(),
            self.covered.iter().map(Vec::len).sum::<usize>(),
            self.bad_lines,
        )];
        for (r, c) in rules.iter().zip(&self.covered) {
            let mut ents: Vec<(&Option<String>, &Option<String>)> =
                c.iter().map(|d| (&d.host_key, &d.client_key)).collect();
            ents.sort();
            ents.dedup();
            out.push(format!(
                "expected: {}: covered {} difference(s) on {} entit{}: {}",
                r.describe(),
                c.len(),
                ents.len(),
                if ents.len() == 1 { "y" } else { "ies" },
                r.reason
            ));
        }
        out
    }
}

fn wrap(a: f64) -> f64 {
    let mut x = (a + 180.0).rem_euclid(360.0) - 180.0;
    if x == -180.0 {
        x = 180.0;
    }
    x
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn ang_dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| wrap(a[i] - b[i]).abs()).fold(0.0, f64::max)
}

fn cyc_dist(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(1.0);
    d.min(1.0 - d)
}

fn v3(v: [f64; 3]) -> String {
    format!("({:.0},{:.0},{:.0})", v[0], v[1], v[2])
}

/// Pairs host and client entities. Returns (host index, client index).
fn match_ents(h: &Game, c: &Game) -> Vec<(usize, usize)> {
    type Group = (Vec<usize>, Vec<usize>);
    let mut groups: BTreeMap<(&str, &str, bool), Group> = BTreeMap::new();
    for (i, e) in h.ents.iter().enumerate() {
        groups
            .entry((&e.class, &e.name, e.w0))
            .or_default()
            .0
            .push(i);
    }
    for (i, e) in c.ents.iter().enumerate() {
        groups
            .entry((&e.class, &e.name, e.w0))
            .or_default()
            .1
            .push(i);
    }
    let mut out = Vec::new();
    for (hs, cs) in groups.values() {
        let mut hu = vec![false; hs.len()];
        let mut cu = vec![false; cs.len()];
        let mut near = Vec::new();
        // HM-270: what hangs on a parent is left to [`match_children`],
        // which pairs it under its matched parent, not by place or walk
        // order (two citizens sitting side by side wear their clothes
        // within 16 units of each other's).
        let free = |e: &Ent| e.samples.first().is_none_or(|s| s.p.is_none());
        for (a, &hi) in hs.iter().enumerate() {
            for (b, &ci) in cs.iter().enumerate() {
                if !free(&h.ents[hi]) || !free(&c.ents[ci]) {
                    continue;
                }
                if let (Some(p), Some(q)) = (h.ents[hi].bo, c.ents[ci].bo) {
                    let d = dist(p, q);
                    if d <= MATCH_DIST {
                        near.push((d, a, b));
                    }
                }
            }
        }
        near.sort_by(|x, y| x.0.total_cmp(&y.0).then((x.1, x.2).cmp(&(y.1, y.2))));
        for (_, a, b) in near {
            if !hu[a] && !cu[b] {
                hu[a] = true;
                cu[b] = true;
                out.push((hs[a], cs[b]));
            }
        }
        let mut hr: Vec<usize> = (0..hs.len())
            .filter(|&a| !hu[a] && free(&h.ents[hs[a]]))
            .collect();
        let mut cr: Vec<usize> = (0..cs.len())
            .filter(|&b| !cu[b] && free(&c.ents[cs[b]]))
            .collect();
        hr.sort_by_key(|&a| h.ents[hs[a]].k);
        cr.sort_by_key(|&b| c.ents[cs[b]].k);
        for (a, b) in hr.into_iter().zip(cr) {
            out.push((hs[a], cs[b]));
        }
    }
    out
}

/// HM-270: pairs what is still unmatched and hung on a parent at first
/// sight under its matched parent (through [`stand_ins`]): same class,
/// the same name first, then named in one game and unnamed in the other,
/// each in the order each game saw them. The clothes a client dresses a
/// citizen's puppet in (`hlamp_npcs.lua`, HM-97) are the addon's own
/// unnamed `prop_dynamic`s on the puppet, the host's citizen's are named
/// (`shoes_standard`, `lower_standard`, ...) or unnamed; by walk order alone
/// every citizen's clothes would pair with another citizen's.
fn match_children(h: &Game, c: &Game, pairs: &mut Vec<(usize, usize)>) {
    let mut hu = vec![false; h.ents.len()];
    let mut cu = vec![false; c.ents.len()];
    let mut key_map: HashMap<&str, &str> = HashMap::new();
    for &(a, b) in pairs.iter() {
        hu[a] = true;
        cu[b] = true;
        key_map.insert(h.ents[a].key.as_str(), c.ents[b].key.as_str());
    }
    let parent = |e: &Ent| e.samples.first().and_then(|s| s.p.clone());
    type Group = (Vec<usize>, Vec<usize>);
    let mut groups: BTreeMap<(String, String), Group> = BTreeMap::new();
    for (i, e) in h.ents.iter().enumerate() {
        if hu[i] {
            continue;
        }
        let Some(p) = parent(e) else { continue };
        let Some(cp) = key_map.get(p.as_str()) else {
            continue;
        };
        groups
            .entry((e.class.clone(), cp.to_string()))
            .or_default()
            .0
            .push(i);
    }
    for (i, e) in c.ents.iter().enumerate() {
        if cu[i] {
            continue;
        }
        let Some(p) = parent(e) else { continue };
        if let Some(g) = groups.get_mut(&(e.class.clone(), p)) {
            g.1.push(i);
        }
    }
    let seen = |g: &Game, i: usize| g.ents[i].first().unwrap_or(0.0);
    for (hs, cs) in groups.values() {
        let mut hs: Vec<usize> = hs.clone();
        let mut cs: Vec<usize> = cs.clone();
        hs.sort_by(|&x, &y| seen(h, x).total_cmp(&seen(h, y)).then(x.cmp(&y)));
        cs.sort_by(|&x, &y| seen(c, x).total_cmp(&seen(c, y)).then(x.cmp(&y)));
        let mut hu = vec![false; hs.len()];
        let mut cu = vec![false; cs.len()];
        // The same name first, then named on one side and unnamed on the
        // other; each in the order each game saw them.
        let same = |a: &str, b: &str| a == b;
        let one_unnamed = |a: &str, b: &str| a != b && (a == "_" || b == "_");
        for ok in [&same as &dyn Fn(&str, &str) -> bool, &one_unnamed] {
            for (x, &a) in hs.iter().enumerate() {
                if hu[x] {
                    continue;
                }
                if let Some(y) =
                    (0..cs.len()).find(|&y| !cu[y] && ok(&h.ents[a].name, &c.ents[cs[y]].name))
                {
                    hu[x] = true;
                    cu[y] = true;
                    pairs.push((a, cs[y]));
                }
            }
        }
    }
}

/// HM-270: what hung on a parent and [`match_children`] couldn't pair (a
/// parent in one game only, or none in the other) is paired as anything
/// else is: by class, name and first walk, in the order each game saw it.
fn match_leftovers(h: &Game, c: &Game, pairs: &mut Vec<(usize, usize)>) {
    let mut hu = vec![false; h.ents.len()];
    let mut cu = vec![false; c.ents.len()];
    for &(a, b) in pairs.iter() {
        hu[a] = true;
        cu[b] = true;
    }
    type Group = (Vec<usize>, Vec<usize>);
    let mut groups: BTreeMap<(&str, &str, bool), Group> = BTreeMap::new();
    for (i, e) in h.ents.iter().enumerate().filter(|(i, _)| !hu[*i]) {
        groups
            .entry((&e.class, &e.name, e.w0))
            .or_default()
            .0
            .push(i);
    }
    for (i, e) in c.ents.iter().enumerate().filter(|(i, _)| !cu[*i]) {
        if let Some(g) = groups.get_mut(&(e.class.as_str(), e.name.as_str(), e.w0)) {
            g.1.push(i);
        }
    }
    for (hs, cs) in groups.into_values() {
        let (mut hs, mut cs) = (hs, cs);
        hs.sort_by_key(|&a| h.ents[a].k);
        cs.sort_by_key(|&b| c.ents[b].k);
        pairs.extend(hs.into_iter().zip(cs));
    }
}

/// The moments one field differed: (time, host value, client value, how
/// far apart).
type Fails = Vec<(f64, String, String, f64)>;

/// Turns failing moments into a difference, keeping only spans of at
/// least [`MIN_SPAN`]; `None` when none is that long.
fn spans_of(fails: &Fails, zero: f64) -> Option<(f64, f64, f64, usize, String, String)> {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for (i, f) in fails.iter().enumerate() {
        match spans.last_mut() {
            Some((_, end)) if f.0 - fails[*end].0 <= GRID * 1.5 => *end = i,
            _ => spans.push((i, i)),
        }
    }
    let kept: Vec<(usize, usize)> = spans
        .into_iter()
        .filter(|&(a, b)| fails[b].0 - fails[a].0 + GRID >= MIN_SPAN - 1e-9)
        .collect();
    if kept.is_empty() {
        return None;
    }
    let secs: f64 = kept
        .iter()
        .map(|&(a, b)| fails[b].0 - fails[a].0 + GRID)
        .sum();
    let worst = kept
        .iter()
        .flat_map(|&(a, b)| a..=b)
        .max_by(|&x, &y| fails[x].3.total_cmp(&fails[y].3).then(y.cmp(&x)))?;
    Some((
        fails[kept[0].0].0 - zero,
        fails[kept[kept.len() - 1].1].0 - zero,
        secs,
        kept.len(),
        fails[worst].1.clone(),
        fails[worst].2.clone(),
    ))
}

/// The client's puppet of a shared actor: `hlamp_pup_<id>` (HM-52, HM-120).
pub const PUPPET_PREFIX: &str = "hlamp_pup_";

/// The client's ragdoll of a shared enemy that died in the host's game:
/// `hlamp_rag_<id>`, made from its puppet (`hlamp_npcs.lua`).
pub const RAGDOLL_PREFIX: &str = "hlamp_rag_";

/// HM-270: the client's game as a player sees it. The client hides its copy
/// of each shared actor (alpha 0) and draws a puppet (`hlamp_pup_<id>`, a
/// `prop_dynamic` at the host's actor's place and pose) instead, so:
///
/// - while the puppet exists, the copy's track is the puppet's (its place,
///   angles, attachment, sequence, cycle and alpha), still under the copy's
///   class, name and key, so it matches the host's actor; before the puppet
///   is made and after it goes, the copy's own track counts (a copy hidden
///   with no puppet still shows as hidden);
/// - anything parented to the puppet counts as parented to the copy;
/// - the client's ragdoll of an enemy the host's game killed
///   (`hlamp_rag_<id>`) takes the copy's name, so it matches the ragdoll
///   the host's game made of that enemy.
///
/// The puppets themselves stay in the game (one only the client has,
/// `expected.txt`'s first rule).
pub fn stand_ins(client: &Game) -> Game {
    let mut g = client.clone();
    let id_of = |e: &Ent| e.samples.iter().find_map(|s| s.id.clone());
    let mut copy_by_id: HashMap<String, usize> = HashMap::new();
    for (i, e) in g.ents.iter().enumerate() {
        if e.name.starts_with(PUPPET_PREFIX) || e.name.starts_with(RAGDOLL_PREFIX) {
            continue;
        }
        if let Some(id) = id_of(e) {
            copy_by_id.entry(id).or_insert(i);
        }
    }
    let mut alias: HashMap<String, String> = HashMap::new();
    for p in 0..g.ents.len() {
        let name = g.ents[p].name.clone();
        if let Some(id) = name.strip_prefix(RAGDOLL_PREFIX) {
            if let Some(&c) = copy_by_id.get(id) {
                g.ents[p].name = g.ents[c].name.clone();
            }
            continue;
        }
        let Some(id) = name.strip_prefix(PUPPET_PREFIX) else {
            continue;
        };
        let Some(&c) = copy_by_id.get(id) else {
            continue;
        };
        let pup = g.ents[p].clone();
        let Some(from) = pup.first() else { continue };
        let until = pup.gone.unwrap_or(f64::INFINITY);
        alias.insert(pup.key.clone(), g.ents[c].key.clone());
        let copy = &mut g.ents[c];
        let cid = id_of(copy);
        let resume = pup
            .gone
            .and_then(|t| copy.at(t).cloned().map(|s| Sample { t, ..s }));
        let mut samples: Vec<Sample> = copy
            .samples
            .iter()
            .filter(|s| s.t < from || s.t >= until)
            .cloned()
            .collect();
        samples.extend(pup.samples.iter().map(|s| Sample {
            id: cid.clone(),
            ..s.clone()
        }));
        samples.extend(resume);
        samples.sort_by(|a, b| a.t.total_cmp(&b.t));
        copy.samples = samples;
        copy.puppet = true;
    }
    if !alias.is_empty() {
        for e in &mut g.ents {
            for s in &mut e.samples {
                if let Some(k) = s.p.as_ref().and_then(|p| alias.get(p)) {
                    s.p = Some(k.clone());
                }
            }
        }
    }
    g
}

/// How near (units, at first sight) a client's `hlamp_rag_<id>` whose
/// enemy this recording never saw must be to a ragdoll the host's game
/// made, to be that one: a body lies within a few units of the same
/// enemy's in the other game, and two bodies seldom lie this close.
pub const RAGDOLL_MATCH_DIST: f64 = 64.0;

/// HM-270: a client's ragdoll still named `hlamp_rag_<id>` after
/// [`stand_ins`] (its enemy died in an earlier step, so this recording has
/// no copy to name it by) takes the name of the nearest ragdoll the host's
/// game made (not a map one), if within [`RAGDOLL_MATCH_DIST`] at first
/// sight and no other client ragdoll is nearer to it.
fn name_ragdolls(host: &Game, client: &mut Game) {
    let hosts: Vec<&Ent> = host
        .ents
        .iter()
        .filter(|e| e.class == "prop_ragdoll" && !e.w0)
        .collect();
    let mut near = Vec::new();
    for (ci, c) in client.ents.iter().enumerate() {
        if c.class != "prop_ragdoll" || !c.name.starts_with(RAGDOLL_PREFIX) {
            continue;
        }
        for (hi, h) in hosts.iter().enumerate() {
            if let (Some(p), Some(q)) = (h.bo, c.bo) {
                let d = dist(p, q);
                if d <= RAGDOLL_MATCH_DIST {
                    near.push((d, hi, ci));
                }
            }
        }
    }
    near.sort_by(|x, y| x.0.total_cmp(&y.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    let mut hu = vec![false; hosts.len()];
    let mut cu = vec![false; client.ents.len()];
    for (_, hi, ci) in near {
        if !hu[hi] && !cu[ci] {
            hu[hi] = true;
            cu[ci] = true;
            client.ents[ci].name = hosts[hi].name.clone();
        }
    }
}

/// Compares both games' recordings of a step. `rules` say what is meant
/// to differ; a difference one covers goes to that rule's count, not to
/// [`Report::found`]. The client's game is seen through its stand-ins
/// ([`stand_ins`]).
pub fn compare(host: &Game, client: &Game, rules: &[Expected], opts: &Options) -> Report {
    let mut client = stand_ins(client);
    name_ragdolls(host, &mut client);
    let client = &client;
    let zero = host.start;
    let mut pairs = match_ents(host, client);
    match_children(host, client, &mut pairs);
    match_leftovers(host, client, &mut pairs);
    let mut rep = Report {
        covered: vec![Vec::new(); rules.len()],
        host_ents: host.ents.len(),
        client_ents: client.ents.len(),
        matched: pairs.len(),
        host_offset: host.offset,
        client_offset: client.offset,
        window: (
            host.ready.max(client.ready) - zero,
            host.stop.min(client.stop) - zero,
        ),
        bad_lines: host.bad + client.bad,
        ..Report::default()
    };
    let hp = host.period;
    let cp = client.period;
    let mut all = Vec::new();

    // Entities in one game only.
    let mut hm = vec![false; host.ents.len()];
    let mut cm = vec![false; client.ents.len()];
    for &(a, b) in &pairs {
        hm[a] = true;
        cm[b] = true;
    }
    let lo = host.ready.max(client.ready);
    let hi = host.stop.min(client.stop);
    for (game, used, is_host) in [(host, &hm, true), (client, &cm, false)] {
        for (e, _) in game.ents.iter().zip(used).filter(|(_, u)| !**u) {
            let Some(first) = e.first() else { continue };
            let from = first.max(lo);
            let to = e.gone.unwrap_or(game.stop).min(hi);
            if to < from {
                continue;
            }
            let (hv, cv) = if is_host {
                ("present", "absent")
            } else {
                ("absent", "present")
            };
            all.push(Difference {
                class: e.class.clone(),
                name: e.name.clone(),
                host_key: is_host.then(|| e.key.clone()),
                client_key: (!is_host).then(|| e.key.clone()),
                field: Field::Exists,
                host: hv.into(),
                client: cv.into(),
                from: from - zero,
                to: to - zero,
                secs: to - from,
                spans: 1,
            });
        }
    }

    // Host key -> client key, for parents.
    let key_map: HashMap<&str, &str> = pairs
        .iter()
        .map(|&(a, b)| (host.ents[a].key.as_str(), client.ents[b].key.as_str()))
        .collect();
    let slacks = [0.0, -SLACK, SLACK];

    for &(a, b) in &pairs {
        let h = &host.ents[a];
        let c = &client.ents[b];
        let shift = if h.shared() { opts.client_delay } else { 0.0 };
        // HM-270: a puppet plays named sequences; an actor whose graph
        // plays what it shows reads one sequence at cycle 0 throughout, so
        // only where it is (place, attachment, angles) can be compared.
        let animation = !(c.puppet && h.reads_no_animation());
        let lo = host.ready.max(client.ready - shift);
        let hi = host.stop.min(client.stop - shift);
        let mut fails: BTreeMap<Field, Fails> = BTreeMap::new();
        let mut fail = |f: Field, t: f64, hv: String, cv: String, m: f64| {
            fails.entry(f).or_default().push((t, hv, cv, m));
        };
        let steps = ((hi - lo) / GRID).floor();
        let steps = if steps.is_finite() && steps >= 0.0 {
            steps as usize
        } else {
            0
        };
        for n in 0..=steps {
            let t = lo + n as f64 * GRID;
            if t > hi + 1e-9 {
                break;
            }
            let ct = t + shift;
            let he = h.exists(t);
            let ce = c.exists(ct);
            let he_any = slacks.iter().any(|d| h.exists(t + d));
            let ce_any = slacks.iter().any(|d| c.exists(ct + d));
            let word = |x: bool| if x { "present" } else { "absent" }.to_string();
            if (he && !ce_any) || (ce && !he_any) {
                fail(Field::Exists, t, word(he), word(ce), 0.0);
            }
            if !(he && ce) {
                continue;
            }
            let hv = h.visible(t);
            let cv = c.visible(ct);
            let vis = |x: bool| if x { "visible" } else { "hidden (alpha 0)" }.to_string();
            if slacks.iter().all(|d| c.visible(ct + d) != hv) {
                fail(Field::Visible, t, vis(hv), vis(cv), 0.0);
            }
            if !(hv && cv) {
                continue;
            }
            let (Some(hs), Some(cs)) = (h.at(t), c.at(ct)) else {
                continue;
            };
            if let (Some(x), Some(_)) = (hs.al, cs.al) {
                if slacks
                    .iter()
                    .all(|d| c.at(ct + d).and_then(|s| s.al) != Some(x))
                {
                    let y = cs.al.unwrap_or(0);
                    fail(
                        Field::Alpha,
                        t,
                        x.to_string(),
                        y.to_string(),
                        (x - y).abs() as f64,
                    );
                }
            }
            if let Some(ho) = h.origin(t, hp) {
                let best = slacks
                    .iter()
                    .filter_map(|d| c.origin(ct + d, cp).map(|co| (dist(ho, co), co)))
                    .min_by(|x, y| x.0.total_cmp(&y.0));
                if let Some((d, co)) = best {
                    if d > POS_TOL {
                        fail(
                            Field::Place,
                            t,
                            v3(ho),
                            format!("{} ({d:.0} apart)", v3(co)),
                            d,
                        );
                    }
                }
            }
            if let Some(ha) = h.attach(t, hp) {
                let best = slacks
                    .iter()
                    .filter_map(|d| c.attach(ct + d, cp).map(|ca| (dist(ha, ca), ca)))
                    .min_by(|x, y| x.0.total_cmp(&y.0));
                if let Some((d, ca)) = best {
                    if d > POS_TOL {
                        fail(
                            Field::Attachment,
                            t,
                            v3(ha),
                            format!("{} ({d:.0} apart)", v3(ca)),
                            d,
                        );
                    }
                }
            }
            if let Some(ha) = h.angles(t, hp) {
                let best = slacks
                    .iter()
                    .filter_map(|d| c.angles(ct + d, cp).map(|ca| (ang_dist(ha, ca), ca)))
                    .min_by(|x, y| x.0.total_cmp(&y.0));
                if let Some((d, ca)) = best {
                    if d > ANG_TOL {
                        fail(
                            Field::Angles,
                            t,
                            v3(ha),
                            format!("{} ({d:.0} degrees apart)", v3(ca)),
                            d,
                        );
                    }
                }
            }
            let want =
                hs.p.as_deref()
                    .map(|p| key_map.get(p).copied().unwrap_or(p));
            if slacks
                .iter()
                .all(|d| c.at(ct + d).and_then(|s| s.p.as_deref()) != want)
            {
                let show = |p: Option<&str>| p.unwrap_or("none").to_string();
                fail(
                    Field::Parent,
                    t,
                    show(hs.p.as_deref()),
                    show(cs.p.as_deref()),
                    0.0,
                );
            }
            if !animation {
                continue;
            }
            if hs.s.is_some()
                && cs.s.is_some()
                && slacks
                    .iter()
                    .all(|d| c.at(ct + d).and_then(|s| s.s.as_ref()) != hs.s.as_ref())
            {
                let show = |s: &Option<String>| format!("seq {}", s.as_deref().unwrap_or("-"));
                fail(Field::Sequence, t, show(&hs.s), show(&cs.s), 0.0);
                continue;
            }
            // Same sequence: is it playing in both, and in step?
            let (Some(hy), Some(cy)) = (h.cycle(t, hp), c.cycle(ct, cp)) else {
                continue;
            };
            let moving = |e: &Ent, t: f64, p: f64, y: f64| {
                let same_seq = e.at(t - STALL_WINDOW).map(|s| &s.s) == e.at(t).map(|s| &s.s);
                same_seq
                    && e.cycle(t - STALL_WINDOW, p)
                        .is_some_and(|y0| cyc_dist(y0, y) > STALL_EPS)
            };
            let hm = moving(h, t, hp, hy);
            let cm = moving(c, ct, cp, cy);
            let past = t - STALL_WINDOW >= lo;
            if past && hm != cm {
                let w = |m: bool| if m { "playing" } else { "stopped" }.to_string();
                fail(Field::Playback, t, w(hm), w(cm), 0.0);
                continue;
            }
            let best = slacks
                .iter()
                .filter_map(|d| c.cycle(ct + d, cp).map(|y| (cyc_dist(hy, y), y)))
                .min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((d, y)) = best {
                if d > CYCLE_TOL {
                    fail(Field::Cycle, t, format!("{hy:.2}"), format!("{y:.2}"), d);
                }
            }
        }
        for (field, f) in fails {
            if let Some((from, to, secs, spans, hv, cv)) = spans_of(&f, zero) {
                all.push(Difference {
                    class: h.class.clone(),
                    name: h.name.clone(),
                    host_key: Some(h.key.clone()),
                    client_key: Some(c.key.clone()),
                    field,
                    host: hv,
                    client: cv,
                    from,
                    to,
                    secs,
                    spans,
                });
            }
        }
    }

    all.sort_by(|x, y| {
        x.from
            .total_cmp(&y.from)
            .then_with(|| x.host_key.cmp(&y.host_key))
            .then_with(|| x.client_key.cmp(&y.client_key))
            .then(x.field.cmp(&y.field))
    });
    for d in all {
        match rules
            .iter()
            .position(|r| r.covers(&d.class, &d.name, d.field))
        {
            Some(r) => rep.covered[r].push(d),
            None => rep.found.push(d),
        }
    }
    rep
}

/// HM-263: one recording in one game's lines: from a `TRKSTART` to the
/// next (a chapter step restarts the recorder in the new map after a level
/// change or a load).
#[derive(Clone, Debug, Default)]
pub struct Recording {
    /// The map its `TRKSTART` named.
    pub map: String,
    pub lines: Vec<(f64, String)>,
    /// Whether its `TRKSTOP` came (a level change ends one without it).
    pub stopped: bool,
}

/// HM-263: splits one game's lines for a step into its recordings. Lines
/// before the first `TRKSTART` (a recording from before the step) are left
/// out.
pub fn recordings<S: AsRef<str>>(lines: &[(f64, S)]) -> Vec<Recording> {
    let mut out: Vec<Recording> = Vec::new();
    for (t, line) in lines {
        let line = line.as_ref();
        let toks: Vec<&str> = line.split_whitespace().collect();
        let tag = toks.iter().position(|t| TAGS.contains(t));
        if let Some(p) = tag {
            if toks[p] == "TRKSTART" {
                let map = toks[p + 1..]
                    .iter()
                    .find_map(|t| t.strip_prefix("map="))
                    .unwrap_or("-")
                    .to_string();
                out.push(Recording {
                    map,
                    ..Recording::default()
                });
            }
        }
        let Some(r) = out.last_mut() else { continue };
        if tag.is_some_and(|p| toks[p] == "TRKSTOP") {
            r.stopped = true;
        }
        r.lines.push((*t, line.to_string()));
    }
    out
}

/// HM-263: what a chapter step's track compare found: one report per map
/// both games recorded, and the recordings one game made that the other
/// didn't (by map, in order).
#[derive(Clone, Debug, Default)]
pub struct StepCompare {
    pub reports: Vec<(String, Report)>,
    pub missing: Vec<String>,
}

impl StepCompare {
    /// Every difference no rule covers, with the map when the step
    /// recorded more than one, then each recording one game lacked.
    pub fn differences(&self) -> Vec<String> {
        let many = self.reports.len() > 1;
        let mut out = Vec::new();
        for (map, r) in &self.reports {
            for d in &r.found {
                if many {
                    out.push(format!("{} (in {map})", d.line()));
                } else {
                    out.push(d.line());
                }
            }
        }
        out.extend(self.missing.iter().cloned());
        out
    }

    /// How many differences the rules covered, in all.
    pub fn expected(&self) -> usize {
        self.reports
            .iter()
            .map(|(_, r)| r.covered.iter().map(Vec::len).sum::<usize>())
            .sum()
    }
}

/// HM-263: compares both games' lines for one chapter step. Each line's
/// time is when the bot received it, on a clock that runs at the games'
/// time scale (seconds since the step began times the scale), so a sped-up
/// run is compared in game seconds; `opts.client_delay` is likewise the
/// client's playback delay in game seconds. A map's recording in one game
/// is paired with the next one of the same map in the other.
pub fn compare_step<S: AsRef<str>>(
    host: &[(f64, S)],
    client: &[(f64, S)],
    rules: &[Expected],
    opts: &Options,
) -> StepCompare {
    let hr = recordings(host);
    let cr = recordings(client);
    let mut used = vec![false; cr.len()];
    let mut out = StepCompare::default();
    for h in &hr {
        let Some(ci) = (0..cr.len()).find(|&i| !used[i] && cr[i].map == h.map) else {
            out.missing.push(format!(
                "track compare: the host's game recorded {} and the client's game didn't",
                h.map
            ));
            continue;
        };
        used[ci] = true;
        let rep = compare(
            &parse_game(&h.lines),
            &parse_game(&cr[ci].lines),
            rules,
            opts,
        );
        out.reports.push((h.map.clone(), rep));
    }
    for (c, _) in cr.iter().zip(&used).filter(|(_, u)| !**u) {
        out.missing.push(format!(
            "track compare: the client's game recorded {} and the host's game didn't",
            c.map
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a made-up entity shows at a time.
    #[derive(Clone, PartialEq)]
    struct St {
        o: [f64; 3],
        s: u32,
        y: f64,
        al: i64,
        shared: bool,
    }

    type Track = Box<dyn Fn(f64) -> Option<St>>;

    /// Lines as the recorder would print them for `ents` (class, name,
    /// track), 5 samples a second for `secs`, game time = wall - `off`.
    fn record(ents: &[(&str, &str, Track)], secs: f64, off: f64, gs: f64) -> Vec<(f64, String)> {
        let mut out = Vec::new();
        let mut push = |t: f64, s: String| out.push((t + off, format!("HLAMP 3 {s}")));
        push(
            0.0,
            format!("TRKSTART t={gs:.2} map=m hz=5.00 label=x role=- frame=1"),
        );
        let mut last: Vec<Option<String>> = vec![None; ents.len()];
        let mut told = vec![false; ents.len()];
        let mut alive = vec![false; ents.len()];
        let n = (secs * 5.0).round() as usize;
        for k in 0..=n {
            let t = k as f64 * 0.2;
            let gt = t + gs;
            for (i, (c, nm, f)) in ents.iter().enumerate() {
                let key = format!("{c}/{nm}/1");
                match f(t) {
                    None => {
                        if alive[i] {
                            push(t, format!("TRKGONE t={gt:.2} i={i} key={key}"));
                            alive[i] = false;
                            last[i] = None;
                        }
                    }
                    Some(st) => {
                        alive[i] = true;
                        let line = format!(
                            "o={:.1},{:.1},{:.1} a=0.0,0.0,0.0 s={} y={:.2} al={} p=- at=- id={}",
                            st.o[0],
                            st.o[1],
                            st.o[2],
                            st.s,
                            st.y,
                            st.al,
                            if st.shared { "7" } else { "-" }
                        );
                        if last[i].as_ref() != Some(&line) {
                            if !told[i] {
                                push(
                                    t,
                                    format!(
                                        "TRKE t={gt:.2} i={i} key={key} c={c} n={nm} w0=1 born={gs:.2} bo={:.1},{:.1},{:.1} pk=-",
                                        st.o[0], st.o[1], st.o[2]
                                    ),
                                );
                                told[i] = true;
                            }
                            push(t, format!("TRK t={gt:.2} i={i} {line}"));
                            last[i] = Some(line);
                        }
                    }
                }
            }
            push(
                t,
                format!("TRKSAMPLE seq={k} t0={gt:.2} t1={gt:.2} n=1 changed=1 frames=1"),
            );
        }
        push(secs, format!("TRKSTOP t={:.2} label=x samples={n} lines=0 bytes=0 frames=0 secs={secs:.2} frame=1 why=asked", secs + gs));
        out
    }

    fn st(o: [f64; 3]) -> St {
        St {
            o,
            s: 0,
            y: 0.0,
            al: 255,
            shared: false,
        }
    }

    fn run(h: &[(&str, &str, Track)], c: &[(&str, &str, Track)], rules: &[Expected]) -> Report {
        let hg = parse_game(&record(h, 6.0, 100.0, 0.0));
        // The client's map loaded 21 s later: its game clock reads 21 s less.
        let cg = parse_game(&record(c, 6.0, 100.0, -21.0));
        compare(&hg, &cg, rules, &Options::default())
    }

    fn train(t: f64) -> Option<St> {
        Some(st([50.0 * t, 0.0, 0.0]))
    }

    #[test]
    fn identical_tracks_pass() {
        let mk = || -> Vec<(&str, &str, Track)> {
            vec![
                ("func_tracktrain", "train", Box::new(train)),
                (
                    "prop_dynamic",
                    "fan",
                    Box::new(|t: f64| {
                        Some(St {
                            y: (t * 0.5).fract(),
                            ..st([10.0, 10.0, 0.0])
                        })
                    }),
                ),
            ]
        };
        let r = run(&mk(), &mk(), &[]);
        assert_eq!(r.matched, 2);
        assert!(r.found.is_empty(), "{:#?}", r.differences());
        assert_eq!(r.bad_lines, 0);
        assert!((r.client_offset - 121.0).abs() < 1e-9);
    }

    #[test]
    fn a_different_path_to_the_same_end_is_caught() {
        let h: Vec<(&str, &str, Track)> = vec![(
            "prop_dynamic",
            "heli",
            Box::new(|t: f64| Some(st([100.0 * t.min(5.0), 0.0, 0.0]))),
        )];
        let c: Vec<(&str, &str, Track)> = vec![(
            "prop_dynamic",
            "heli",
            Box::new(|t: f64| {
                let u = t.min(5.0) / 5.0;
                Some(st([
                    500.0 * u,
                    60.0 * (std::f64::consts::PI * u).sin(),
                    0.0,
                ]))
            }),
        )];
        let r = run(&h, &c, &[]);
        assert_eq!(r.found.len(), 1, "{:#?}", r.differences());
        assert_eq!(r.found[0].field, Field::Place);
        assert!(r.found[0].secs > 3.0);
        assert!(r.differences()[0].contains("prop_dynamic heli"));
    }

    #[test]
    fn a_train_20_units_behind_for_3_s_is_caught() {
        let h: Vec<(&str, &str, Track)> = vec![("func_tracktrain", "train", Box::new(train))];
        let c: Vec<(&str, &str, Track)> = vec![(
            "func_tracktrain",
            "train",
            Box::new(|t: f64| {
                let lag = if (1.0..4.0).contains(&t) { 20.0 } else { 0.0 };
                Some(st([50.0 * t - lag, 0.0, 0.0]))
            }),
        )];
        let r = run(&h, &c, &[]);
        assert_eq!(
            r.found.len(),
            1,
            "{:#?} {:#?}",
            r.differences(),
            r.summary(&[])
        );
        let d = &r.found[0];
        assert_eq!(d.field, Field::Place);
        assert!(d.secs >= 2.5 && d.secs <= 3.5, "{}", d.line());
        assert!(d.from >= 0.8 && d.from <= 1.3, "{}", d.line());
    }

    #[test]
    fn a_sequence_played_in_one_game_only_is_caught() {
        let h: Vec<(&str, &str, Track)> = vec![(
            "npc_strider",
            "strider",
            Box::new(|t: f64| {
                Some(St {
                    s: if (1.0..3.0).contains(&t) { 3 } else { 0 },
                    ..st([0.0; 3])
                })
            }),
        )];
        let c: Vec<(&str, &str, Track)> =
            vec![("npc_strider", "strider", Box::new(|_| Some(st([0.0; 3]))))];
        let r = run(&h, &c, &[]);
        assert_eq!(r.found.len(), 1, "{:#?}", r.differences());
        assert_eq!(r.found[0].field, Field::Sequence);
        assert!(r.found[0].line().contains("host seq 3, client seq 0"));
    }

    #[test]
    fn playback_stopped_in_one_game_is_caught() {
        let h: Vec<(&str, &str, Track)> = vec![(
            "prop_dynamic",
            "gunship",
            Box::new(|t: f64| {
                Some(St {
                    y: (t * 0.3).fract(),
                    ..st([0.0; 3])
                })
            }),
        )];
        let c: Vec<(&str, &str, Track)> = vec![(
            "prop_dynamic",
            "gunship",
            Box::new(|t: f64| {
                Some(St {
                    y: (t.min(2.0) * 0.3).fract(),
                    ..st([0.0; 3])
                })
            }),
        )];
        let r = run(&h, &c, &[]);
        assert!(
            r.found
                .iter()
                .any(|d| d.field == Field::Playback && d.client == "stopped"),
            "{:#?}",
            r.differences()
        );
    }

    #[test]
    fn one_sample_of_jitter_is_not() {
        let h: Vec<(&str, &str, Track)> = vec![("func_tracktrain", "train", Box::new(train))];
        let c: Vec<(&str, &str, Track)> = vec![(
            "func_tracktrain",
            "train",
            Box::new(|t: f64| {
                let j = if (t - 2.0).abs() < 0.01 { 30.0 } else { 0.0 };
                Some(st([50.0 * t, j, 0.0]))
            }),
        )];
        let r = run(&h, &c, &[]);
        assert!(r.found.is_empty(), "{:#?}", r.differences());
    }

    #[test]
    fn hidden_in_one_game_is_caught() {
        let h: Vec<(&str, &str, Track)> = vec![(
            "prop_physics",
            "paper",
            Box::new(|_| Some(st([5.0, 5.0, 5.0]))),
        )];
        let c: Vec<(&str, &str, Track)> = vec![(
            "prop_physics",
            "paper",
            Box::new(|t: f64| {
                Some(St {
                    al: if t >= 1.0 { 0 } else { 255 },
                    ..st([5.0, 5.0, 5.0])
                })
            }),
        )];
        let r = run(&h, &c, &[]);
        assert_eq!(r.found.len(), 1, "{:#?}", r.differences());
        assert_eq!(r.found[0].field, Field::Visible);
        assert_eq!(r.found[0].client, "hidden (alpha 0)");
    }

    /// HM-270: the client's hidden copy (alpha 0) of a shared zombie and
    /// its puppet `hlamp_pup_7`, which goes where `pup` says from `from` s.
    fn puppeted(pup: fn(f64) -> [f64; 3], from: f64) -> Vec<(&'static str, &'static str, Track)> {
        vec![
            (
                "npc_zombie",
                "z",
                Box::new(|_| {
                    Some(St {
                        al: 0,
                        shared: true,
                        ..st([0.0; 3])
                    })
                }),
            ),
            (
                "prop_dynamic",
                "hlamp_pup_7",
                Box::new(move |t: f64| (t >= from).then(|| st(pup(t)))),
            ),
        ]
    }

    fn walker() -> Vec<(&'static str, &'static str, Track)> {
        vec![(
            "npc_zombie",
            "z",
            Box::new(|t: f64| {
                Some(St {
                    shared: true,
                    ..st([20.0 * t, 0.0, 0.0])
                })
            }),
        )]
    }

    #[test]
    fn a_hidden_copy_is_compared_through_its_puppet() {
        let rules = parse_expected("name:hlamp_pup_* | exists | the puppets").unwrap();
        // The puppet walks where the host's zombie walks: nothing differs,
        // though the copy itself is hidden and still.
        let r = run(&walker(), &puppeted(|t| [20.0 * t, 0.0, 0.0], 0.0), &rules);
        assert!(r.found.is_empty(), "{:#?}", r.differences());
        assert_eq!(r.covered[0].len(), 1);
        // The puppet stays behind: the zombie's place differs.
        let r = run(&walker(), &puppeted(|_| [0.0; 3], 0.0), &rules);
        assert_eq!(r.found.len(), 1, "{:#?}", r.differences());
        assert_eq!(r.found[0].field, Field::Place);
        assert!(r.found[0].line().contains("npc_zombie z"));
    }

    #[test]
    fn a_graph_actors_animation_is_not_compared_with_its_puppets() {
        let rules = parse_expected("name:hlamp_pup_* | exists | the puppets").unwrap();
        let playing = |t: f64| -> Option<St> {
            Some(St {
                s: 3,
                y: (t * 0.3).fract(),
                ..st([0.0; 3])
            })
        };
        let copy_and_puppet = || -> Vec<(&'static str, &'static str, Track)> {
            vec![
                (
                    "npc_furniture",
                    "cit",
                    Box::new(|_| {
                        Some(St {
                            al: 0,
                            shared: true,
                            ..st([0.0; 3])
                        })
                    }),
                ),
                ("prop_dynamic", "hlamp_pup_7", Box::new(playing)),
            ]
        };
        // The host's citizen reads one sequence at cycle 0 (its graph plays
        // the scene): only its place is compared.
        let still: Vec<(&str, &str, Track)> = vec![(
            "npc_furniture",
            "cit",
            Box::new(|_| {
                Some(St {
                    shared: true,
                    ..st([0.0; 3])
                })
            }),
        )];
        let r = run(&still, &copy_and_puppet(), &rules);
        assert!(r.found.is_empty(), "{:#?}", r.differences());
        // A host's actor whose cycle moves (a strider, a helicopter) is
        // compared with its puppet's sequence.
        let flying: Vec<(&str, &str, Track)> = vec![(
            "npc_furniture",
            "cit",
            Box::new(|t: f64| {
                Some(St {
                    s: 5,
                    y: (t * 0.3).fract(),
                    shared: true,
                    ..st([0.0; 3])
                })
            }),
        )];
        let r = run(&flying, &copy_and_puppet(), &rules);
        assert!(
            r.found.iter().any(|d| d.field == Field::Sequence),
            "{:#?}",
            r.differences()
        );
    }

    #[test]
    fn a_hidden_copy_without_its_puppet_is_caught() {
        let rules = parse_expected("name:hlamp_pup_* | exists | the puppets").unwrap();
        let r = run(&walker(), &puppeted(|t| [20.0 * t, 0.0, 0.0], 3.0), &rules);
        let hidden: Vec<&Difference> = r
            .found
            .iter()
            .filter(|d| d.field == Field::Visible)
            .collect();
        assert_eq!(hidden.len(), 1, "{:#?}", r.differences());
        assert!(hidden[0].to < 3.1, "{}", hidden[0].line());
    }

    /// HM-270: a citizen's named clothes in the host's game and the
    /// unnamed ones its puppet wears in the client's are the same things.
    #[test]
    fn a_puppets_unnamed_clothes_match_the_actors_named_ones() {
        let lines = |l: &[&str]| -> Vec<(f64, String)> {
            let mut out = vec![(
                0.0,
                "HLAMP 3 TRKSTART t=0.00 map=m hz=5.00 label=x role=- frame=1".to_string(),
            )];
            for t in 0..=10 {
                let t = f64::from(t) * 0.2;
                for (i, x) in l.iter().enumerate() {
                    let (c, n, p, al, id) = {
                        let f: Vec<&str> = x.split(' ').collect();
                        (f[0], f[1], f[2], f[3], f[4])
                    };
                    if t == 0.0 {
                        out.push((t, format!("HLAMP 3 TRKE t={t:.2} i={i} key={c}/{n}/1 c={c} n={n} w0=1 born=0 bo=0,0,0 pk={p}")));
                    }
                    out.push((t, format!("HLAMP 3 TRK t={t:.2} i={i} o=0,0,0 a=0,0,0 s=- y=- al={al} p={p} at=- id={id}")));
                }
                out.push((
                    t,
                    format!("HLAMP 3 TRKSAMPLE seq=0 t0={t:.2} t1={t:.2} n=1 changed=1 frames=1"),
                ));
            }
            out.push((2.0, "HLAMP 3 TRKSTOP t=2.00 label=x samples=1 lines=0 bytes=0 frames=0 secs=2 frame=1 why=asked".to_string()));
            out
        };
        let h = parse_game(&lines(&[
            "npc_vr_citizen_male cit - 255 7",
            "prop_dynamic shoes_standard npc_vr_citizen_male/cit/1 255 -",
        ]));
        let c = parse_game(&lines(&[
            "npc_vr_citizen_male cit - 0 7",
            "prop_dynamic hlamp_pup_7 - 255 -",
            "prop_dynamic _ prop_dynamic/hlamp_pup_7/1 255 -",
        ]));
        let rules = parse_expected("name:hlamp_pup_* | exists | the puppets").unwrap();
        let r = compare(&h, &c, &rules, &Options::default());
        assert!(r.found.is_empty(), "{:#?}", r.differences());
        assert_eq!(r.matched, 2);
    }

    #[test]
    fn the_clients_ragdoll_takes_its_enemys_name() {
        let mut g = parse_game(&record(
            &[
                (
                    "npc_zombie",
                    "z",
                    Box::new(|_| {
                        Some(St {
                            shared: true,
                            ..st([0.0; 3])
                        })
                    }),
                ),
                (
                    "prop_ragdoll",
                    "hlamp_rag_7",
                    Box::new(|_| Some(st([0.0; 3]))),
                ),
            ],
            1.0,
            0.0,
            0.0,
        ));
        g = stand_ins(&g);
        assert_eq!(g.ents[1].name, "z");
    }

    #[test]
    fn one_game_only_and_gone_early_are_caught() {
        let h: Vec<(&str, &str, Track)> = vec![
            ("prop_dynamic", "dropship", Box::new(|_| Some(st([0.0; 3])))),
            (
                "prop_physics",
                "crate",
                Box::new(|t: f64| (t < 2.0).then(|| st([1.0; 3]))),
            ),
        ];
        let c: Vec<(&str, &str, Track)> =
            vec![("prop_physics", "crate", Box::new(|_| Some(st([1.0; 3]))))];
        let r = run(&h, &c, &[]);
        let l = r.differences();
        assert_eq!(r.found.len(), 2, "{l:#?}");
        assert!(l
            .iter()
            .any(|d| d.contains("track exists: prop_dynamic dropship")
                && d.contains("host present, client absent")));
        assert!(l
            .iter()
            .any(|d| d.contains("track exists: prop_physics crate")
                && d.contains("host absent, client present")));
    }

    #[test]
    fn a_shared_entity_is_compared_at_the_clients_playback_time() {
        // Fast enough that 0.1 s is 30 units.
        let h: Vec<(&str, &str, Track)> = vec![(
            "prop_physics",
            "drum",
            Box::new(|t: f64| {
                Some(St {
                    shared: true,
                    ..st([300.0 * t, 0.0, 0.0])
                })
            }),
        )];
        let c: Vec<(&str, &str, Track)> = vec![(
            "prop_physics",
            "drum",
            Box::new(|t: f64| {
                Some(St {
                    shared: true,
                    ..st([300.0 * (t - 0.1).max(0.0), 0.0, 0.0])
                })
            }),
        )];
        let r = run(&h, &c, &[]);
        assert!(r.found.is_empty(), "{:#?}", r.differences());
        // The same lag on something each game runs alone is a difference.
        let h: Vec<(&str, &str, Track)> = vec![(
            "prop_physics",
            "drum",
            Box::new(|t: f64| Some(st([300.0 * t, 0.0, 0.0]))),
        )];
        let c: Vec<(&str, &str, Track)> = vec![(
            "prop_physics",
            "drum",
            Box::new(|t: f64| Some(st([300.0 * (t - 0.1).max(0.0), 0.0, 0.0]))),
        )];
        assert_eq!(run(&h, &c, &[]).found.len(), 1);
    }

    #[test]
    fn an_expected_rule_covers_what_it_names_and_is_counted() {
        let rules = parse_expected(
            "# comment\n\
             name:hlamp_pup_* | exists | the client's puppets of the host's actors\n\
             class:npc_furniture | visible,alpha | the client hides its own copy\n\
             class:player | * | never seen\n",
        )
        .unwrap();
        let h: Vec<(&str, &str, Track)> = vec![
            ("npc_furniture", "russell", Box::new(|_| Some(st([0.0; 3])))),
            ("prop_dynamic", "heli", Box::new(|_| Some(st([0.0; 3])))),
        ];
        let c: Vec<(&str, &str, Track)> = vec![
            (
                "npc_furniture",
                "russell",
                Box::new(|_| {
                    Some(St {
                        al: 0,
                        ..st([0.0; 3])
                    })
                }),
            ),
            (
                "prop_dynamic",
                "hlamp_pup_12",
                Box::new(|_| Some(st([0.0; 3]))),
            ),
        ];
        let r = run(&h, &c, &rules);
        // The heli only in the host's game is no rule's: still found.
        assert_eq!(r.found.len(), 1, "{:#?}", r.differences());
        assert!(r.found[0].line().contains("heli"));
        assert_eq!(r.covered[0].len(), 1);
        assert_eq!(r.covered[1].len(), 1);
        assert_eq!(r.covered[2].len(), 0);
        let s = r.summary(&rules);
        assert!(s[1].contains(
            "expected.txt line 2: name:hlamp_pup_* | exists: covered 1 difference(s) on 1 entity"
        ));
        assert!(s[2].contains("line 3: class:npc_furniture | visible,alpha: covered 1"));
        assert!(s[3].contains("covered 0 difference(s)"));
    }

    #[test]
    fn broken_rules_are_refused() {
        assert!(parse_expected("class:x | place").is_err());
        assert!(parse_expected("thing:x | * | why").is_err());
        assert!(parse_expected("class:x | speed | why").is_err());
        assert!(parse_expected("class:* | * | why").is_err());
        assert!(parse_expected("class:x | * | ").is_err());
        assert!(parse_expected("class:x name:* | * | why").is_err());
        assert!(parse_expected(" | * | why").is_err());
    }

    /// HM-270: `class:X name:Y` covers only what matches both.
    #[test]
    fn a_rule_can_name_class_and_name() {
        let r = parse_expected("class:prop_dynamic name:*pigeon* | cycle | loops").unwrap();
        assert!(r[0].covers("prop_dynamic", "51_pigeon_a", Field::Cycle));
        assert!(!r[0].covers("npc_furniture", "51_pigeon_a", Field::Cycle));
        assert!(!r[0].covers("prop_dynamic", "heli_01", Field::Cycle));
        assert!(!r[0].covers("prop_dynamic", "51_pigeon_a", Field::Place));
        assert_eq!(
            r[0].describe(),
            "expected.txt line 1: class:prop_dynamic name:*pigeon* | cycle"
        );
    }

    #[test]
    fn globs() {
        assert!(glob("hlamp_pup_*", "hlamp_pup_12"));
        assert!(!glob("hlamp_pup_*", "x_hlamp_pup_12"));
        assert!(glob("*_ragdoll*", "window_ragdoll_1"));
        assert!(glob("a", "a"));
        assert!(!glob("a*b", "ab_"));
    }

    #[test]
    fn the_repo_rules_file_parses() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("routes")
            .join("x.route");
        let rules = load_expected_for(&p).unwrap();
        assert!(!rules.is_empty());
    }

    /// HM-270: no rule may hide the tester's three examples (P-7, "The
    /// examples, caught"): chapter 1's flybys and striders, the opening
    /// train and the floating cardboard.
    #[test]
    fn no_repo_rule_covers_the_examples() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("routes")
            .join("x.route");
        let rules = load_expected_for(&p).unwrap();
        let examples = [
            ("npc_furniture", "205_6575_heli"),
            ("npc_furniture", "strider"),
            ("npc_furniture", "205_6573_687_strider_top_of_building"),
            ("generic_actor", "strider_evac"),
            ("prop_dynamic", "heli_01"),
            ("prop_dynamic", "heli_03"),
            ("prop_dynamic", "dropship_02"),
            ("prop_dynamic", "dropship_03"),
            ("prop_dynamic", "3969_heli_flyby"),
            ("prop_dynamic", "3970_heli_flyby"),
            ("prop_dynamic", "3975_dropship_flyby"),
            ("prop_dynamic", "205_6573_700_vfx_footstep_animated_object"),
            ("func_movelinear", "@traincar_movelinear"),
            ("prop_dynamic", "train_arrival_props"),
            ("prop_dynamic", "traincar_door_prop"),
            ("skybox_reference", "@skybox_reference"),
            ("prop_welded_physics_to_target", "sp_vort_eye_barge25"),
            ("prop_welded_physics_to_target", "sp_vort_eye_hall_b"),
        ];
        for (class, name) in examples {
            for f in Field::ALL {
                if let Some(r) = rules.iter().find(|r| r.covers(class, name, f)) {
                    panic!("{} covers {class} {name} {}", r.describe(), f.name());
                }
            }
        }
    }

    /// HM-263: a step with a level change has a recording per map; each
    /// map is compared with the other game's recording of it, a stale
    /// recording from before the step is left out, and a map one game
    /// didn't record is reported.
    #[test]
    fn a_step_is_compared_map_by_map() {
        let same: Vec<(&str, &str, Track)> =
            vec![("prop_dynamic", "a", Box::new(|_| Some(st([0.0; 3]))))];
        let moved: Vec<(&str, &str, Track)> = vec![(
            "prop_dynamic",
            "a",
            Box::new(|t| Some(st([if t > 1.0 { 40.0 } else { 0.0 }, 0.0, 0.0]))),
        )];
        let in_map = |l: Vec<(f64, String)>, m: &str| -> Vec<(f64, String)> {
            l.into_iter()
                .map(|(t, s)| (t, s.replace("map=m ", &format!("map={m} "))))
                .collect()
        };
        let mut host = vec![(0.0, "HLAMP 3 TRK t=1.00 i=9 o=1,1,1".to_string())];
        host.extend(in_map(record(&same, 4.0, 10.0, 0.0), "one"));
        host.extend(in_map(record(&same, 4.0, 20.0, 50.0), "two"));
        let mut client = in_map(record(&same, 4.0, 10.0, -3.0), "one");
        client.extend(in_map(record(&moved, 4.0, 20.0, 40.0), "two"));
        let rs = recordings(&host);
        assert_eq!(rs.len(), 2);
        assert_eq!(rs[0].map, "one");
        assert!(rs[0].stopped);
        let r = compare_step(&host, &client, &[], &Options::default());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.reports.len(), 2);
        assert!(
            r.reports[0].1.found.is_empty(),
            "{:?}",
            r.reports[0].1.found
        );
        let d = r.differences();
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(
            d[0].starts_with("track place: prop_dynamic a") && d[0].ends_with("(in two)"),
            "{d:?}"
        );

        // The client's game never recorded the second map.
        let client = in_map(record(&same, 4.0, 10.0, -3.0), "one");
        let r = compare_step(&host, &client, &[], &Options::default());
        assert_eq!(
            r.missing,
            vec!["track compare: the host's game recorded two and the client's game didn't"]
        );
        assert_eq!(r.expected(), 0);
    }
}
