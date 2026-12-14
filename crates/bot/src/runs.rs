//! `hlamp-bot runs` (HM-85): a chapter's three runs in one command. The
//! chapter run (`hlamp-bot chapter`) plain, then with `--net bad` under two
//! fixed seeds, each written to a small results file (JSON) and summed up in
//! one line per run and one row for the table in `docs/projects/P-2.md`.
//!
//! The chapter run fills a [`Record`] through [`Sink`] as it goes (the
//! `record` field of [`crate::pair::Options`]), so a results file comes from
//! the run's own data, never from its console text. Nothing personal goes
//! in: [`Private`] takes the home folder, the user name and the PC name out
//! of every string before it is written.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// Where a chapter run writes what it saw.
pub type Sink = Arc<Mutex<Record>>;

/// The file next to the routes that gives each route its two seeds.
pub const SEEDS_FILE: &str = "seeds.txt";

/// The longest failure reason kept in a results file (characters).
pub const FAILURE_CHARS: usize = 2000;

/// One step that differed, with what differed (entity, field, both values).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepDiff {
    pub step: String,
    pub differences: Vec<String>,
    /// HM-215: for each of `differences`, `known (HM-n)` when an entry of
    /// the known-differences list covers it, or `new`.
    pub labels: Vec<String>,
    /// HM-101: the client's game's own moves of props it doesn't own during
    /// the step, with the cause it decided (`WSTIR`), so one failing run
    /// names the path that moved a copy.
    pub client_moves: Vec<String>,
}

/// HM-263: one difference the whole-world track compare found in a step
/// (`crate::tracks`): the entity, the field, both games' values at the
/// worst moment and when (game seconds from the recording's start).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackDiff {
    /// `class name [host KEY | client KEY]`.
    pub entity: String,
    pub field: String,
    pub host: String,
    pub client: String,
    pub from: f64,
    pub to: f64,
    /// How long it differed in all.
    pub secs: f64,
    /// The map the recording was in.
    pub map: String,
    /// `known (HM-n)` or `new` (HM-215).
    pub label: String,
}

/// HM-263: one step's track compare: its summary lines (counts and each
/// expected-difference rule with what it covered), the differences no
/// rule covered, and recordings one game made and the other didn't.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackStep {
    pub step: String,
    pub summary: Vec<String>,
    pub differences: Vec<TrackDiff>,
    pub missing: Vec<String>,
}

/// The repairs the run needed, summed over its steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Repairs {
    /// HM-40's desync repair: differences found, put back, made again, and
    /// things the client's game made by itself that were removed.
    pub found: u64,
    pub repaired: u64,
    pub made_again: u64,
    pub unknown_removed: u64,
    /// HM-41: the client's own changes put back, restored, and its requests.
    pub drift_put_back: u64,
    pub restored: u64,
    pub requests: u64,
    /// What the desync repair put back, by class and name, and how often.
    pub by_name: Vec<(String, u32)>,
}

/// The story cues of the run (HM-51).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cues {
    /// The host's cues the client's game had to play, and how many it did.
    pub needed: usize,
    pub played: usize,
    /// How much later than the host's the latest one took effect (ms).
    pub worst_late_ms: i64,
    /// The cues missed or played late, one line each.
    pub missed: Vec<String>,
}

/// What one run saw: a results file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    /// The route's file name (`elevator.route`), never its full path.
    pub route: String,
    pub maps: Vec<String>,
    /// `plain`, `bad (seed A)` or `bad (seed B)`.
    pub run: String,
    /// The network setting in full (`off`, or `latency=80,...,seed=N`).
    pub net: String,
    pub seed: Option<u64>,
    /// HM-217: the game time scale the run went at (`host_timescale` where
    /// only game time passes): 1 is real time, 4 the chapter run's default.
    /// 0 when not known.
    pub time_scale: f32,
    pub passed: bool,
    /// Why it failed, when it did (shortened to [`FAILURE_CHARS`]).
    pub failure: Option<String>,
    pub steps: usize,
    /// Steps the run got through (all of them unless it stopped early).
    pub steps_done: usize,
    pub differed: Vec<StepDiff>,
    /// HM-119: every entity stuck in the client's game (the repair gave up
    /// on it, or the game could not make it again), as
    /// `step: ERROR line`, at the step it first appeared in. Each is also a
    /// difference of that step, so the run fails.
    pub stuck: Vec<String>,
    /// HM-215: the tickets of the known differences the run saw. A run
    /// whose differences were all known passes as `PASS except known
    /// differences HM-a, HM-b`.
    pub known: Vec<String>,
    /// HM-215: known-differences entries for this route that nothing in the
    /// run matched (their ticket may be done, or the list gone stale).
    pub unseen: Vec<String>,
    pub repairs: Repairs,
    pub cues: Cues,
    /// HM-263: whether the whole-world track compare ran (off with
    /// `--no-tracks`), and each step's, in order.
    pub tracks_on: bool,
    pub tracks: Vec<TrackStep>,
    /// Wall time of the whole run, games started and closed included.
    pub seconds: u64,
    /// HM-214: of `seconds`, starting the games until the host's game
    /// reached its main menu (the addon copied, both games launched),
    /// and closing them afterwards (both quit, the addon removed). These
    /// are what keeping the games open between runs could save.
    pub start_seconds: f64,
    pub close_seconds: f64,
    /// When it finished, UTC (`2026-12-11T23:38:26Z`).
    pub finished: String,
}

/// One of the three runs: plain, or `--net bad` with a seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub seed: Option<u64>,
    /// 0 plain, 1 seed A, 2 seed B.
    pub index: usize,
}

impl Run {
    pub fn label(&self) -> &'static str {
        ["plain", "bad (seed A)", "bad (seed B)"][self.index]
    }

    /// The `--net` setting the chapter run gets, if any.
    pub fn net(&self) -> Option<String> {
        self.seed.map(|s| format!("bad,seed={s}"))
    }

    /// The results file's name for `route` (`elevator.route`):
    /// `elevator-plain.json`, `elevator-bad-seed101.json`.
    pub fn file_name(&self, route: &str) -> String {
        let stem = route.strip_suffix(".route").unwrap_or(route);
        match self.seed {
            None => format!("{stem}-plain.json"),
            Some(s) => format!("{stem}-bad-seed{s}.json"),
        }
    }
}

/// The three runs, in order.
pub fn plan(seeds: (u64, u64)) -> [Run; 3] {
    [
        Run {
            seed: None,
            index: 0,
        },
        Run {
            seed: Some(seeds.0),
            index: 1,
        },
        Run {
            seed: Some(seeds.1),
            index: 2,
        },
    ]
}

/// Reads `A,B` (from `--seeds`).
pub fn parse_seed_pair(text: &str) -> Result<(u64, u64), String> {
    let v: Vec<&str> = text.split(',').map(str::trim).collect();
    match v.as_slice() {
        [a, b] => match (a.parse(), b.parse()) {
            (Ok(a), Ok(b)) if a != b => Ok((a, b)),
            (Ok(_), Ok(_)) => Err("--seeds takes two different seeds".into()),
            _ => Err("--seeds takes two whole numbers, such as 101,102".into()),
        },
        _ => Err("--seeds takes two whole numbers, such as 101,102".into()),
    }
}

/// Reads [`SEEDS_FILE`]: one route per line, `ROUTE SEED_A SEED_B`; `#`
/// starts a comment.
pub fn parse_seeds(text: &str) -> Result<BTreeMap<String, (u64, u64)>, String> {
    let mut out = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let w: Vec<&str> = line.split_whitespace().collect();
        let bad = || format!("{SEEDS_FILE} line {}: expected ROUTE SEED_A SEED_B", i + 1);
        if w.len() != 3 {
            return Err(bad());
        }
        let pair = parse_seed_pair(&format!("{},{}", w[1], w[2]))
            .map_err(|e| format!("{}: {e}", bad()))?;
        if out.insert(w[0].to_string(), pair).is_some() {
            return Err(format!(
                "{SEEDS_FILE} line {}: {} is listed twice",
                i + 1,
                w[0]
            ));
        }
    }
    Ok(out)
}

/// The parts of strings that would identify the tester: the home folder,
/// the user name and the PC name. [`Private::scrub`] replaces them.
#[derive(Clone, Debug, Default)]
pub struct Private {
    /// (text, what replaces it); paths first, whole words after.
    paths: Vec<(String, &'static str)>,
    words: Vec<(String, &'static str)>,
}

impl Private {
    /// From this PC's environment.
    pub fn from_env() -> Private {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        let mut p = Private::default();
        for k in ["USERPROFILE", "HOME"] {
            if let Some(v) = get(k) {
                p = p.path(&v);
            }
        }
        for k in ["USERNAME", "USER"] {
            if let Some(v) = get(k) {
                p = p.word(&v, "<user>");
            }
        }
        if let Some(v) = get("COMPUTERNAME") {
            p = p.word(&v, "<pc>");
        }
        p
    }

    /// A home folder, in both slash styles.
    pub fn path(mut self, home: &str) -> Private {
        let home = home.trim_end_matches(['\\', '/']);
        if home.len() > 3 {
            for v in [
                home.to_string(),
                home.replace('\\', "/"),
                home.replace('/', "\\"),
            ] {
                if !self.paths.iter().any(|(p, _)| p.eq_ignore_ascii_case(&v)) {
                    self.paths.push((v, "<home>"));
                }
            }
        }
        self
    }

    /// A name, replaced where it stands as a word of its own.
    pub fn word(mut self, name: &str, with: &'static str) -> Private {
        if !name.is_empty() && !self.words.iter().any(|(w, _)| w == name) {
            self.words.push((name.to_string(), with));
        }
        self
    }

    pub fn scrub(&self, text: &str) -> String {
        let mut s = text.to_string();
        for (p, with) in &self.paths {
            s = replace_ignore_case(&s, p, with);
        }
        for (w, with) in &self.words {
            s = replace_word(&s, w, with);
        }
        s
    }
}

fn replace_ignore_case(text: &str, what: &str, with: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let needle = what.to_ascii_lowercase();
    let mut out = String::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find(&needle) {
        out.push_str(&text[from..from + i]);
        out.push_str(with);
        from += i + needle.len();
    }
    out.push_str(&text[from..]);
    out
}

fn replace_word(text: &str, word: &str, with: &str) -> String {
    let is_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::new();
    let mut from = 0;
    while let Some(i) = text[from..].find(word) {
        let at = from + i;
        let end = at + word.len();
        let before = text[..at].chars().next_back();
        let after = text[end..].chars().next();
        out.push_str(&text[from..at]);
        if is_word(before) || is_word(after) {
            out.push_str(word);
        } else {
            out.push_str(with);
        }
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

/// `text` shortened to `max` characters, with "..." when it was longer.
pub fn shorten(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((i, _)) => format!("{}...", &text[..i]),
        None => text.to_string(),
    }
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

impl Record {
    /// The results file: JSON, every string scrubbed by `private`.
    pub fn to_json(&self, private: &Private) -> String {
        let s = |t: &str| esc(&private.scrub(t));
        let list = |v: &[String], indent: &str| {
            if v.is_empty() {
                "[]".to_string()
            } else {
                let items: Vec<String> = v.iter().map(|t| format!("{indent}  {}", s(t))).collect();
                format!("[\n{}\n{indent}]", items.join(",\n"))
            }
        };
        let differed = if self.differed.is_empty() {
            "[]".to_string()
        } else {
            let items: Vec<String> = self
                .differed
                .iter()
                .map(|d| {
                    format!(
                        "    {{\n      \"step\": {},\n      \"differences\": {},\n      \"labels\": {},\n      \"client_moves\": {}\n    }}",
                        s(&d.step),
                        list(&d.differences, "      "),
                        list(&d.labels, "      "),
                        list(&d.client_moves, "      ")
                    )
                })
                .collect();
            format!("[\n{}\n  ]", items.join(",\n"))
        };
        let by_name = if self.repairs.by_name.is_empty() {
            "{}".to_string()
        } else {
            let items: Vec<String> = self
                .repairs
                .by_name
                .iter()
                .map(|(k, n)| format!("      {}: {n}", s(k)))
                .collect();
            format!("{{\n{}\n    }}", items.join(",\n"))
        };
        let tracks = if self.tracks.is_empty() {
            "[]".to_string()
        } else {
            let items: Vec<String> = self
                .tracks
                .iter()
                .map(|t| {
                    let diffs = if t.differences.is_empty() {
                        "[]".to_string()
                    } else {
                        let d: Vec<String> = t
                            .differences
                            .iter()
                            .map(|d| {
                                format!(
                                    "        {{ \"entity\": {}, \"field\": {}, \"host\": {}, \"client\": {}, \"from\": {:.1}, \"to\": {:.1}, \"secs\": {:.1}, \"map\": {}, \"label\": {} }}",
                                    s(&d.entity),
                                    s(&d.field),
                                    s(&d.host),
                                    s(&d.client),
                                    d.from,
                                    d.to,
                                    d.secs,
                                    s(&d.map),
                                    s(&d.label)
                                )
                            })
                            .collect();
                        format!("[\n{}\n      ]", d.join(",\n"))
                    };
                    format!(
                        "    {{\n      \"step\": {},\n      \"summary\": {},\n      \"differences\": {diffs},\n      \"missing\": {}\n    }}",
                        s(&t.step),
                        list(&t.summary, "      "),
                        list(&t.missing, "      ")
                    )
                })
                .collect();
            format!("[\n{}\n  ]", items.join(",\n"))
        };
        let r = &self.repairs;
        let c = &self.cues;
        format!(
            "{{\n  \"route\": {},\n  \"maps\": {},\n  \"run\": {},\n  \"net\": {},\n  \"seed\": {},\n  \"time_scale\": {},\n  \"speed\": {},\n  \"result\": {},\n  \"failure\": {},\n  \"steps\": {},\n  \"steps_done\": {},\n  \"steps_differed\": {},\n  \"differed\": {differed},\n  \"stuck\": {},\n  \"known\": {},\n  \"unseen\": {},\n  \"repairs\": {{\n    \"found\": {},\n    \"repaired\": {},\n    \"made_again\": {},\n    \"unknown_removed\": {},\n    \"drift_put_back\": {},\n    \"restored\": {},\n    \"requests\": {},\n    \"by_name\": {by_name}\n  }},\n  \"cues\": {{\n    \"needed\": {},\n    \"played\": {},\n    \"missing\": {},\n    \"worst_late_ms\": {},\n    \"missed\": {}\n  }},\n  \"tracks_on\": {},\n  \"tracks\": {tracks},\n  \"seconds\": {},\n  \"start_seconds\": {:.1},\n  \"close_seconds\": {:.1},\n  \"finished\": {}\n}}\n",
            s(&self.route),
            list(&self.maps, "  "),
            s(&self.run),
            s(&self.net),
            self.seed.map_or("null".to_string(), |v| v.to_string()),
            self.time_scale,
            esc(&self.speed()),
            esc(&self.verdict()),
            self.failure
                .as_deref()
                .map_or("null".to_string(), |f| s(&shorten(f, FAILURE_CHARS))),
            self.steps,
            self.steps_done,
            self.differed.len(),
            list(&self.stuck, "  "),
            list(&self.known, "  "),
            list(&self.unseen, "  "),
            r.found,
            r.repaired,
            r.made_again,
            r.unknown_removed,
            r.drift_put_back,
            r.restored,
            r.requests,
            c.needed,
            c.played,
            c.needed.saturating_sub(c.played),
            c.worst_late_ms,
            list(&c.missed, "    "),
            self.tracks_on,
            self.seconds,
            self.start_seconds,
            self.close_seconds,
            s(&self.finished),
        )
    }

    /// `PASS`, `PASS except known differences HM-a, HM-b` (HM-215: every
    /// difference it saw has an open ticket), or `FAIL`.
    pub fn verdict(&self) -> String {
        if !self.passed {
            "FAIL".to_string()
        } else if self.known.is_empty() {
            "PASS".to_string()
        } else {
            format!("PASS except known differences {}", self.known.join(", "))
        }
    }

    /// HM-217: the time scale in words: `real time`, `4x speed`, or
    /// `speed not known` (0, a run that never set it).
    pub fn speed(&self) -> String {
        if self.time_scale <= 0.0 {
            "speed not known".to_string()
        } else if self.time_scale <= 1.0 {
            "real time".to_string()
        } else {
            format!("{}x speed", self.time_scale)
        }
    }

    /// One line for the end of `hlamp-bot runs`.
    pub fn summary_line(&self, file: &str) -> String {
        let seed = self.seed.map_or(String::new(), |s| format!(" seed {s}"));
        let mut why = String::new();
        if !self.passed && self.differed.is_empty() {
            if let Some(f) = &self.failure {
                why = format!(": {}", shorten(f, 120));
            }
        }
        format!(
            "{} {}{seed}, {}: {}{why} ({}/{} steps, {} differed, {} stuck, {} repaired, {} cue(s) missed, {}s) -> {file}",
            self.route,
            self.run,
            self.speed(),
            self.verdict(),
            self.steps_done,
            self.steps,
            self.differed.len(),
            self.stuck.len(),
            self.repairs.repaired,
            self.cues.needed.saturating_sub(self.cues.played),
            self.seconds,
        )
    }

    /// One cell of the table: `PASS (95s)`, `FAIL: 2 step(s) differed`.
    fn cell(&self) -> String {
        let seed = self.seed.map_or(String::new(), |s| format!(", seed {s}"));
        let what = if self.passed {
            self.verdict()
        } else if !self.differed.is_empty() {
            format!("FAIL: {} step(s) differed", self.differed.len())
        } else if self.steps_done < self.steps {
            format!(
                "FAIL: stopped at step {}/{}",
                self.steps_done + 1,
                self.steps
            )
        } else {
            "FAIL".to_string()
        };
        format!("{what}{seed} ({}s)", self.seconds)
    }
}

/// A row in the shape of the table in `docs/projects/P-2.md`:
/// `| # | Route | Plain | Bad (seed A) | Bad (seed B) | Join/leave/reload |
/// Differences found | Needs a headset |`. The last three are left for the
/// worker to fill, except that differing runs are named under Differences.
pub fn table_row(chapter: &str, runs: &[Record]) -> String {
    let route = runs.first().map_or("", |r| r.route.as_str());
    // HM-217: the time scale after the route (the runs share it; each
    // different one is named).
    let mut speeds: Vec<String> = runs.iter().map(Record::speed).collect();
    speeds.dedup();
    let speed = if speeds.is_empty() {
        String::new()
    } else {
        format!(" at {}", speeds.join(" / "))
    };
    let cell = |i: usize| runs.get(i).map_or(String::new(), Record::cell);
    let differ: Vec<String> = runs
        .iter()
        .filter(|r| !r.differed.is_empty())
        .map(|r| {
            let known = if r.passed { ", all known" } else { "" };
            format!("{}: {} step(s){known}", r.run, r.differed.len())
        })
        .collect();
    format!(
        "| {chapter} | `{route}`{speed} | {} | {} | {} | | {} | |",
        cell(0),
        cell(1),
        cell(2),
        differ.join("; ")
    )
}

/// HM-215: the exit code a chapter run passing with only known differences
/// ends with (`hlamp-bot chapter` and `hlamp-bot runs`): apart from 0 for a
/// clean PASS, 1 for a FAIL (a new difference, or anything else), and 2 for
/// a setup or usage problem.
pub const EXIT_KNOWN: u8 = 3;

/// HM-216: the exit code of a setup or usage problem (the game already
/// running, the addon not copied, the game not starting, a mistyped
/// option), from `hlamp-bot chapter` and `hlamp-bot runs` alike. `runs`
/// stops after the first chapter run that ends with it: the next runs would
/// only hit the same problem.
pub const EXIT_SETUP: u8 = 2;

/// HM-216: the exit code of `hlamp-bot runs` when `stopped` says whether a
/// run ended with [`EXIT_SETUP`]: then [`EXIT_SETUP`], else [`exit_code`].
pub fn final_exit_code(runs: &[Record], stopped: bool) -> u8 {
    if stopped {
        EXIT_SETUP
    } else {
        exit_code(runs)
    }
}

/// HM-215: the exit code of `hlamp-bot runs`: 1 if any run failed, else
/// [`EXIT_KNOWN`] if any passed with only known differences, else 0.
pub fn exit_code(runs: &[Record]) -> u8 {
    if runs.iter().any(|r| !r.passed) {
        1
    } else if runs.iter().any(|r| !r.known.is_empty()) {
        EXIT_KNOWN
    } else {
        0
    }
}

/// HM-214: one line for the end of `hlamp-bot runs`: what starting and
/// closing the games cost across its runs, and so what keeping both games
/// open between them could save at most (every run but the first starting
/// them, every run but the last closing them; loading the route's first
/// map again isn't saved, so it isn't counted).
pub fn games_line(runs: &[Record]) -> String {
    let all: u64 = runs.iter().map(|r| r.seconds).sum();
    let starts: Vec<String> = runs
        .iter()
        .map(|r| format!("{:.0}", r.start_seconds))
        .collect();
    let closes: Vec<String> = runs
        .iter()
        .map(|r| format!("{:.0}", r.close_seconds))
        .collect();
    let n = runs.len();
    // fold from 0.0: an empty f64 sum is -0.0, which prints as "-0".
    let saved: f64 = runs
        .iter()
        .skip(1)
        .map(|r| r.start_seconds)
        .fold(0.0, |a, b| a + b)
        + runs
            .iter()
            .take(n.saturating_sub(1))
            .map(|r| r.close_seconds)
            .fold(0.0, |a, b| a + b);
    let share = if all == 0 {
        0.0
    } else {
        saved * 100.0 / all as f64
    };
    format!(
        "starting the games {} s, closing them {} s: keeping them open between runs would save at most {saved:.0} s of {all} s ({share:.0}%)",
        starts.join(" + "),
        closes.join(" + "),
    )
}

/// `unix` seconds as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
pub fn utc(unix: u64) -> String {
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

/// Now, as [`utc`] writes it.
pub fn now_utc() -> String {
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    utc(unix)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Record {
        Record {
            route: "elevator.route".into(),
            maps: vec!["a1_intro_world".into()],
            run: "bad (seed A)".into(),
            net: "latency=80,jitter=30,loss=5,reorder=5,dup=2,seed=101".into(),
            seed: Some(101),
            time_scale: 4.0,
            passed: false,
            failure: Some("chapter: step 3/3 differed".into()),
            steps: 3,
            steps_done: 3,
            differed: vec![StepDiff {
                step: "step 3/3 \"the elevator ride\" (line 22)".into(),
                differences: vec![
                    "door 120 \"elev_door\": open 1.00 in the host's game, 0.00 in the client's"
                        .into(),
                ],
                labels: vec!["new".into()],
                client_moves: vec!["prop 320: by=hurt frozen x2".into()],
            }],
            known: vec![],
            unseen: vec![],
            stuck: vec![
                "step 3/3 \"the elevator ride\" (line 22): ERROR desync: entity 120 (prop_door_rotating elev_door) is stuck: door host's open, ours shut; tried: still differs after 3 repairs".into(),
            ],
            repairs: Repairs {
                found: 2,
                repaired: 2,
                by_name: vec![("prop_physics crate_1".into(), 2)],
                ..Repairs::default()
            },
            cues: Cues {
                needed: 4,
                played: 3,
                worst_late_ms: 120,
                missed: vec!["cue 55 Trigger missing in the client's game".into()],
            },
            tracks_on: true,
            tracks: vec![TrackStep {
                step: "step 3/3 \"the elevator ride\" (line 22)".into(),
                summary: vec!["track compare: 10 entities in the host's game".into()],
                differences: vec![TrackDiff {
                    entity: "func_tracktrain elev [host func_tracktrain/elev/1 | client func_tracktrain/elev/1]".into(),
                    field: "place".into(),
                    host: "(0,0,20)".into(),
                    client: "(0,0,0)".into(),
                    from: 1.0,
                    to: 4.0,
                    secs: 3.0,
                    map: "a1_intro_world".into(),
                    label: "new".into(),
                }],
                missing: vec![],
            }],
            seconds: 95,
            start_seconds: 12.4,
            close_seconds: 3.0,
            finished: "2026-12-11T23:38:26Z".into(),
        }
    }

    #[test]
    fn the_plan_is_plain_then_two_seeds() {
        let p = plan((101, 102));
        assert_eq!(p[0].net(), None);
        assert_eq!(p[1].net().as_deref(), Some("bad,seed=101"));
        assert_eq!(p[2].net().as_deref(), Some("bad,seed=102"));
        assert_eq!(p[0].file_name("elevator.route"), "elevator-plain.json");
        assert_eq!(
            p[2].file_name("elevator.route"),
            "elevator-bad-seed102.json"
        );
        assert_eq!(p[1].label(), "bad (seed A)");
    }

    #[test]
    fn seeds_come_from_the_command_line_or_the_file() {
        assert_eq!(parse_seed_pair("7, 8"), Ok((7, 8)));
        assert!(parse_seed_pair("7").is_err());
        assert!(parse_seed_pair("7,7").is_err());
        assert!(parse_seed_pair("7,x").is_err());
        let m = parse_seeds(
            "# comment\nelevator.route 101 102  # the elevator\n\nchapter2.route 201 202\n",
        )
        .unwrap();
        assert_eq!(m["elevator.route"], (101, 102));
        assert_eq!(m["chapter2.route"], (201, 202));
        assert!(parse_seeds("elevator.route 101\n").is_err());
        assert!(parse_seeds("a.route 1 2\na.route 3 4\n").is_err());
    }

    #[test]
    fn the_seeds_file_next_to_the_routes_reads() {
        let dir = crate::route::default_route_path();
        let text = std::fs::read_to_string(dir.with_file_name(SEEDS_FILE)).unwrap();
        let m = parse_seeds(&text).unwrap();
        assert!(m.contains_key("elevator.route"));
        assert!(m.contains_key("chapter2.route"));
    }

    #[test]
    fn the_results_file_has_every_field() {
        let j = sample().to_json(&Private::default());
        for k in [
            "\"route\": \"elevator.route\"",
            "\"maps\": [\n    \"a1_intro_world\"\n  ]",
            "\"run\": \"bad (seed A)\"",
            "seed=101\"",
            "\"seed\": 101",
            "\"time_scale\": 4,",
            "\"speed\": \"4x speed\"",
            "\"result\": \"FAIL\"",
            "\"steps_differed\": 1",
            "\"step\": \"step 3/3 \\\"the elevator ride\\\" (line 22)\"",
            "door 120 \\\"elev_door\\\": open 1.00",
            "\"labels\": [\n        \"new\"\n      ]",
            "\"known\": []",
            "\"unseen\": []",
            "\"client_moves\": [\n        \"prop 320: by=hurt frozen x2\"\n      ]",
            "\"stuck\": [\n    \"step 3/3 \\\"the elevator ride\\\" (line 22): ERROR desync: entity 120 (prop_door_rotating elev_door) is stuck",
            "\"repaired\": 2",
            "\"prop_physics crate_1\": 2",
            "\"missing\": 1",
            "\"worst_late_ms\": 120",
            "\"tracks_on\": true",
            "\"summary\": [\n        \"track compare: 10 entities in the host's game\"\n      ]",
            "{ \"entity\": \"func_tracktrain elev [host func_tracktrain/elev/1 | client func_tracktrain/elev/1]\", \"field\": \"place\", \"host\": \"(0,0,20)\", \"client\": \"(0,0,0)\", \"from\": 1.0, \"to\": 4.0, \"secs\": 3.0, \"map\": \"a1_intro_world\", \"label\": \"new\" }",
            "\"seconds\": 95",
            "\"start_seconds\": 12.4",
            "\"close_seconds\": 3.0",
            "\"finished\": \"2026-12-11T23:38:26Z\"",
        ] {
            assert!(j.contains(k), "{k} not in {j}");
        }
        let plain = Record {
            seed: None,
            passed: true,
            failure: None,
            ..sample()
        };
        let j = plain.to_json(&Private::default());
        assert!(j.contains("\"seed\": null"));
        assert!(j.contains("\"failure\": null"));
        assert!(j.contains("\"result\": \"PASS\""));
        // HM-217: a real-time run says so.
        let real = Record {
            time_scale: 1.0,
            ..sample()
        };
        let j = real.to_json(&Private::default());
        assert!(j.contains("\"time_scale\": 1,"), "{j}");
        assert!(j.contains("\"speed\": \"real time\""), "{j}");
        assert_eq!(Record::default().speed(), "speed not known");
    }

    #[test]
    fn nothing_personal_goes_in() {
        let p = Private::default()
            .path("D:\\Profiles\\someone")
            .word("someone", "<user>")
            .word("DESK-1", "<pc>");
        let r = Record {
            failure: Some(
                "could not copy the addon into D:\\Profiles\\someone\\games\\addons on DESK-1; d:/profiles/someone/x; someones_door".into(),
            ),
            ..sample()
        };
        let j = r.to_json(&p);
        assert!(!j.contains("someone\\"), "{j}");
        assert!(!j.contains("DESK-1"), "{j}");
        assert!(j.contains("<home>\\\\games"), "{j}");
        assert!(j.contains("<home>/x"), "{j}");
        assert!(j.contains("on <pc>"), "{j}");
        // A name inside a longer word stays.
        assert!(j.contains("someones_door"), "{j}");
    }

    #[test]
    fn the_summary_line_and_the_table_row() {
        let a = Record {
            run: "plain".into(),
            seed: None,
            passed: true,
            failure: None,
            differed: vec![],
            stuck: vec![],
            seconds: 80,
            ..sample()
        };
        let b = sample();
        let c = Record {
            run: "bad (seed B)".into(),
            seed: Some(102),
            differed: vec![],
            steps_done: 1,
            failure: Some("setup: the game is already running".into()),
            ..sample()
        };
        assert_eq!(
            a.summary_line("target/chapter-runs/elevator-plain.json"),
            "elevator.route plain, 4x speed: PASS (3/3 steps, 0 differed, 0 stuck, 2 repaired, 1 cue(s) missed, 80s) -> target/chapter-runs/elevator-plain.json"
        );
        assert!(b.summary_line("f").starts_with(
            "elevator.route bad (seed A) seed 101, 4x speed: FAIL (3/3 steps, 1 differed, 1 stuck"
        ));
        assert!(c
            .summary_line("f")
            .contains("FAIL: setup: the game is already running"));
        // HM-217: a real-time run says so, in the line and the row.
        let real = Record {
            time_scale: 1.0,
            ..a.clone()
        };
        assert!(real
            .summary_line("f")
            .starts_with("elevator.route plain, real time: PASS"));
        assert!(table_row("1", &[real.clone(), real.clone(), real])
            .starts_with("| 1 | `elevator.route` at real time | PASS (80s) |"));
        assert_eq!(
            table_row("1", &[a, b, c]),
            "| 1 | `elevator.route` at 4x speed | PASS (80s) | FAIL: 1 step(s) differed, seed 101 (95s) | FAIL: stopped at step 2/3, seed 102 (95s) | | bad (seed A): 1 step(s) | |"
        );
    }

    /// HM-215: a run whose differences all have an open ticket passes as
    /// such, says which tickets, and gets its own exit code; a new one fails.
    #[test]
    fn known_differences_pass_apart_from_new_ones() {
        let clean = Record {
            passed: true,
            failure: None,
            differed: vec![],
            ..sample()
        };
        let known = Record {
            passed: true,
            failure: None,
            known: vec!["HM-120".into(), "HM-131".into()],
            unseen: vec!["HM-99 (known.txt line 5: ride: func_door)".into()],
            differed: vec![StepDiff {
                labels: vec!["known (HM-131)".into()],
                ..sample().differed[0].clone()
            }],
            ..sample()
        };
        let new = sample();
        assert_eq!(clean.verdict(), "PASS");
        assert_eq!(
            known.verdict(),
            "PASS except known differences HM-120, HM-131"
        );
        assert_eq!(new.verdict(), "FAIL");
        let j = known.to_json(&Private::default());
        for k in [
            "\"result\": \"PASS except known differences HM-120, HM-131\"",
            "\"known (HM-131)\"",
            "\"known\": [\n    \"HM-120\",\n    \"HM-131\"\n  ]",
            "\"unseen\": [\n    \"HM-99 (known.txt line 5: ride: func_door)\"\n  ]",
        ] {
            assert!(j.contains(k), "{k} not in {j}");
        }
        assert!(known
            .summary_line("f")
            .contains(": PASS except known differences HM-120, HM-131 (3/3 steps, 1 differed"));
        assert!(table_row("1", &[clean.clone(), known.clone(), new.clone()]).contains(
            "| PASS except known differences HM-120, HM-131, seed 101 (95s) | FAIL: 1 step(s) differed, seed 101 (95s) | | bad (seed A): 1 step(s), all known; bad (seed A): 1 step(s) |"
        ));
        assert_eq!(exit_code(&[clean.clone(), clean.clone()]), 0);
        assert_eq!(exit_code(&[clean.clone(), known.clone()]), EXIT_KNOWN);
        assert_eq!(exit_code(&[known.clone(), new, clean.clone()]), 1);
        // HM-216: a run stopped by a setup or usage problem makes it 2, not
        // a failed chapter run.
        let setup = Record {
            passed: false,
            failure: Some("setup: the run stopped before the route".into()),
            ..clean.clone()
        };
        assert_eq!(final_exit_code(&[setup], true), EXIT_SETUP);
        assert_eq!(final_exit_code(&[clean.clone(), known], false), EXIT_KNOWN);
        assert_eq!(final_exit_code(&[clean], false), 0);
    }

    #[test]
    fn the_games_line_counts_what_reuse_could_save() {
        let r = |start: f64, close: f64| Record {
            seconds: 100,
            start_seconds: start,
            close_seconds: close,
            ..sample()
        };
        // Runs 2 and 3 start (10 + 12), runs 1 and 2 close (3 + 4).
        assert_eq!(
            games_line(&[r(11.0, 3.0), r(10.0, 4.0), r(12.0, 5.0)]),
            "starting the games 11 + 10 + 12 s, closing them 3 + 4 + 5 s: keeping them open between runs would save at most 29 s of 300 s (10%)"
        );
        assert!(games_line(&[]).ends_with("at most 0 s of 0 s (0%)"));
    }

    #[test]
    fn times_are_utc() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(utc(1_797_032_706), "2026-12-11T23:45:06Z");
        assert_eq!(shorten("abcdef", 3), "abc...");
        assert_eq!(shorten("abc", 3), "abc");
    }
}
