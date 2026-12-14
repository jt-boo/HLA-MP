//! `hlamp-check`: the scripted in-game check.
//!
//! It copies the HLA-MP addon (`addon/hlamp`) into the game's addon folder,
//! starts Half-Life: Alyx without VR (quietly: no window, no sound), loads a
//! map with the addon over VConsole, pings the addon and reads its answer,
//! then closes the game it started. See `docs/systems/check.md` for how to run it.
//!
//! - [`protocol`]: the addon's tagged console lines (`HLAMP 3 PONG ...`).
//! - [`addon`]: copying the addon in and out of `game/hlvr_addons`.
//! - [`game`]: starting and stopping the game.
//! - [`maps`]: a map's entities read from its `.vpk` (HM-55: what its
//!   scripted sequences play).
//! - [`check`]: the steps over VConsole (tested against the fake console).
//! - [`view`]: watch mode, the remembered switch between hidden and watched
//!   runs, and the side-by-side window layout.
//! - [`world`]: the addon's world lines and commands (protocol 3): listed
//!   entities, reports, and world commands by id.

pub mod addon;
pub mod check;
pub mod game;
pub mod maps;
pub mod protocol;
pub mod view;
pub mod world;

use std::path::{Path, PathBuf};

/// Whether `dir` is the top of an HLA-MP repo: it holds the addon and the
/// Rust workspace.
fn is_repo_root(dir: &Path) -> bool {
    dir.join("addon")
        .join(addon::NAME)
        .join("addoninfo.txt")
        .is_file()
        && dir.join("Cargo.toml").is_file()
        && dir
            .join("crates")
            .join("check")
            .join("Cargo.toml")
            .is_file()
}

/// The first folder at or above `start` that is the top of the repo.
fn repo_root_above(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|d| is_repo_root(d))
        .map(Path::to_path_buf)
}

/// The top of this repo, found when the program runs, not when it was
/// built: a build left over from another copy of the repo (cargo reuses it
/// from a shared target folder) would otherwise point at that copy, which
/// may be gone.
///
/// Looks, in order, above `CARGO_MANIFEST_DIR` as cargo sets it for
/// `cargo test` and `cargo run`, above the folder this crate was built
/// from, and above the running program. If none is the repo, it's the
/// folder this crate was built from.
pub fn repo_root() -> PathBuf {
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let runtime = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let exe = std::env::current_exe().ok();
    runtime
        .as_deref()
        .and_then(repo_root_above)
        .or_else(|| repo_root_above(&built))
        .or_else(|| exe.as_deref().and_then(repo_root_above))
        .unwrap_or(built)
}

/// The addon in this repo (`addon/hlamp`); see [`repo_root`].
pub fn repo_addon_dir() -> PathBuf {
    repo_root().join("addon").join(addon::NAME)
}

/// Every Lua file of the repo's addon (`scripts/vscripts/*.lua`), as
/// (file name, text), sorted by name, with CRLF made LF (a checkout with
/// core.autocrlf gives CRLF line ends, HM-61). Tests that look for strings
/// the Rust side must match read these, so moving code between the addon's
/// files doesn't break them (P-5).
pub fn addon_lua_files() -> Vec<(String, String)> {
    let dir = repo_addon_dir().join("scripts").join("vscripts");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("reading {dir:?}: {e}"))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "lua"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&p)
                .unwrap_or_else(|e| panic!("reading {p:?}: {e}"))
                .replace("\r\n", "\n");
            (name, text)
        })
        .collect()
}

/// All of the addon's Lua (see [`addon_lua_files`]), the files joined in
/// name order, each ending in a line break.
pub fn addon_lua() -> String {
    let mut all = String::new();
    for (_, text) in addon_lua_files() {
        all.push_str(&text);
        if !all.ends_with('\n') {
            all.push('\n');
        }
    }
    all
}

/// The names each top-level `local` of a Lua file declares, with the line
/// it's on: every column-0 `local` line, outside comments and long strings.
/// `local a, b = ...` gives two, `local function f` one. Lua refuses a chunk
/// with more than 200 locals active at once (HM-115 hit it in
/// `hlamp_main.lua`), and top-level locals stay active to the chunk's end.
/// A column-0 `local` inside a column-0 `do ... end` block counts too,
/// although Lua drops it at the block's `end`: the count errs on the safe
/// side.
pub fn lua_top_level_locals(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    // The level of the long bracket we're inside (`[==[` is 2), if any.
    let mut long: Option<usize> = None;
    for (n, line) in text.lines().enumerate() {
        let starts_inside = long.is_some();
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if let Some(level) = long {
                let close = format!("]{}]", "=".repeat(level));
                match line[i..].find(&close) {
                    Some(at) => {
                        i += at + close.len();
                        long = None;
                    }
                    None => break,
                }
                continue;
            }
            match b[i] {
                b'-' if b.get(i + 1) == Some(&b'-') => {
                    match long_open(&b[i + 2..]) {
                        Some((level, len)) => {
                            long = Some(level);
                            i += 2 + len;
                        }
                        // A line comment: the rest of the line.
                        None => break,
                    }
                }
                b'[' => match long_open(&b[i..]) {
                    Some((level, len)) => {
                        long = Some(level);
                        i += len;
                    }
                    None => i += 1,
                },
                q @ (b'"' | b'\'') => {
                    i += 1;
                    while i < b.len() && b[i] != q {
                        i += if b[i] == b'\\' { 2 } else { 1 };
                    }
                    i += 1;
                }
                _ => i += 1,
            }
        }
        if starts_inside {
            continue;
        }
        let Some(rest) = line.strip_prefix("local") else {
            continue;
        };
        if !rest.starts_with([' ', '\t']) {
            continue;
        }
        let rest = rest.trim_start();
        if let Some(f) = rest.strip_prefix("function") {
            if f.starts_with([' ', '\t']) {
                let name = f.trim_start();
                let end = name
                    .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .unwrap_or(name.len());
                out.push((n + 1, name[..end].to_string()));
                continue;
            }
        }
        let names = rest.split(['=', '-']).next().unwrap_or("");
        for name in names.split(',') {
            let name = name.trim();
            if !name.is_empty() {
                out.push((n + 1, name.to_string()));
            }
        }
    }
    out
}

/// A Lua long bracket opening at the start of `b` (`[[`, `[=[`, ...): its
/// level and length.
fn long_open(b: &[u8]) -> Option<(usize, usize)> {
    if b.first() != Some(&b'[') {
        return None;
    }
    let level = b[1..].iter().take_while(|&&c| c == b'=').count();
    (b.get(1 + level) == Some(&b'[')).then_some((level, level + 2))
}

/// An addon Lua file fails the locals check at this many top-level locals,
/// well under Lua's 200 so a file has room to grow.
pub const LUA_LOCALS_LIMIT: usize = 150;

/// Files allowed more top-level locals than [`LUA_LOCALS_LIMIT`], each at
/// most its count here, so it can shrink but not grow.
// Empty since P-5 split hlamp_main.lua into modules (docs/projects/P-5.md,
// milestone m2): hlamp_main.lua had 220 when the check came in (HM-171)
// and its last exception went with HM-181, when it became only the entry
// point. Keep it empty: split a file that grows past the limit instead.
pub const LUA_LOCALS_EXCEPTIONS: &[(&str, usize)] = &[];

#[cfg(test)]
mod tests {
    use super::*;

    fn lua() -> String {
        addon_lua()
    }

    /// The repo is found at run time, from below it, and a folder outside
    /// any repo isn't taken for one.
    #[test]
    fn the_repo_is_found_at_run_time() {
        // Read at run time: env!() could name a copy of the repo that a
        // reused build came from.
        let here = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
        let root = repo_root_above(&here).expect("this crate is inside the repo");
        assert!(is_repo_root(&root));
        assert_eq!(
            root.canonicalize().unwrap(),
            repo_root().canonicalize().unwrap()
        );
        assert!(repo_addon_dir().join("addoninfo.txt").is_file());
        assert!(repo_root_above(&here.join("src").join("nothing-here")).is_some());

        let outside = std::env::temp_dir().join(format!("hlamp-root-{}", std::process::id()));
        std::fs::create_dir_all(&outside).unwrap();
        // Only a folder with both the addon and the workspace counts.
        std::fs::create_dir_all(outside.join("addon").join(addon::NAME)).unwrap();
        std::fs::write(
            outside
                .join("addon")
                .join(addon::NAME)
                .join("addoninfo.txt"),
            "x",
        )
        .unwrap();
        assert!(!is_repo_root(&outside));
        std::fs::remove_dir_all(&outside).unwrap();
    }

    /// The Lua side and the Rust side must speak the same protocol version.
    #[test]
    fn addon_protocol_matches() {
        let want = format!("HLAMP_PROTOCOL = {}", protocol::PROTOCOL);
        assert!(lua().contains(&want), "the addon's Lua should say `{want}`");
    }

    /// Top-level locals are counted by name, and comments and long strings
    /// don't count.
    #[test]
    fn lua_top_level_locals_are_counted_by_name() {
        let text = "\
local a, b = 1, 2
local function f() end
local c -- a comment, d
local e = \"x--[[\" -- not a long comment
local g
  local nested = 1
-- local commented = 1
--[[
local in_comment = 1
]]
s = [==[
local in_string = 1
]==] local h = 1
locals = 1
local\tk = { a = 1 }
";
        let names: Vec<String> = lua_top_level_locals(text)
            .into_iter()
            .map(|(_, n)| n)
            .collect();
        assert_eq!(names, ["a", "b", "f", "c", "e", "g", "k"]);
    }

    /// No addon Lua file comes near Lua's limit of 200 locals in a chunk
    /// (HM-115: one more top-level local in hlamp_main.lua stopped the addon
    /// from starting). A file fails at 150; the exceptions can't grow.
    #[test]
    fn addon_lua_files_stay_under_the_locals_limit() {
        let files = addon_lua_files();
        assert!(files.iter().any(|(f, _)| f == "hlamp_main.lua"));
        let mut over = Vec::new();
        for (file, text) in &files {
            let count = lua_top_level_locals(text).len();
            let allowed = LUA_LOCALS_EXCEPTIONS
                .iter()
                .find(|(f, _)| f == file)
                .map_or(LUA_LOCALS_LIMIT - 1, |&(_, n)| n);
            if count > allowed {
                over.push(format!(
                    "{file} has {count} top-level locals (allowed {allowed})"
                ));
            }
        }
        assert!(
            over.is_empty(),
            "too many top-level locals (Lua refuses a chunk past 200; move \
             locals into a table such as S, or into another file): {}",
            over.join(", ")
        );
    }

    /// Every module hlamp_main.lua loads (`S.include("name")`, P-5) is a
    /// file in the addon, loaded once: a missing one would only show in the
    /// game, as an ERROR where=module line.
    #[test]
    fn addon_modules_loaded_by_main_exist() {
        let files = addon_lua_files();
        let main = &files
            .iter()
            .find(|(f, _)| f == "hlamp_main.lua")
            .expect("hlamp_main.lua")
            .1;
        let mut names = Vec::new();
        for line in main.lines() {
            if let Some(rest) = line.strip_prefix("S.include(\"") {
                names.push(rest.split('"').next().unwrap().to_string());
            }
        }
        assert!(
            names.iter().any(|n| n == "hlamp_items"),
            "hlamp_main.lua should load hlamp_items"
        );
        for (i, name) in names.iter().enumerate() {
            assert!(
                files.iter().any(|(f, _)| *f == format!("{name}.lua")),
                "hlamp_main.lua loads {name}, but scripts/vscripts/{name}.lua isn't there"
            );
            assert!(
                !names[..i].contains(name),
                "hlamp_main.lua loads {name} twice"
            );
        }
    }

    /// What's wrong with a module's header, if anything. The header is the
    /// file's opening comment (its first lines that start with `--`), read
    /// as one sentence: it starts with `HLA-MP:`, says it is `a module of
    /// hlamp_main.lua`, and has a `What it holds:` part (P-5).
    fn lua_module_header_problem(text: &str) -> Option<&'static str> {
        let header: Vec<&str> = text
            .lines()
            .take_while(|l| l.starts_with("--"))
            .map(|l| l.trim_start_matches('-').trim())
            .collect();
        let header = header.join(" ");
        if !header.starts_with("HLA-MP:") {
            Some("its first line isn't a comment starting with \"-- HLA-MP:\"")
        } else if !header.contains("a module of hlamp_main.lua") {
            Some("its header doesn't say it is \"a module of hlamp_main.lua\"")
        } else if !header.contains("What it holds:") {
            Some("its header has no \"What it holds:\" part")
        } else {
            None
        }
    }

    #[test]
    fn lua_module_header_problem_reads_the_opening_comment() {
        let good = "-- HLA-MP: doors, a module of\n-- hlamp_main.lua (P-5).\n--\n\
                    -- What it holds: doors.\n\nlocal S = HLAMP\n";
        assert_eq!(lua_module_header_problem(good), None);
        assert!(lua_module_header_problem("local S = HLAMP\n").is_some());
        assert!(
            lua_module_header_problem("-- HLA-MP: doors (P-5).\n-- What it holds: x\n").is_some()
        );
        assert!(
            lua_module_header_problem("-- HLA-MP: doors, a module of hlamp_main.lua.\n").is_some()
        );
        // A "What it holds:" further down, after the opening comment, doesn't count.
        let late = "-- HLA-MP: doors, a module of hlamp_main.lua.\n\n-- What it holds: x\n";
        assert!(lua_module_header_problem(late).is_some());
    }

    /// Every module hlamp_main.lua loads has a header saying what it holds
    /// (see `lua_module_header_problem`), so a reader can tell which file
    /// holds a system without searching (P-5).
    #[test]
    fn addon_modules_have_a_header() {
        let files = addon_lua_files();
        let main = &files
            .iter()
            .find(|(f, _)| f == "hlamp_main.lua")
            .expect("hlamp_main.lua")
            .1;
        let mut bad = Vec::new();
        let mut checked = 0;
        for line in main.lines() {
            let Some(rest) = line.strip_prefix("S.include(\"") else {
                continue;
            };
            let file = format!("{}.lua", rest.split('"').next().unwrap());
            let Some((_, text)) = files.iter().find(|(f, _)| *f == file) else {
                continue; // addon_modules_loaded_by_main_exist reports it
            };
            checked += 1;
            if let Some(why) = lua_module_header_problem(text) {
                bad.push(format!("{file}: {why}"));
            }
        }
        assert!(checked > 0, "hlamp_main.lua loads no modules");
        assert!(
            bad.is_empty(),
            "addon modules need a header (\"-- HLA-MP: <what>, a module of \
             hlamp_main.lua (P-5).\" then \"-- What it holds: ...\"): {}",
            bad.join("; ")
        );
    }

    /// addon/README.md's file list (the lines in "Files" that start with
    /// `addon/hlamp/scripts/vscripts/`) names every addon Lua file, and
    /// only files that are there.
    #[test]
    fn addon_readme_lists_every_lua_file() {
        let readme = std::fs::read_to_string(repo_root().join("addon").join("README.md"))
            .expect("addon/README.md")
            .replace("\r\n", "\n");
        let prefix = "addon/hlamp/scripts/vscripts/";
        let listed: Vec<&str> = readme
            .lines()
            .filter_map(|l| l.strip_prefix(prefix))
            .filter_map(|rest| rest.split_whitespace().next())
            .collect();
        let files = addon_lua_files();
        let missing: Vec<&str> = files
            .iter()
            .map(|(f, _)| f.as_str())
            .filter(|f| !listed.contains(f))
            .collect();
        let gone: Vec<&str> = listed
            .iter()
            .copied()
            .filter(|l| l.ends_with(".lua") && !files.iter().any(|(f, _)| f == l))
            .collect();
        assert!(
            missing.is_empty(),
            "addon/README.md's file list (under \"Files\") doesn't name: {}",
            missing.join(", ")
        );
        assert!(
            gone.is_empty(),
            "addon/README.md's file list names Lua files that aren't there: {}",
            gone.join(", ")
        );
    }

    /// Places in `text` that point at a line of the entry script, written
    /// here as `MAIN` (`MAIN:123`, `MAIN line 123`, `MAIN#L123`,
    /// `line ~123 of MAIN`), each with a little text around it. The
    /// examples say `MAIN` so this file doesn't trip its own check.
    /// Whitespace is read as one space, so a pointer split across lines is
    /// still found.
    fn hlamp_main_line_pointers(text: &str) -> Vec<String> {
        const NAME: &str = "hlamp_main.lua";
        let t = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        let starts_digit = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
        let strip_line = |s: &str| -> Option<String> {
            let s = s.strip_prefix("lines").or_else(|| s.strip_prefix("line"))?;
            Some(s.trim_start_matches([' ', '~']).to_string())
        };
        let mut found = Vec::new();
        for (i, _) in t.match_indices(NAME) {
            let after = t[i + NAME.len()..].trim_start_matches('`');
            let mut hit = after
                .strip_prefix(':')
                .or_else(|| after.strip_prefix("#l"))
                .is_some_and(starts_digit);
            let a = after.trim_start_matches([' ', '(', ',']);
            hit |= strip_line(a).is_some_and(|r| starts_digit(&r));
            let before = t[..i].trim_end_matches('`').trim_end();
            if let Some(b) = before
                .strip_suffix(" of")
                .or_else(|| before.strip_suffix(" in"))
            {
                let b = b.trim_end();
                let n = b.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-');
                if n.len() < b.len() && n.chars().last().is_some_and(|c| c != '-') {
                    let n = format!(" {}", n.trim_end_matches('~').trim_end());
                    hit |= n.ends_with(" line") || n.ends_with(" lines");
                }
            }
            if hit {
                let mut start = i.saturating_sub(40);
                while !t.is_char_boundary(start) {
                    start -= 1;
                }
                let mut end = (i + NAME.len() + 20).min(t.len());
                while !t.is_char_boundary(end) {
                    end += 1;
                }
                found.push(t[start..end].to_string());
            }
        }
        found
    }

    #[test]
    fn hlamp_main_line_pointers_are_found() {
        for bad in [
            "see `MAIN:123`",
            "in MAIN line 123",
            "MAIN (lines 40-60)",
            "MAIN, line ~5",
            "line ~123 of MAIN",
            "lines 1-699 in\n`MAIN`",
            "https://example.org/MAIN#L12",
        ] {
            let bad = bad.replace("MAIN", "hlamp_main.lua");
            assert_eq!(hlamp_main_line_pointers(&bad).len(), 1, "{bad}");
        }
        for good in [
            "ent_create logic_script {targetname hlamp_main vscripts hlamp_main}",
            "a module of MAIN (P-5).",
            "`MAIN` loads it. Line 3 of the table",
            "HM-115 (2026-12-01): one more local in MAIN",
            "the online help of MAIN",
        ] {
            let good = good.replace("MAIN", "hlamp_main.lua");
            assert!(hlamp_main_line_pointers(&good).is_empty(), "{good}");
        }
    }

    /// Tracked text files outside the places that keep dated history.
    /// Projects' own docs (their plans and the section tables they split
    /// by) and the research run logs record what was true then.
    const LINE_POINTER_HISTORY: &[&str] = &["docs/projects/", "docs/research/*-runs/"];

    /// No tracked text file outside dated history points at a line of
    /// `hlamp_main.lua`: P-5 split it into modules, so a line number in it
    /// goes stale (HM-186). Name the module and the function instead.
    #[test]
    fn nothing_points_at_a_line_of_hlamp_main() {
        let root = repo_root();
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["ls-files", "-z"])
            .output();
        let Ok(out) = out.map_err(|e| e.to_string()).and_then(|o| {
            if o.status.success() {
                Ok(o)
            } else {
                Err(String::from_utf8_lossy(&o.stderr).into_owned())
            }
        }) else {
            eprintln!("not a git checkout: line pointers not checked");
            return;
        };
        let history = |path: &str| {
            LINE_POINTER_HISTORY
                .iter()
                .any(|h| match h.split_once('*') {
                    Some((pre, post)) => path
                        .strip_prefix(pre)
                        .and_then(|rest| rest.split_once('/'))
                        .is_some_and(|(dir, _)| format!("{dir}/").ends_with(post)),
                    None => path.starts_with(h),
                })
        };
        let mut bad = Vec::new();
        let mut read = 0;
        for path in String::from_utf8_lossy(&out.stdout).split('\0') {
            if path.is_empty() || history(path) {
                continue;
            }
            // Binary files aren't text and are skipped.
            let Ok(text) = std::fs::read_to_string(root.join(path)) else {
                continue;
            };
            read += 1;
            for hit in hlamp_main_line_pointers(&text) {
                bad.push(format!("{path}: ...{hit}..."));
            }
        }
        assert!(read > 50, "only {read} tracked text files read");
        assert!(history("docs/research/puzzles-runs/p13.txt"));
        assert!(!history("docs/research/campaign.md"));
        assert!(
            bad.is_empty(),
            "these point at a line of hlamp_main.lua, which P-5 split into modules; \
             name the module and the function instead:\n{}",
            bad.join("\n")
        );
    }

    /// The most a project's design doc (`docs/projects/P-<n>.md`) may hold.
    /// Every ticket in a project reads its design doc first, so it holds the
    /// goal, the milestones, the active milestone's plan and its open
    /// decisions; settled rules go on the living pages and the dated record
    /// in `P-<n>-history.md` (HM-228: P-1.md had grown to 112 KB).
    const PROJECT_DOC_MAX_BYTES: u64 = 40_000;

    /// A project's design doc, not its history or anything else in the folder.
    fn is_project_doc(name: &str) -> bool {
        name.strip_prefix("P-")
            .and_then(|rest| rest.strip_suffix(".md"))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    }

    #[test]
    fn project_docs_stay_short() {
        assert!(is_project_doc("P-1.md"));
        assert!(is_project_doc("P-12.md"));
        assert!(!is_project_doc("P-1-history.md"));
        assert!(!is_project_doc("P-.md"));
        assert!(!is_project_doc("README.md"));
        let dir = repo_root().join("docs").join("projects");
        let mut seen = 0;
        let mut long = Vec::new();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !is_project_doc(&name) {
                continue;
            }
            seen += 1;
            let len = entry.metadata().unwrap().len();
            if len > PROJECT_DOC_MAX_BYTES {
                long.push(format!("{name}: {len} bytes"));
            }
        }
        assert!(
            seen >= 2,
            "only {seen} project docs found in {}",
            dir.display()
        );
        assert!(
            long.is_empty(),
            "these design docs are over {PROJECT_DOC_MAX_BYTES} bytes, and every ticket in \
             their project reads them; move settled rules to the living pages \
             (docs/README.md) and the dated record to docs/projects/P-<n>-history.md:\n{}",
            long.join("\n")
        );
    }

    /// The version the addon prints is the one in its addoninfo.txt.
    #[test]
    fn addon_version_matches_addoninfo() {
        let info = std::fs::read_to_string(repo_addon_dir().join("addoninfo.txt")).unwrap();
        let line = lua()
            .lines()
            .find(|l| l.starts_with("HLAMP_VERSION = "))
            .expect("HLAMP_VERSION line")
            .to_string();
        let version = line
            .trim_start_matches("HLAMP_VERSION = ")
            .trim_matches('"');
        assert!(
            info.contains(&format!("\"addonversion\"\t\"{version}\"")),
            "addoninfo.txt should have addonversion {version}"
        );
    }

    /// Every console command the addon's scripts register has its own name.
    /// A second `Convars:RegisterCommand` with the same name silently replaces
    /// the first (HM-63 did that to `hlamp_whurt`, and the host's enemies
    /// stopped hurting clients' players until HM-66).
    #[test]
    fn addon_commands_are_registered_once() {
        let dir = repo_addon_dir().join("scripts/vscripts");
        let mut seen: std::collections::HashMap<String, String> = Default::default();
        let mut dups = Vec::new();
        let mut count = 0;
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "lua"))
            .collect();
        files.sort();
        for path in files {
            let file = path.file_name().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                if line.trim_start().starts_with("--") {
                    continue;
                }
                for (i, _) in line.match_indices("RegisterCommand(") {
                    let rest = line[i + "RegisterCommand(".len()..].trim_start();
                    let name = rest
                        .strip_prefix('"')
                        .and_then(|r| r.split('"').next())
                        .unwrap_or_else(|| {
                            panic!("{file}:{}: RegisterCommand needs a literal name", n + 1)
                        });
                    count += 1;
                    let here = format!("{file}:{}", n + 1);
                    if let Some(first) = seen.insert(name.to_string(), here.clone()) {
                        dups.push(format!("{name} ({first} and {here})"));
                    }
                }
            }
        }
        assert!(count > 0, "no RegisterCommand calls found in {dir:?}");
        assert!(
            dups.is_empty(),
            "console commands registered twice: {}",
            dups.join(", ")
        );
    }
}
