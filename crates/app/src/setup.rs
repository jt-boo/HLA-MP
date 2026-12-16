//! Getting the game ready: finding it, putting the addon in, and the
//! options it starts with.
//!
//! - **The game folder.** Steam keeps a list of its library folders in
//!   `<Steam>/steamapps/libraryfolders.vdf`, each with the App IDs installed
//!   there. The library holding Half-Life: Alyx (546560) has
//!   `steamapps/appmanifest_546560.acf`, whose `installdir` names the folder
//!   under `steamapps/common`. Steam's own folder comes from the registry
//!   (`HKCU\Software\Valve\Steam`, `SteamPath`).
//! - **The addon** is copied into `game/hlvr_addons/hlamp`, or left alone when
//!   the same files are there already.
//! - **Launch options.** In VR the game starts as it normally does (VR is the
//!   game's default) plus the console link; with `--novr` it starts like the
//!   checks do (`hlamp_check::game::Launch`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use hlamp_check::addon;
use hlamp_check::game::{self, Launch};
use hlamp_check::view::View;

/// Half-Life: Alyx's App ID.
pub const GAME_APP_ID: &str = "546560";

/// The game's folder name under `steamapps/common` when the manifest
/// doesn't say.
pub const GAME_FOLDER: &str = "Half-Life Alyx";

/// Where Steam is when the registry doesn't say.
pub const DEFAULT_STEAM_DIR: &str = r"C:\Program Files (x86)\Steam";

/// A Valve KeyValues (`.vdf`, `.acf`) node: a string or a block of
/// key/value pairs, in file order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Vdf {
    Text(String),
    Block(Vec<(String, Vdf)>),
}

impl Vdf {
    /// The first child named `key` (any case), in a block.
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Block(items) => items
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Vdf::Text(_) => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Vdf::Text(t) => Some(t),
            Vdf::Block(_) => None,
        }
    }

    pub fn items(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Block(items) => items,
            Vdf::Text(_) => &[],
        }
    }
}

/// Reads KeyValues text: quoted (or bare) keys and values, `{ }` blocks,
/// `//` comments, and `\\` `\"` `\n` `\t` escapes in quoted strings. The
/// whole file is one block.
pub fn parse_vdf(text: &str) -> Result<Vdf, String> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            c if c.is_whitespace() => {
                chars.next();
            }
            '/' => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    for c in chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                } else {
                    return Err("a lone '/'".into());
                }
            }
            '{' | '}' => {
                chars.next();
                tokens.push(Tok::Brace(c));
            }
            '"' => {
                chars.next();
                let mut s = String::new();
                loop {
                    match chars.next() {
                        None => return Err("a string that never ends".into()),
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some(other) => s.push(other),
                            None => return Err("a string that never ends".into()),
                        },
                        Some(other) => s.push(other),
                    }
                }
                tokens.push(Tok::Str(s));
            }
            _ => {
                let mut s = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() || c == '{' || c == '}' || c == '"' {
                        break;
                    }
                    s.push(c);
                    chars.next();
                }
                tokens.push(Tok::Str(s));
            }
        }
    }
    let mut pos = 0;
    let root = block(&tokens, &mut pos, false)?;
    Ok(root)
}

#[derive(Debug)]
enum Tok {
    Str(String),
    Brace(char),
}

fn block(tokens: &[Tok], pos: &mut usize, inner: bool) -> Result<Vdf, String> {
    let mut items = Vec::new();
    loop {
        match tokens.get(*pos) {
            None if inner => return Err("a block that never ends".into()),
            None => return Ok(Vdf::Block(items)),
            Some(Tok::Brace('}')) if inner => {
                *pos += 1;
                return Ok(Vdf::Block(items));
            }
            Some(Tok::Brace(_)) => return Err("a brace where a key should be".into()),
            Some(Tok::Str(key)) => {
                *pos += 1;
                let value = match tokens.get(*pos) {
                    Some(Tok::Str(v)) => {
                        *pos += 1;
                        Vdf::Text(v.clone())
                    }
                    Some(Tok::Brace('{')) => {
                        *pos += 1;
                        block(tokens, pos, true)?
                    }
                    _ => return Err(format!("\"{key}\" has no value")),
                };
                items.push((key.clone(), value));
            }
        }
    }
}

/// One Steam library folder from `libraryfolders.vdf`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    pub path: PathBuf,
    /// The App IDs Steam lists as installed there.
    pub apps: Vec<String>,
}

/// The library folders in a `libraryfolders.vdf`.
pub fn libraries(vdf: &Vdf) -> Vec<Library> {
    let Some(root) = vdf.get("libraryfolders") else {
        return Vec::new();
    };
    root.items()
        .iter()
        .filter_map(|(_, lib)| {
            let path = lib.get("path")?.text()?;
            let apps = lib
                .get("apps")
                .map(|a| a.items().iter().map(|(k, _)| k.clone()).collect())
                .unwrap_or_default();
            Some(Library {
                path: PathBuf::from(path),
                apps,
            })
        })
        .collect()
}

/// The `installdir` an `appmanifest_*.acf` names.
pub fn install_dir(acf: &Vdf) -> Option<String> {
    acf.get("AppState")?
        .get("installdir")?
        .text()
        .map(str::to_string)
}

/// Reads `SteamPath` out of `reg query` output.
pub fn steam_path_from_reg(output: &str) -> Option<PathBuf> {
    output.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        if !parts.next()?.eq_ignore_ascii_case("SteamPath") {
            return None;
        }
        parts.next()?; // REG_SZ
        let rest = line.trim_start();
        let at = rest.find("REG_SZ")? + "REG_SZ".len();
        let value = rest[at..].trim();
        (!value.is_empty()).then(|| PathBuf::from(value.replace('/', "\\")))
    })
}

/// Steam's own folder: the registry, else the default install folder.
pub fn steam_dir() -> PathBuf {
    if cfg!(windows) {
        if let Ok(out) = Command::new("reg")
            .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
            .output()
        {
            if let Some(p) = steam_path_from_reg(&String::from_utf8_lossy(&out.stdout)) {
                return p;
            }
        }
    }
    PathBuf::from(DEFAULT_STEAM_DIR)
}

/// The game folders worth trying under a Steam folder, best first: the
/// library Steam lists the game in (with the manifest's `installdir`), then
/// the usual folder name in every library.
pub fn game_dir_candidates(steam: &Path) -> Vec<PathBuf> {
    let mut libs: Vec<Library> =
        fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf"))
            .ok()
            .and_then(|t| parse_vdf(&t).ok())
            .map(|v| libraries(&v))
            .unwrap_or_default();
    if !libs.iter().any(|l| same_dir(&l.path, steam)) {
        libs.push(Library {
            path: steam.to_path_buf(),
            apps: Vec::new(),
        });
    }
    // Libraries listing the game first.
    libs.sort_by_key(|l| !l.apps.iter().any(|a| a == GAME_APP_ID));
    let mut out = Vec::new();
    for lib in &libs {
        let apps = lib.path.join("steamapps");
        let manifest = apps.join(format!("appmanifest_{GAME_APP_ID}.acf"));
        let folder = fs::read_to_string(manifest)
            .ok()
            .and_then(|t| parse_vdf(&t).ok())
            .and_then(|v| install_dir(&v))
            .unwrap_or_else(|| GAME_FOLDER.to_string());
        let dir = apps.join("common").join(folder);
        if !out.contains(&dir) {
            out.push(dir);
        }
    }
    out
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

/// Whether `dir` holds the game (its `hlvr.exe`).
pub fn is_game_dir(dir: &Path) -> bool {
    game::exe(dir).is_file()
}

/// Finds the game: the first candidate under `steam` that holds it, else the
/// default install folder if it does. The error lists where it looked.
pub fn find_game_dir(steam: &Path) -> Result<PathBuf, String> {
    let mut tried = game_dir_candidates(steam);
    tried.push(PathBuf::from(game::DEFAULT_GAME_DIR));
    first_game_dir(&tried)
}

/// The first of `tried` that holds the game; the error lists them all.
pub fn first_game_dir(tried: &[PathBuf]) -> Result<PathBuf, String> {
    for dir in tried {
        if is_game_dir(dir) {
            return Ok(dir.clone());
        }
    }
    let list: Vec<String> = tried.iter().map(|d| d.display().to_string()).collect();
    Err(format!(
        "Half-Life: Alyx was not found (looked in {}). Install it with Steam, or \
         give its folder with --game-dir.",
        list.join("; ")
    ))
}

/// Where the addon to install is: `addon/hlamp` next to the program (the
/// bundle players get), else the one in this repo (a developer build).
pub fn addon_source(exe_dir: Option<&Path>) -> Option<PathBuf> {
    let bundled = exe_dir.map(|d| d.join("addon").join(addon::NAME));
    bundled
        .into_iter()
        .chain([hlamp_check::repo_addon_dir()])
        .find(|d| d.join("addoninfo.txt").is_file())
}

/// What [`ensure_addon`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddonAction {
    /// It wasn't there; now it is.
    Installed,
    /// An older copy was replaced.
    Updated,
    /// The same files were there already.
    UpToDate,
    /// A different copy is there, but the game is running and may have it
    /// loaded, so it was left alone.
    LeftForRunningGame,
}

impl AddonAction {
    pub fn describe(&self) -> &'static str {
        match self {
            AddonAction::Installed => "addon installed",
            AddonAction::Updated => "addon updated",
            AddonAction::UpToDate => "addon up to date",
            AddonAction::LeftForRunningGame => {
                "the game is running with another copy of the addon: close the game and \
                 start again to update it"
            }
        }
    }
}

/// Puts the addon at `src` into the game at `game_dir`, unless the same files
/// are there. With `game_running`, a different copy is left alone (replacing
/// files under a running game breaks it).
pub fn ensure_addon(src: &Path, game_dir: &Path, game_running: bool) -> io::Result<AddonAction> {
    let addons = addon::addons_dir(game_dir);
    let dest = addons.join(addon::NAME);
    if !dest.exists() {
        addon::install(src, &addons)?;
        return Ok(AddonAction::Installed);
    }
    if addon::same_files(src, &dest)? {
        return Ok(AddonAction::UpToDate);
    }
    if game_running {
        return Ok(AddonAction::LeftForRunningGame);
    }
    addon::install(src, &addons)?;
    Ok(AddonAction::Updated)
}

/// The game's command-line options. In VR: `-vr` and the console link. VR is
/// not the game's default: Steam's own launch entry passes `-vr`, and without
/// it the game runs on the desktop with 0 x 0 render targets and crashes as
/// the first map loads (HM-347). Without VR: as the checks start it, quiet or
/// watched.
pub fn game_args(port: u16, vr: bool, view: View) -> Vec<String> {
    if vr {
        vec![
            "-vr".into(),
            "-console".into(),
            "-vconsole".into(),
            "-vconport".into(),
            port.to_string(),
            "-novid".into(),
        ]
    } else {
        Launch { port, view }.args()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARIES: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"228980"		"0"
			"250820"		"5000"
		}
	}
	"1"
	{
		"path"		"D:\\Games\\SteamLibrary"
		// a comment
		"apps"
		{
			"546560"		"71000000000"
		}
	}
}
"#;

    #[test]
    fn library_folders_are_read() {
        let libs = libraries(&parse_vdf(LIBRARIES).unwrap());
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[0].path, PathBuf::from(r"C:\Program Files (x86)\Steam"));
        assert_eq!(libs[0].apps, vec!["228980", "250820"]);
        assert_eq!(libs[1].path, PathBuf::from(r"D:\Games\SteamLibrary"));
        assert_eq!(libs[1].apps, vec![GAME_APP_ID]);
    }

    #[test]
    fn manifest_install_dir_is_read() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"546560\"\n\t\"installdir\"\t\t\"Half-Life Alyx\"\n}\n";
        assert_eq!(
            install_dir(&parse_vdf(acf).unwrap()).as_deref(),
            Some("Half-Life Alyx")
        );
    }

    #[test]
    fn bad_vdf_is_an_error() {
        assert!(parse_vdf("\"a\" { \"b\" \"c\"").is_err());
        assert!(parse_vdf("\"a\"").is_err());
        assert!(parse_vdf("\"a\" \"unterminated").is_err());
        assert!(parse_vdf("} \"a\" \"b\"").is_err());
    }

    #[test]
    fn steam_path_is_read_from_reg_output() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\Valve\\Steam\r\n    SteamPath    REG_SZ    c:/program files (x86)/steam\r\n\r\n";
        assert_eq!(
            steam_path_from_reg(out),
            Some(PathBuf::from(r"c:\program files (x86)\steam"))
        );
        assert_eq!(steam_path_from_reg("ERROR: not found"), None);
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hlamp-setup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn fake_game(dir: &Path) {
        let exe = game::exe(dir);
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(exe, b"").unwrap();
    }

    #[test]
    fn the_game_is_found_in_the_library_steam_lists_it_in() {
        let root = temp("find");
        let steam = root.join("Steam");
        let lib = root.join("Lib2");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::create_dir_all(lib.join("steamapps")).unwrap();
        let vdf = format!(
            "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" \"apps\" {{ \"1\" \"0\" }} }} \
             \"1\" {{ \"path\" \"{}\" \"apps\" {{ \"546560\" \"0\" }} }} }}",
            steam.display().to_string().replace('\\', "\\\\"),
            lib.display().to_string().replace('\\', "\\\\"),
        );
        fs::write(steam.join("steamapps").join("libraryfolders.vdf"), vdf).unwrap();
        fs::write(
            lib.join("steamapps").join("appmanifest_546560.acf"),
            "\"AppState\" { \"installdir\" \"HLA Renamed\" }",
        )
        .unwrap();
        let want = lib.join("steamapps").join("common").join("HLA Renamed");

        let candidates = game_dir_candidates(&steam);
        assert_eq!(candidates[0], want, "the listing library comes first");
        assert!(candidates.contains(&steam.join("steamapps").join("common").join(GAME_FOLDER)));

        fake_game(&want);
        assert_eq!(find_game_dir(&steam).unwrap(), want);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_missing_game_says_where_it_looked() {
        let root = temp("missing");
        let tried = game_dir_candidates(&root);
        let err = first_game_dir(&tried).unwrap_err();
        assert!(
            err.contains("not found") && err.contains(&root.display().to_string()),
            "{err}"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_addon_is_installed_kept_and_updated() {
        let root = temp("addon");
        let src = root.join("src");
        fs::create_dir_all(src.join("scripts")).unwrap();
        fs::write(src.join("addoninfo.txt"), "v1").unwrap();
        fs::write(src.join("scripts").join("a.lua"), "print(1)").unwrap();
        let game_dir = root.join("game");
        let dest = addon::addons_dir(&game_dir).join(addon::NAME);

        assert_eq!(
            ensure_addon(&src, &game_dir, false).unwrap(),
            AddonAction::Installed
        );
        assert_eq!(
            fs::read_to_string(dest.join("scripts").join("a.lua")).unwrap(),
            "print(1)"
        );
        // The game adds empty folders to a loaded addon: still the same.
        fs::create_dir_all(dest.join("maps").join("graphs")).unwrap();
        assert_eq!(
            ensure_addon(&src, &game_dir, false).unwrap(),
            AddonAction::UpToDate
        );

        fs::write(src.join("scripts").join("a.lua"), "print(2)").unwrap();
        assert_eq!(
            ensure_addon(&src, &game_dir, true).unwrap(),
            AddonAction::LeftForRunningGame
        );
        assert_eq!(
            fs::read_to_string(dest.join("scripts").join("a.lua")).unwrap(),
            "print(1)"
        );
        assert_eq!(
            ensure_addon(&src, &game_dir, false).unwrap(),
            AddonAction::Updated
        );
        assert_eq!(
            fs::read_to_string(dest.join("scripts").join("a.lua")).unwrap(),
            "print(2)"
        );

        let bad = root.join("not-an-addon");
        fs::create_dir_all(&bad).unwrap();
        let _ = fs::remove_dir_all(&dest);
        assert!(ensure_addon(&bad, &game_dir, false).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_bundled_addon_comes_before_the_repo_one() {
        let root = temp("bundle");
        assert_eq!(
            addon_source(Some(&root)),
            Some(hlamp_check::repo_addon_dir())
        );
        let bundled = root.join("addon").join(addon::NAME);
        fs::create_dir_all(&bundled).unwrap();
        fs::write(bundled.join("addoninfo.txt"), "x").unwrap();
        assert_eq!(addon_source(Some(&root)), Some(bundled));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn launch_options() {
        let vr = game_args(29010, true, View::Quiet);
        assert_eq!(
            vr,
            [
                "-vr",
                "-console",
                "-vconsole",
                "-vconport",
                "29010",
                "-novid"
            ]
        );
        assert!(!vr.iter().any(|a| a == "-novr"));

        let quiet = game_args(29011, false, View::Quiet);
        assert!(!quiet.iter().any(|a| a == "-vr"), "{quiet:?}");
        for want in ["-novr", "-vconsole", "-windowed", "-nosound", "29011"] {
            assert!(
                quiet.iter().any(|a| a == want),
                "{want} missing from {quiet:?}"
            );
        }
        assert!(
            !quiet.iter().any(|a| a.starts_with('+')),
            "the map loads later, over the console"
        );
    }
}
