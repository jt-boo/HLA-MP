//! `hlamp-bench`: measures what the game's console carries (HM-12).
//!
//! It drives the measuring script `addon/hlamp/scripts/vscripts/hlamp_bench.lua`
//! over VConsole and prints one row per measurement: commands sent, received
//! and dropped at rising rates (one per packet, several joined with `;`, one
//! pose command carrying many values), the longest line and the most
//! arguments a command takes, how many lines a think function can print, and
//! how long moving 30 props takes. Results are written up in
//! `docs/research/hla-modding.md` ("Console throughput").
//!
//! The helpers here are pure (command text, pacing, medians) and tested; the
//! [`Bench`] methods talk to a [`vconsole::Client`].

use std::collections::HashSet;
use std::time::{Duration, Instant};

use hlamp_check::protocol::{self, Tagged};
use vconsole::{Client, Event};

/// The engine's message when it throws a command away.
pub const BUFFER_FULL: &str = "Command buffer full";

/// Numbers in one player's pose: head position and angles, and position and
/// angles for each hand (3 + 3 + 2 * (3 + 3)), plus the slot number.
pub const VALUES_PER_PLAYER: usize = 19;

/// One player's pose as text numbers, made up but realistic in length
/// (world coordinates with two decimals).
pub fn pose_values(player: usize, seq: u64) -> Vec<String> {
    let mut v = Vec::with_capacity(VALUES_PER_PLAYER);
    v.push(player.to_string());
    for i in 1..VALUES_PER_PLAYER {
        let x = -1234.56 + (player as f64) * 37.25 + (i as f64) * 11.5 + (seq % 97) as f64 * 0.13;
        v.push(format!("{x:.2}"));
    }
    v
}

fn all_values(players: usize, seq: u64) -> Vec<String> {
    (0..players).flat_map(|p| pose_values(p, seq)).collect()
}

/// `hlamp_b_poses <seq> <count> v1 v2 ...`: every number its own argument.
pub fn args_pose_command(seq: u64, players: usize) -> String {
    let v = all_values(players, seq);
    format!("hlamp_b_poses {seq} {} {}", v.len(), v.join(" "))
}

/// `hlamp_b_packed <seq> <count> v1,v2,...`: all numbers in one argument.
pub fn packed_pose_command(seq: u64, players: usize) -> String {
    let v = all_values(players, seq);
    format!("hlamp_b_packed {seq} {} {}", v.len(), v.join(","))
}

/// One `hlamp_b_packed` command per player (each one player's 19 numbers),
/// joined with `;` into one line: the format HM-12 recommends.
pub fn joined_pose_command(first: u64, players: usize) -> String {
    (0..players)
        .map(|p| {
            let v = pose_values(p, first);
            format!(
                "hlamp_b_packed {} {} {}",
                first + p as u64,
                v.len(),
                v.join(",")
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// `k` counted commands joined with `;` into one line, numbered from `first`.
pub fn joined_command(first: u64, k: usize) -> String {
    (0..k as u64)
        .map(|i| format!("hlamp_b {}", first + i))
        .collect::<Vec<_>>()
        .join(";")
}

/// `hlamp_b_len <n> xxxx...` (a payload of `n` characters).
pub fn len_command(n: usize) -> String {
    format!("hlamp_b_len {n} {}", "x".repeat(n))
}

/// `hlamp_b_args <n> a a a ...` (`n` arguments after the count).
pub fn args_command(n: usize) -> String {
    let mut s = format!("hlamp_b_args {n}");
    for _ in 0..n {
        s.push_str(" a");
    }
    s
}

/// How many packets should have gone out `elapsed` into a phase sending
/// `rate` per second (`None`: as fast as possible), capped at `total`.
pub fn due(rate: Option<u32>, elapsed: Duration, total: u64) -> u64 {
    match rate {
        None => total,
        Some(r) => ((elapsed.as_secs_f64() * r as f64).floor() as u64 + 1).min(total),
    }
}

/// The median of some numbers (0 for none).
pub fn median(mut xs: Vec<f64>) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let m = xs.len() / 2;
    if xs.len() % 2 == 1 {
        xs[m]
    } else {
        (xs[m - 1] + xs[m]) / 2.0
    }
}

/// A rate phase's result: what was sent and what the addon counted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RateRow {
    pub label: String,
    /// Packets per second asked for (`None`: as fast as possible).
    pub rate: Option<u32>,
    /// Commands per packet.
    pub per_packet: usize,
    pub packets: u64,
    /// Commands sent (packets times commands per packet).
    pub sent: u64,
    /// Commands the addon counted.
    pub received: u64,
    /// "Command buffer full" warnings seen during the phase.
    pub full: u64,
    /// The packet rate actually reached while sending.
    pub achieved: f64,
    /// From the last packet sent to the addon's report: how long the game
    /// took to work through what was queued.
    pub settle_ms: u128,
    /// Pose numbers the addon parsed, and pose commands with a wrong count.
    pub values: u64,
    pub bad_values: u64,
}

impl RateRow {
    pub fn dropped(&self) -> u64 {
        self.sent.saturating_sub(self.received)
    }

    pub fn line(&self) -> String {
        let rate = match self.rate {
            Some(r) => format!("{r}/s"),
            None => "max".to_string(),
        };
        let mut s = format!(
            "{:<14} rate={:<6} per_packet={:<3} sent={:<6} received={:<6} dropped={:<6} full_warnings={:<5} achieved={:.0}/s settle={}ms",
            self.label,
            rate,
            self.per_packet,
            self.sent,
            self.received,
            self.dropped(),
            self.full,
            self.achieved,
            self.settle_ms
        );
        if self.values > 0 || self.bad_values > 0 {
            s.push_str(&format!(
                " values={} bad_values={}",
                self.values, self.bad_values
            ));
        }
        s
    }
}

/// Talks to the measuring script over one VConsole connection.
pub struct Bench<'a> {
    pub client: &'a Client,
    /// "Command buffer full" warnings seen since the last [`Bench::take_full`].
    full: u64,
    /// TICK numbers seen (print test).
    ticks: HashSet<u64>,
    /// Total lines read, for the print test's rate.
    pub lines: u64,
    /// The latest console lines that are not ours (errors, warnings), up
    /// to [`OTHER_KEEP`].
    other: Vec<String>,
}

/// How many of the game's own lines [`Bench::take_other`] keeps.
pub const OTHER_KEEP: usize = 20;

impl<'a> Bench<'a> {
    pub fn new(client: &'a Client) -> Bench<'a> {
        Bench {
            client,
            full: 0,
            ticks: HashSet::new(),
            lines: 0,
            other: Vec::new(),
        }
    }

    pub fn take_full(&mut self) -> u64 {
        std::mem::take(&mut self.full)
    }

    /// The game's own lines (not ours, not "Command buffer full") seen since
    /// the last call.
    pub fn take_other(&mut self) -> Vec<String> {
        std::mem::take(&mut self.other)
    }

    fn send(&self, cmd: &str) -> Result<(), String> {
        self.client
            .send_command(cmd)
            .map_err(|e| format!("could not send `{}`: {e}", short(cmd)))
    }

    /// Reads whatever has arrived, without waiting.
    pub fn drain(&mut self) {
        while let Some(ev) = self.client.try_recv() {
            self.note(ev);
        }
    }

    fn note(&mut self, ev: Event) -> Option<Tagged> {
        if let Event::Line {
            text,
            buffered: false,
        } = ev
        {
            self.lines += 1;
            if text.contains(BUFFER_FULL) {
                self.full += 1;
            }
            let parsed = protocol::parse(&text);
            if parsed.is_none() && !text.contains(BUFFER_FULL) && !text.trim().is_empty() {
                if self.other.len() >= OTHER_KEEP {
                    self.other.remove(0);
                }
                self.other.push(text.clone());
            }
            if let Some(m) = parsed {
                if m.tag == "TICK" {
                    if let Some(n) = m.get("n").and_then(|n| n.parse().ok()) {
                        self.ticks.insert(n);
                    }
                }
                return Some(m);
            }
        }
        None
    }

    /// Waits for a tagged line that `want` accepts.
    pub fn wait(
        &mut self,
        timeout: Duration,
        mut want: impl FnMut(&Tagged) -> bool,
    ) -> Option<Tagged> {
        let end = Instant::now() + timeout;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            if let Some(ev) = self
                .client
                .recv_timeout(left.min(Duration::from_millis(100)))
            {
                if let Some(m) = self.note(ev) {
                    if want(&m) {
                        return Some(m);
                    }
                }
            }
        }
    }

    /// Sends `cmd` and waits for the tagged answer, trying up to 3 times.
    pub fn ask(
        &mut self,
        cmd: &str,
        timeout: Duration,
        mut want: impl FnMut(&Tagged) -> bool,
    ) -> Option<Tagged> {
        for _ in 0..3 {
            if self.send(cmd).is_err() {
                return None;
            }
            if let Some(m) = self.wait(timeout, &mut want) {
                return Some(m);
            }
        }
        None
    }

    /// Zeroes the addon's counters.
    pub fn reset(&mut self) -> Result<(), String> {
        self.ask("hlamp_b_reset", Duration::from_secs(5), |m| {
            m.tag == "BRESET"
        })
        .map(|_| ())
        .ok_or_else(|| "the bench script did not answer hlamp_b_reset".to_string())
    }

    /// Reads the addon's counters.
    pub fn report(&mut self, id: &str) -> Result<Tagged, String> {
        let cmd = format!("hlamp_b_report {id}");
        self.ask(&cmd, Duration::from_secs(3), |m| {
            m.tag == "BENCH" && m.get("id") == Some(id)
        })
        .ok_or_else(|| "the bench script did not answer hlamp_b_report".to_string())
    }

    /// Sends `packets` lines made by `make(seq_of_first_command)` at `rate`
    /// packets per second, each carrying `per_packet` commands, then reads
    /// what arrived.
    pub fn rate_phase(
        &mut self,
        label: &str,
        rate: Option<u32>,
        packets: u64,
        per_packet: usize,
        make: &mut dyn FnMut(u64) -> String,
    ) -> Result<RateRow, String> {
        self.reset()?;
        // Let anything still running settle before counting warnings.
        std::thread::sleep(Duration::from_millis(200));
        self.drain();
        self.take_full();

        let lines: Vec<String> = (0..packets).map(|i| make(i * per_packet as u64)).collect();
        let start = Instant::now();
        let mut sent = 0u64;
        while sent < packets {
            let want = due(rate, start.elapsed(), packets);
            while sent < want {
                self.send(&lines[sent as usize])?;
                sent += 1;
            }
            self.drain();
            if sent < packets {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        let send_time = start.elapsed();
        let last = Instant::now();
        let id = format!(
            "{label}-{}",
            rate.map(|r| r.to_string()).unwrap_or("max".into())
        );
        let report = self.report(&id)?;
        let settle_ms = last.elapsed().as_millis();
        // Warnings printed just after the report still belong to this phase.
        std::thread::sleep(Duration::from_millis(300));
        self.drain();
        let num = |k: &str| {
            report
                .get(k)
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0)
                .max(0) as u64
        };
        Ok(RateRow {
            label: label.to_string(),
            rate,
            per_packet,
            packets,
            sent: packets * per_packet as u64,
            received: num("count"),
            full: self.take_full(),
            achieved: packets as f64 / send_time.as_secs_f64().max(1e-6),
            settle_ms,
            values: num("values"),
            bad_values: num("badvalues"),
        })
    }

    /// Sends one `hlamp_b_len` line with an `n`-character payload; returns
    /// how many characters arrived (`None`: no answer at all).
    pub fn length(&mut self, n: usize) -> Result<Option<usize>, String> {
        let cmd = len_command(n);
        self.drain();
        self.send(&cmd)?;
        // A cut-off line can cut the count too, so any BLEN answer counts.
        Ok(self
            .wait(Duration::from_secs(3), |m| m.tag == "BLEN")
            .and_then(|m| m.get("got").and_then(|g| g.parse().ok())))
    }

    /// Sends `hlamp_b_args` with `n` arguments; returns how many arrived.
    pub fn arg_count(&mut self, n: usize) -> Result<Option<usize>, String> {
        self.drain();
        self.send(&args_command(n))?;
        Ok(self
            .wait(Duration::from_secs(3), |m| m.tag == "BARGS")
            .and_then(|m| m.get("got").and_then(|g| g.parse().ok())))
    }

    /// Asks the script to print `per_think` lines on each of `thinks`
    /// thinks, and counts the numbered lines that arrive.
    pub fn print_phase(&mut self, per_think: u32, thinks: u32) -> Result<PrintRow, String> {
        std::thread::sleep(Duration::from_millis(200));
        self.drain();
        self.take_full();
        self.ticks.clear();
        let start = Instant::now();
        self.send(&format!("hlamp_b_print {per_think} {thinks}"))?;
        let end = self
            .wait(Duration::from_secs(60), |m| m.tag == "TICKEND")
            .ok_or_else(|| "no TICKEND from the bench script".to_string())?;
        let wall = start.elapsed();
        // Lines printed in the same frame as TICKEND may still be on the way.
        std::thread::sleep(Duration::from_millis(500));
        self.drain();
        let get = |k: &str| end.get(k).unwrap_or("_").to_string();
        Ok(PrintRow {
            per_think,
            thinks,
            printed: get("n").parse().unwrap_or(0),
            received: self.ticks.len() as u64,
            frames: get("frames").parse().unwrap_or(0),
            gametime: get("gametime").parse().unwrap_or(0.0),
            wall,
        })
    }

    /// Spawns `count` props; returns the BSPAWN line's fields as text.
    /// With `model` "map", takes `count` props of `class` already in the
    /// map instead of spawning new ones.
    pub fn spawn(&mut self, class: &str, count: u32, model: &str) -> Result<String, String> {
        let cmd = if model == "map" {
            format!("hlamp_b_take {class} {count}")
        } else {
            format!("hlamp_b_spawn {class} {count} {model}")
        };
        let m = self
            .ask(&cmd, Duration::from_secs(20), |m| m.tag == "BSPAWN")
            .ok_or_else(|| "no BSPAWN from the bench script".to_string())?;
        Ok(format!(
            "class={} want={} got={} valid={} model={}",
            m.get("class").unwrap_or("_"),
            m.get("want").unwrap_or("_"),
            m.get("got").unwrap_or("_"),
            m.get("valid").unwrap_or("_"),
            m.get("model").unwrap_or("_")
        ))
    }

    /// Times `hlamp_b_move` with `rounds` rounds `tries` times; returns the
    /// median round trip in ms and the median Lua clock time in ms (if the
    /// script has a clock), and the props moved.
    pub fn move_time(
        &mut self,
        rounds: u32,
        angles: bool,
        tries: u32,
    ) -> Result<(f64, Option<f64>, u64), String> {
        let mut rt = Vec::new();
        let mut lua = Vec::new();
        let mut props = 0;
        for t in 0..tries {
            std::thread::sleep(Duration::from_millis(50));
            self.drain();
            let id = format!("m{rounds}-{t}");
            let start = Instant::now();
            self.send(&format!(
                "hlamp_b_move {id} {rounds} {}",
                if angles { 1 } else { 0 }
            ))?;
            let m = self
                .wait(Duration::from_secs(20), |m| {
                    m.tag == "BMOVED" && m.get("id") == Some(id.as_str())
                })
                .ok_or_else(|| "no BMOVED from the bench script".to_string())?;
            rt.push(start.elapsed().as_secs_f64() * 1000.0);
            if let Some(c) = m.get("clock").and_then(|c| c.parse::<f64>().ok()) {
                lua.push(c * 1000.0);
            }
            // Props still there (a physics prop can break and be removed).
            props = m
                .get("alive")
                .or(m.get("props"))
                .and_then(|p| p.parse().ok())
                .unwrap_or(0);
        }
        let lua = if lua.is_empty() {
            None
        } else {
            Some(median(lua))
        };
        Ok((median(rt), lua, props))
    }
}

/// A print phase's result.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintRow {
    pub per_think: u32,
    pub thinks: u32,
    /// Lines the script printed, and lines that reached us.
    pub printed: u64,
    pub received: u64,
    /// Frames and game time the phase took (game side), and wall time.
    pub frames: u64,
    pub gametime: f64,
    pub wall: Duration,
}

impl PrintRow {
    pub fn line(&self) -> String {
        let secs = self.wall.as_secs_f64().max(1e-6);
        format!(
            "print per_think={:<4} thinks={:<4} printed={:<6} received={:<6} lost={:<6} frames={:<4} gametime={:.3}s wall={:.3}s lines_per_s={:.0} thinks_per_s={:.1}",
            self.per_think,
            self.thinks,
            self.printed,
            self.received,
            self.printed.saturating_sub(self.received),
            self.frames,
            self.gametime,
            secs,
            self.received as f64 / secs,
            if self.gametime > 0.0 { self.thinks as f64 / self.gametime } else { 0.0 }
        )
    }
}

fn short(cmd: &str) -> String {
    if cmd.len() > 60 {
        format!("{}... ({} chars)", &cmd[..60], cmd.len())
    } else {
        cmd.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pose_has_19_numbers() {
        let v = pose_values(3, 5);
        assert_eq!(v.len(), VALUES_PER_PLAYER);
        assert_eq!(v[0], "3");
        assert!(v.iter().all(|x| x.parse::<f64>().is_ok()));
    }

    #[test]
    fn pose_commands_carry_the_count() {
        let a = args_pose_command(7, 2);
        assert!(a.starts_with("hlamp_b_poses 7 38 "));
        assert_eq!(a.split(' ').count(), 3 + 38);
        let p = packed_pose_command(7, 10);
        assert!(p.starts_with("hlamp_b_packed 7 190 "));
        assert_eq!(p.split(' ').count(), 4);
        assert_eq!(p.split(' ').nth(3).unwrap().split(',').count(), 190);
    }

    #[test]
    fn joined_poses_are_one_command_per_player() {
        let line = joined_pose_command(20, 3);
        let parts: Vec<&str> = line.split(';').collect();
        assert_eq!(parts.len(), 3);
        assert!(parts[2].starts_with("hlamp_b_packed 22 19 2,"));
        assert!(parts.iter().all(|p| p.len() <= 510));
    }

    #[test]
    fn joined_commands_are_numbered() {
        assert_eq!(joined_command(10, 3), "hlamp_b 10;hlamp_b 11;hlamp_b 12");
    }

    #[test]
    fn len_and_args_commands() {
        assert_eq!(len_command(3), "hlamp_b_len 3 xxx");
        assert_eq!(args_command(2), "hlamp_b_args 2 a a");
    }

    #[test]
    fn pacing() {
        assert_eq!(due(Some(100), Duration::ZERO, 50), 1);
        assert_eq!(due(Some(100), Duration::from_millis(105), 50), 11);
        assert_eq!(due(Some(100), Duration::from_secs(5), 50), 50);
        assert_eq!(due(None, Duration::ZERO, 50), 50);
    }

    #[test]
    fn medians() {
        assert_eq!(median(vec![]), 0.0);
        assert_eq!(median(vec![3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(vec![4.0, 1.0, 2.0, 3.0]), 2.5);
    }

    #[test]
    fn rows_count_drops() {
        let r = RateRow {
            label: "single".into(),
            rate: Some(100),
            per_packet: 1,
            packets: 200,
            sent: 200,
            received: 150,
            ..RateRow::default()
        };
        assert_eq!(r.dropped(), 50);
        assert!(r.line().contains("dropped=50"));
    }
}
