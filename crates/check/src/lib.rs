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
// P-5 splits hlamp_main.lua into modules and removes this exception when
// it ends (docs/projects/P-5.md, milestone m2). It was 220 when the check
// came in (HM-171), its do-blocks' locals included; each move lowers it to
// the new count (211 after HM-175, 168 after HM-176, 139 after HM-177,
// 116 after HM-178, 100 after HM-179, 36 after HM-180; under the limit now,
// but kept until m2's last move).
pub const LUA_LOCALS_EXCEPTIONS: &[(&str, usize)] = &[("hlamp_main.lua", 36)];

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
