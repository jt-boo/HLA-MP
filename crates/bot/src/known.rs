//! HM-215: the known-differences list for the chapter runs.
//!
//! A chapter run compares everything and prints every difference, but a
//! difference that already has an open ticket shouldn't make every later run
//! of its route just say FAIL. `crates/bot/routes/known.txt` lists those
//! differences, one per line:
//!
//! ```text
//! ROUTE | STEP | TEXT | TICKET | WHAT
//! pistol-zombies.route | zombies dead | prop_physics bottle | HM-131 | the bottle a zombie knocks rests elsewhere
//! ```
//!
//! - `ROUTE`: the route's file name.
//! - `STEP`: the step's name as the route gives it (`step "NAME"`), or `*`
//!   for any step of that route.
//! - `TEXT`: a piece of the difference line (an entity's name or class, or
//!   more), matched as plain text: a difference is known when it contains it.
//! - `TICKET`: the open ticket that tracks it (`HM-n`).
//! - `WHAT`: what differs, in plain words.
//!
//! Blank lines and lines starting with `#` are skipped. The run labels each
//! difference `known (HM-n)` or `new`: only new ones fail it. An entry that
//! no difference of a finished run matched is reported, so the list can't go
//! stale; remove an entry when its ticket is done.

use std::path::Path;

/// The file next to the routes that lists the known differences.
pub const KNOWN_FILE: &str = "known.txt";

/// One known difference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub route: String,
    /// The step's name, or `*` for any step.
    pub step: String,
    pub text: String,
    pub ticket: String,
    pub what: String,
    /// Its line in the file (from 1).
    pub line: usize,
}

impl Known {
    /// Whether this entry covers `difference`, seen at the step `step`.
    pub fn matches(&self, step: &str, difference: &str) -> bool {
        (self.step == "*" || self.step == step) && difference.contains(&self.text)
    }

    /// `HM-131 (line 4: zombies dead: prop_physics bottle)`.
    pub fn describe(&self) -> String {
        format!(
            "{} ({KNOWN_FILE} line {}: {}: {})",
            self.ticket, self.line, self.step, self.text
        )
    }
}

fn is_ticket(t: &str) -> bool {
    t.strip_prefix("HM-")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// Reads the list. Every line must be whole: a mistake is an error naming
/// its line, never a line quietly left out.
pub fn parse(text: &str) -> Result<Vec<Known>, String> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = i + 1;
        let f: Vec<&str> = line.split('|').map(str::trim).collect();
        if f.len() != 5 {
            return Err(format!(
                "{KNOWN_FILE} line {at}: expected ROUTE | STEP | TEXT | TICKET | WHAT, found {} field(s)",
                f.len()
            ));
        }
        if let Some(n) = ["ROUTE", "STEP", "TEXT", "TICKET", "WHAT"]
            .iter()
            .zip(&f)
            .find(|(_, v)| v.is_empty())
            .map(|(n, _)| n)
        {
            return Err(format!("{KNOWN_FILE} line {at}: {n} is empty"));
        }
        if !is_ticket(f[3]) {
            return Err(format!(
                "{KNOWN_FILE} line {at}: TICKET must be a ticket key like HM-131, not {}",
                f[3]
            ));
        }
        out.push(Known {
            route: f[0].to_string(),
            step: f[1].to_string(),
            text: f[2].to_string(),
            ticket: f[3].to_string(),
            what: f[4].to_string(),
            line: at,
        });
    }
    Ok(out)
}

/// The entries for the route at `route_path`, from the list next to it.
/// No list there means none.
pub fn load_for(route_path: &Path) -> Result<Vec<Known>, String> {
    let file = route_path.with_file_name(KNOWN_FILE);
    if !file.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&file)
        .map_err(|e| format!("could not read {}: {e}", file.display()))?;
    let name = route_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(parse(&text)?
        .into_iter()
        .filter(|k| k.route == name)
        .collect())
}

/// For each difference of the step `step`: the index of the first entry
/// that covers it, or `None` for a new difference.
pub fn label(known: &[Known], step: &str, differences: &[String]) -> Vec<Option<usize>> {
    differences
        .iter()
        .map(|d| known.iter().position(|k| k.matches(step, d)))
        .collect()
}

/// How a label reads in the run's output and its results file.
pub fn label_text(known: &[Known], l: Option<usize>) -> String {
    match l.and_then(|i| known.get(i)) {
        Some(k) => format!("known ({})", k.ticket),
        None => "new".to_string(),
    }
}

/// What the run's differences come to, against the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Differences no entry covers: these fail the run.
    pub new: usize,
    /// Differences an entry covers.
    pub known: usize,
    /// The tickets of the entries that matched, sorted, each once.
    pub tickets: Vec<String>,
    /// Entries nothing matched (only meaningful for a run that finished).
    pub unseen: Vec<String>,
}

/// Sums up the labels of every step's differences.
pub fn outcome(known: &[Known], labels: &[Vec<Option<usize>>]) -> Outcome {
    let mut o = Outcome::default();
    let mut seen = vec![false; known.len()];
    for l in labels.iter().flatten() {
        match l {
            Some(i) if *i < known.len() => {
                o.known += 1;
                seen[*i] = true;
                if !o.tickets.contains(&known[*i].ticket) {
                    o.tickets.push(known[*i].ticket.clone());
                }
            }
            _ => o.new += 1,
        }
    }
    o.tickets.sort_by_key(|t| {
        (
            t.trim_start_matches("HM-")
                .parse::<u32>()
                .unwrap_or(u32::MAX),
            t.clone(),
        )
    });
    o.unseen = known
        .iter()
        .zip(&seen)
        .filter(|(_, s)| !**s)
        .map(|(k, _)| k.describe())
        .collect();
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "\
# a comment
pistol-zombies.route | zombies dead | prop_physics bottle | HM-131 | rests elsewhere

pistol-zombies.route | * | npc_zombie | HM-120 | health differs
elevator.route | ride | func_door | HM-99 | door state
";

    #[test]
    fn parses_lines_and_skips_comments() {
        let k = parse(LIST).unwrap();
        assert_eq!(k.len(), 3);
        assert_eq!(k[0].route, "pistol-zombies.route");
        assert_eq!(k[0].step, "zombies dead");
        assert_eq!(k[0].text, "prop_physics bottle");
        assert_eq!(k[0].ticket, "HM-131");
        assert_eq!(k[0].line, 2);
        assert_eq!(k[1].step, "*");
        assert_eq!(k[1].line, 4);
    }

    #[test]
    fn the_list_next_to_the_routes_reads() {
        let route = crate::route::default_route_path();
        let text = std::fs::read_to_string(route.with_file_name(KNOWN_FILE)).unwrap();
        let all = parse(&text).unwrap();
        // Every entry names a route that exists.
        for k in &all {
            assert!(
                route.with_file_name(&k.route).exists(),
                "{KNOWN_FILE} line {}: no route {}",
                k.line,
                k.route
            );
        }
        assert!(load_for(&route).is_ok());
    }

    #[test]
    fn refuses_a_broken_line() {
        let e = parse("a.route | s | t | HM-1\n").unwrap_err();
        assert!(e.contains("line 1") && e.contains("4 field"), "{e}");
        let e = parse("# x\na.route | s |  | HM-1 | w\n").unwrap_err();
        assert!(e.contains("line 2") && e.contains("TEXT is empty"), "{e}");
        let e = parse("a.route | s | t | 131 | w\n").unwrap_err();
        assert!(e.contains("TICKET"), "{e}");
    }

    #[test]
    fn labels_known_and_new_differences() {
        let k: Vec<Known> = parse(LIST)
            .unwrap()
            .into_iter()
            .filter(|k| k.route == "pistol-zombies.route")
            .collect();
        let step1 = vec![
            "prop_physics bottle (412): at 10 20 30 in the host's game, 50 60 30 in the client's"
                .to_string(),
            "func_door door_1 (88): open in the host's game, closed in the client's".to_string(),
        ];
        let l1 = label(&k, "zombies dead", &step1);
        assert_eq!(l1, vec![Some(0), None]);
        assert_eq!(label_text(&k, l1[0]), "known (HM-131)");
        assert_eq!(label_text(&k, l1[1]), "new");
        // The bottle at another step isn't covered; `*` covers any step.
        let step2 = vec![
            "prop_physics bottle (412): moved".to_string(),
            "npc_zombie (77): health 0 and 40".to_string(),
        ];
        assert_eq!(label(&k, "the hall", &step2), vec![None, Some(1)]);
    }

    #[test]
    fn outcome_separates_new_from_known_and_reports_unseen() {
        let k = parse(LIST).unwrap();
        // Only known differences: no new ones, both tickets named once.
        let o = outcome(&k, &[vec![Some(1), Some(0)], vec![Some(1)]]);
        assert_eq!(o.new, 0);
        assert_eq!(o.known, 3);
        assert_eq!(o.tickets, vec!["HM-120", "HM-131"]);
        assert_eq!(o.unseen.len(), 1);
        assert!(
            o.unseen[0].starts_with("HM-99 (known.txt line 5"),
            "{:?}",
            o.unseen
        );
        // A new difference counts as new even beside known ones.
        let o = outcome(&k, &[vec![None, Some(0)]]);
        assert_eq!((o.new, o.known), (1, 1));
        // No differences at all: every entry is unseen.
        let o = outcome(&k, &[]);
        assert_eq!((o.new, o.known, o.unseen.len()), (0, 0, 3));
        assert!(o.tickets.is_empty());
    }
}
