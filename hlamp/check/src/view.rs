//! Watch mode: whether test runs show the game or keep it hidden.
//!
//! The choice is remembered in a small settings file outside the repo
//! ([`settings_file`]), so every test run follows it until it is changed back:
//! `hlamp-check mode watch` or `hlamp-check mode quiet`. Quiet is the default,
//! also when the file is missing or can't be read.
//!
//! - **Quiet:** no window, no sound, on a hidden desktop (see [`crate::game`]).
//! - **Watch:** a normal game window. When a run starts more than one copy of
//!   the game (host and client), each copy says which one it is
//!   (`--copy 2/2`), the windows are laid out side by side on the main screen
//!   ([`layout`]) and only the first copy plays sound.

use std::io;
use std::path::PathBuf;

/// Quiet or watch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Quiet,
    Watch,
}

impl Mode {
    pub fn parse(text: &str) -> Option<Mode> {
        match text.trim().to_ascii_lowercase().as_str() {
            "quiet" => Some(Mode::Quiet),
            "watch" => Some(Mode::Watch),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Quiet => "quiet",
            Mode::Watch => "watch",
        }
    }
}

/// Where the choice is kept: `$HLAMP_VIEW_FILE` if set, otherwise
/// `%LOCALAPPDATA%\hlamp\view.txt` (on other systems `$HOME/.hlamp/view.txt`,
/// or the temp folder).
pub fn settings_file() -> PathBuf {
    if let Some(p) = std::env::var_os("HLAMP_VIEW_FILE") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("hlamp"))
        .or_else(|| std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".hlamp")))
        .unwrap_or_else(|| std::env::temp_dir().join("hlamp"));
    base.join("view.txt")
}

/// The remembered mode (quiet when nothing valid is saved).
pub fn load() -> Mode {
    std::fs::read_to_string(settings_file())
        .ok()
        .and_then(|t| Mode::parse(&t))
        .unwrap_or(Mode::Quiet)
}

/// Remembers `mode` for every later run.
pub fn save(mode: Mode) -> io::Result<()> {
    let file = settings_file();
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, format!("{}\n", mode.name()))
}

/// Which copy of the game this is, when a run starts several: `index` counts
/// from 0, `count` is how many there are. Written `2/2` on the command line
/// (counting from 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Copy {
    pub index: usize,
    pub count: usize,
}

impl Default for Copy {
    fn default() -> Self {
        Copy { index: 0, count: 1 }
    }
}

impl Copy {
    pub fn parse(text: &str) -> Option<Copy> {
        let (a, b) = text.split_once('/')?;
        let n: usize = a.trim().parse().ok()?;
        let count: usize = b.trim().parse().ok()?;
        if n == 0 || count == 0 || n > count || count > 16 {
            return None;
        }
        Some(Copy {
            index: n - 1,
            count,
        })
    }
}

/// A screen rectangle, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Lays `count` game windows out on `area` so all can be seen at once: side
/// by side in one row for two, a grid for more (two columns for three or four,
/// three for up to nine). Each window keeps a 16:9 shape, centred in its cell.
/// One copy gets a window of about two thirds of the screen.
pub fn layout(area: Rect, count: usize) -> Vec<Rect> {
    let count = count.max(1);
    if count == 1 {
        let w = area.w * 2 / 3;
        let h = area.h * 2 / 3;
        let r = fit(w, h);
        return vec![Rect {
            x: area.x + (area.w - r.0) / 2,
            y: area.y + (area.h - r.1) / 2,
            w: r.0,
            h: r.1,
        }];
    }
    let cols = match count {
        2 => 2,
        3 | 4 => 2,
        5..=9 => 3,
        _ => 4,
    };
    let rows = count.div_ceil(cols);
    let cell_w = area.w / cols as i32;
    let cell_h = area.h / rows as i32;
    let (w, h) = fit(cell_w, cell_h);
    (0..count)
        .map(|i| {
            let col = (i % cols) as i32;
            let row = (i / cols) as i32;
            Rect {
                x: area.x + col * cell_w + (cell_w - w) / 2,
                y: area.y + row * cell_h + (cell_h - h) / 2,
                w,
                h,
            }
        })
        .collect()
}

/// The largest 16:9 size inside `w` x `h`.
fn fit(w: i32, h: i32) -> (i32, i32) {
    if w * 9 <= h * 16 {
        (w, w * 9 / 16)
    } else {
        (h * 16 / 9, h)
    }
}

/// How one copy of the game runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// No window, no sound, on a hidden desktop.
    Quiet,
    /// A normal window, placed at `window` (when the screen size is known),
    /// with or without sound.
    Watch { window: Option<Rect>, sound: bool },
}

impl View {
    /// The view for `copy` in `mode`: in watch mode, its place in the
    /// side-by-side layout on `screen`, and sound only for the first copy.
    pub fn new(mode: Mode, copy: Copy, screen: Option<Rect>) -> View {
        match mode {
            Mode::Quiet => View::Quiet,
            Mode::Watch => View::Watch {
                window: screen.map(|s| layout(s, copy.count)[copy.index.min(copy.count - 1)]),
                sound: copy.index == 0,
            },
        }
    }

    /// Like [`View::new`], with the main screen's work area (the screen less
    /// the taskbar).
    pub fn for_screen(mode: Mode, copy: Copy) -> View {
        View::new(mode, copy, crate::game::work_area())
    }

    pub fn is_quiet(&self) -> bool {
        matches!(self, View::Quiet)
    }

    /// A few words for a tool's output.
    pub fn describe(&self) -> &'static str {
        match self {
            View::Quiet => "quiet: no window, no sound",
            View::Watch { sound: true, .. } => "watch mode: window and sound",
            View::Watch { sound: false, .. } => "watch mode: window, muted",
        }
    }
}

/// Reads the one-run options every tool shares (`--show`, `--quiet`,
/// `--copy I/N`) into a mode override and a copy. Returns `Ok(false)` when
/// `arg` is not one of them; `next` gives the option's value.
pub fn parse_option(
    arg: &str,
    next: &mut dyn FnMut() -> Option<String>,
    mode: &mut Option<Mode>,
    copy: &mut Copy,
) -> Result<bool, String> {
    match arg {
        "--show" | "--watch" => *mode = Some(Mode::Watch),
        "--quiet" => *mode = Some(Mode::Quiet),
        "--copy" => {
            let v = next().ok_or("--copy needs a value such as 2/2")?;
            *copy = Copy::parse(&v).ok_or("--copy takes I/N, for example 1/2 or 2/2")?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1040,
    };

    #[test]
    fn modes_parse() {
        assert_eq!(Mode::parse("watch\n"), Some(Mode::Watch));
        assert_eq!(Mode::parse(" Quiet "), Some(Mode::Quiet));
        assert_eq!(Mode::parse("loud"), None);
    }

    #[test]
    fn copies_parse() {
        assert_eq!(Copy::parse("1/1"), Some(Copy::default()));
        assert_eq!(Copy::parse("2/2"), Some(Copy { index: 1, count: 2 }));
        assert_eq!(Copy::parse("0/2"), None);
        assert_eq!(Copy::parse("3/2"), None);
        assert_eq!(Copy::parse("2"), None);
    }

    #[test]
    fn two_copies_sit_side_by_side_without_overlap() {
        let r = layout(SCREEN, 2);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].y, r[1].y, "same row");
        assert!(r[0].x + r[0].w <= r[1].x, "no overlap: {r:?}");
        for w in &r {
            assert!(w.x >= 0 && w.y >= 0);
            assert!(w.x + w.w <= SCREEN.w && w.y + w.h <= SCREEN.h);
            assert_eq!(w.w, 960);
            assert_eq!(w.h, 540);
        }
    }

    #[test]
    fn more_copies_fit_on_screen_without_overlap() {
        for n in 1..=9 {
            let r = layout(SCREEN, n);
            assert_eq!(r.len(), n);
            for (i, a) in r.iter().enumerate() {
                assert!(a.w > 0 && a.h > 0);
                assert!(a.x >= 0 && a.y >= 0 && a.x + a.w <= SCREEN.w && a.y + a.h <= SCREEN.h);
                for b in &r[i + 1..] {
                    let apart = a.x + a.w <= b.x
                        || b.x + b.w <= a.x
                        || a.y + a.h <= b.y
                        || b.y + b.h <= a.y;
                    assert!(apart, "{n} copies overlap: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn only_the_first_copy_has_sound() {
        let first = View::new(Mode::Watch, Copy { index: 0, count: 2 }, Some(SCREEN));
        let second = View::new(Mode::Watch, Copy { index: 1, count: 2 }, Some(SCREEN));
        assert!(matches!(first, View::Watch { sound: true, .. }));
        assert!(matches!(second, View::Watch { sound: false, .. }));
        let (
            View::Watch {
                window: Some(a), ..
            },
            View::Watch {
                window: Some(b), ..
            },
        ) = (first, second)
        else {
            panic!("both have a place");
        };
        assert!(a.x < b.x);
        assert_eq!(
            View::new(Mode::Quiet, Copy { index: 1, count: 2 }, Some(SCREEN)),
            View::Quiet
        );
    }

    #[test]
    fn the_choice_is_remembered() {
        let file = std::env::temp_dir().join(format!("hlamp-view-test-{}.txt", std::process::id()));
        std::env::set_var("HLAMP_VIEW_FILE", &file);
        let _ = std::fs::remove_file(&file);
        assert_eq!(load(), Mode::Quiet, "quiet by default");
        save(Mode::Watch).unwrap();
        assert_eq!(load(), Mode::Watch);
        save(Mode::Quiet).unwrap();
        assert_eq!(load(), Mode::Quiet);
        std::fs::write(&file, "nonsense").unwrap();
        assert_eq!(load(), Mode::Quiet, "quiet when the file is unreadable");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn shared_options() {
        let mut mode = None;
        let mut copy = Copy::default();
        let mut vals = vec!["2/2".to_string()];
        let mut next = || vals.pop();
        assert!(parse_option("--show", &mut next, &mut mode, &mut copy).unwrap());
        assert_eq!(mode, Some(Mode::Watch));
        assert!(parse_option("--quiet", &mut next, &mut mode, &mut copy).unwrap());
        assert_eq!(mode, Some(Mode::Quiet));
        assert!(parse_option("--copy", &mut next, &mut mode, &mut copy).unwrap());
        assert_eq!(copy, Copy { index: 1, count: 2 });
        assert!(!parse_option("--map", &mut next, &mut mode, &mut copy).unwrap());
        assert!(parse_option("--copy", &mut next, &mut mode, &mut copy).is_err());
    }
}
