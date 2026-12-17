//! Starting and stopping Half-Life: Alyx for a check.
//!
//! The game runs without a headset with `-novr`
//! (`docs/research/testing-without-vr.md`). By default it also runs
//! **quietly**, so a check doesn't get in the way of someone using the PC:
//! - `-nosound`: no sound;
//! - `-windowed -w 64 -h 36`: a tiny window (HM-269; 960 x 540 with
//!   [`QUIET_WINDOW`], for pictures), which nobody sees because
//! - it is started on a **separate, hidden Windows desktop**. On its own
//!   desktop the game can't take the keyboard focus at all.
//!
//! Quiet games used `-nowindow` until HM-269. That still left an invisible
//! window that took the focus (hence the hidden desktop), and about 8 s in
//! the game made a 0 x 0 picture buffer (`CreateTexture2D FAILED`, an assert
//! in `dxfunctions.h`), writing a crash file to Steam's dumps folder at every
//! start. A tiny window avoids that for about 2 s more per map load
//! (measured in `docs/systems/check.md`, design notes).
//!
//! VScript and VConsole work the same. In **watch mode** ([`crate::view`])
//! all three are off: the game gets a normal window of a set size, placed so
//! that several copies sit side by side, and only the first copy has sound.
//! The game saves the window size in its `video.txt`, so a watch run puts the
//! player's own `video.txt` back when the last copy closes.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::view::{Rect, View};

/// Where Steam installs the game by default.
pub const DEFAULT_GAME_DIR: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx";

/// The name of the hidden desktop quiet runs use.
pub const DESKTOP: &str = "hlamp_check";

/// The game's executable, under the game folder.
pub fn exe(game_dir: &Path) -> PathBuf {
    game_dir
        .join("game")
        .join("bin")
        .join("win64")
        .join("hlvr.exe")
}

/// The console commands a watch run starts the game with, so it ignores the
/// tester's mouse and keyboard while staying a normal window they can bring to
/// the front (HM-24). `mouse_disableinput` and `cl_mouseenable` are not saved
/// by the game; `unbindall` is, which is why watch runs save the key binding
/// files ([`save_key_settings`]).
pub const WATCH_NO_INPUT: [&str; 3] = ["mouse_disableinput 1", "cl_mouseenable 0", "unbindall"];

/// HM-65: set (to anything but empty) for quiet games to draw into a
/// 960 x 540 window on the hidden desktop instead of the tiny one, so
/// pictures (`jpeg_screenshot`, `hlamp-bot pair --shots`) show something
/// without showing anything on screen or taking the focus. Off unless
/// pictures are wanted.
pub const QUIET_WINDOW: &str = "HLAMP_QUIET_WINDOW";

/// The size of that hidden window for pictures.
pub const QUIET_WINDOW_SIZE: (u32, u32) = (960, 540);

/// HM-269: the size of a quiet game's hidden window when no pictures are
/// wanted, in place of `-nowindow` (which made the game write a crash file
/// at every start). Sizes down to 16 x 16 started cleanly; 64 x 36 keeps the
/// picture window's 16:9 shape with some margin.
pub const QUIET_TINY_SIZE: (u32, u32) = (64, 36);

/// How to start the game.
#[derive(Clone, Debug)]
pub struct Launch {
    /// VConsole port (`-vconport`).
    pub port: u16,
    /// Quiet (hidden) or watch mode.
    pub view: View,
}

impl Launch {
    /// The command-line options. No `+map`: the map is loaded later over
    /// VConsole with `addon_play`, because `+addon_play` on the command line
    /// loads the map without the addon.
    pub fn args(&self) -> Vec<String> {
        self.args_with(std::env::var_os(QUIET_WINDOW).is_some_and(|v| !v.is_empty()))
    }

    /// [`Launch::args`], with `quiet_window` in place of reading
    /// [`QUIET_WINDOW`].
    pub fn args_with(&self, quiet_window: bool) -> Vec<String> {
        let mut args: Vec<String> = ["-novr", "-console", "-vconsole", "-vconport"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        args.push(self.port.to_string());
        args.push("-novid".into());
        match self.view {
            View::Quiet => {
                // Always a window on the hidden desktop: no sound and never
                // the focus. HM-269: a tiny one by default, since with
                // `-nowindow` the game made a 0 x 0 picture buffer about 8 s
                // in and wrote a crash file to Steam's dumps folder at every
                // start. HM-65: a 960 x 540 one with `HLAMP_QUIET_WINDOW`,
                // so `jpeg_screenshot` saves pictures worth looking at.
                let (w, h) = if quiet_window {
                    QUIET_WINDOW_SIZE
                } else {
                    QUIET_TINY_SIZE
                };
                args.extend([
                    "-windowed".into(),
                    "-w".into(),
                    w.to_string(),
                    "-h".into(),
                    h.to_string(),
                ]);
                args.push("-nosound".into());
            }
            View::Watch { window, sound } => {
                if let Some(r) = window {
                    args.push("-windowed".into());
                    args.push("-w".into());
                    args.push(r.w.to_string());
                    args.push("-h".into());
                    args.push(r.h.to_string());
                }
                if !sound {
                    args.push("-nosound".into());
                }
                // The game ignores the tester's mouse and keyboard (HM-24),
                // even with its window in front: no mouse input, and no key
                // bound to anything (the player's own binding files are put
                // back when the last copy closes).
                for cmd in WATCH_NO_INPUT {
                    args.push(format!("+{cmd}"));
                }
            }
        }
        args
    }
}

/// The main screen's work area (the screen less the taskbar), or `None`
/// where it can't be read.
pub fn work_area() -> Option<Rect> {
    #[cfg(windows)]
    return win::work_area();
    #[cfg(not(windows))]
    None
}

/// The game's video settings file, which it rewrites at every start.
pub fn video_settings(game_dir: &Path) -> PathBuf {
    game_dir
        .join("game")
        .join("hlvr")
        .join("cfg")
        .join("video.txt")
}

/// Where a watch run keeps the player's own `video.txt` until the last copy
/// closes. Left behind only if a tool is killed; the next watch run then
/// restores it.
pub fn video_settings_backup(game_dir: &Path) -> PathBuf {
    video_settings(game_dir).with_extension("txt.hlamp-saved")
}

/// Saves the player's `video.txt` before a watch run changes it, unless a
/// saved copy is there already (another copy of the game is running, or an
/// earlier run was cut short: that copy is the player's own).
pub fn save_video_settings(game_dir: &Path) -> io::Result<()> {
    let (file, backup) = (video_settings(game_dir), video_settings_backup(game_dir));
    if file.is_file() && !backup.exists() {
        std::fs::copy(&file, &backup)?;
    }
    Ok(())
}

/// Puts the saved `video.txt` back and removes the saved copy, unless a copy
/// of the game is still running (it would write over it again).
pub fn restore_video_settings(game_dir: &Path) -> io::Result<bool> {
    let (file, backup) = (video_settings(game_dir), video_settings_backup(game_dir));
    if !backup.is_file() || already_running() {
        return Ok(false);
    }
    std::fs::copy(&backup, &file)?;
    std::fs::remove_file(&backup)?;
    Ok(true)
}

/// Whether `name` is one of the game's key binding files
/// (`user_keys_*.vcfg` in `game\hlvr\cfg`).
fn is_key_settings(name: &str) -> bool {
    name.starts_with("user_keys") && name.ends_with(".vcfg")
}

/// Where a watch run keeps the player's own key binding files until the last
/// copy closes: watch mode unbinds every key in the game (so the tester's
/// typing can't move a player), and the game saves that. Left behind only if
/// a tool is killed; the next watch run then restores them.
pub fn key_settings_backup(game_dir: &Path) -> PathBuf {
    video_settings(game_dir).with_file_name("hlamp-saved-keys")
}

/// Saves the player's key binding files before a watch run unbinds the
/// keys, unless a saved copy is there already (as for `video.txt`).
pub fn save_key_settings(game_dir: &Path) -> io::Result<()> {
    let backup = key_settings_backup(game_dir);
    let Some(cfg) = backup.parent() else {
        return Ok(());
    };
    if backup.exists() || !cfg.is_dir() {
        return Ok(());
    }
    // Copied to a side folder first, so a cut-short save is never taken
    // for the player's own files.
    let partial = backup.with_file_name("hlamp-saved-keys.partial");
    let _ = std::fs::remove_dir_all(&partial);
    std::fs::create_dir_all(&partial)?;
    for entry in std::fs::read_dir(cfg)? {
        let entry = entry?;
        let name = entry.file_name();
        if is_key_settings(&name.to_string_lossy()) && entry.path().is_file() {
            std::fs::copy(entry.path(), partial.join(&name))?;
        }
    }
    std::fs::rename(&partial, &backup)
}

/// Puts the saved key binding files back (and removes any the run added),
/// then the saved copy, unless a copy of the game is still running.
pub fn restore_key_settings(game_dir: &Path) -> io::Result<bool> {
    let backup = key_settings_backup(game_dir);
    let Some(cfg) = backup.parent() else {
        return Ok(false);
    };
    if !backup.is_dir() || already_running() {
        return Ok(false);
    }
    for entry in std::fs::read_dir(cfg)? {
        let entry = entry?;
        if is_key_settings(&entry.file_name().to_string_lossy()) && entry.path().is_file() {
            std::fs::remove_file(entry.path())?;
        }
    }
    for entry in std::fs::read_dir(&backup)? {
        let entry = entry?;
        std::fs::copy(entry.path(), cfg.join(entry.file_name()))?;
    }
    std::fs::remove_dir_all(&backup)?;
    Ok(true)
}

/// Whether a copy of the game is running already (Windows only; elsewhere
/// always false).
pub fn already_running() -> bool {
    if !cfg!(windows) {
        return false;
    }
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq hlvr.exe", "/NH"])
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .to_ascii_lowercase()
                .contains("hlvr.exe")
        })
        .unwrap_or(false)
}

/// The process ids of the running copies of the game (Windows only;
/// elsewhere none).
pub fn running_pids() -> Vec<u32> {
    if !cfg!(windows) {
        return Vec::new();
    }
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq hlvr.exe", "/NH", "/FO", "CSV"])
        .output()
        .map(|o| parse_tasklist_pids(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

/// The command lines of the running copies of the game (Windows only;
/// elsewhere none). A copy whose command line Windows won't show is left out.
pub fn running_command_lines() -> Vec<String> {
    if !cfg!(windows) {
        return Vec::new();
    }
    Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-CimInstance Win32_Process -Filter \"Name='hlvr.exe'\" | \
             ForEach-Object { $_.CommandLine }",
        ])
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Whether a game command line is a copy started without VR (`-novr`), as
/// the checks and desktop test players start it (HM-350).
pub fn is_desktop_copy(command_line: &str) -> bool {
    command_line
        .split_whitespace()
        .any(|a| a.eq_ignore_ascii_case("-novr"))
}

/// The pids in `tasklist /FO CSV /NH` output for hlvr.exe.
pub fn parse_tasklist_pids(out: &str) -> Vec<u32> {
    out.lines()
        .filter(|l| l.to_ascii_lowercase().starts_with("\"hlvr.exe\""))
        .filter_map(|l| l.split(',').nth(1))
        .filter_map(|p| p.trim().trim_matches('"').parse().ok())
        .collect()
}

/// The script that closes a running copy's instance lock, in this repo.
pub fn instance_lock_script() -> PathBuf {
    crate::repo_root()
        .join("tools")
        .join("close_instance_lock.py")
}

/// Lets a second copy of the game start: closes the instance lock
/// (`hlvr_singleton_mutex`) inside the running copy `pid`, with
/// `tools/close_instance_lock.py` (`docs/research/testing-without-vr.md`,
/// "Two copies on one machine"). The game creates the lock early in its
/// start, so this tries every half second until `timeout`. Python is `python`
/// on the PATH, or `HLAMP_PYTHON`.
pub fn close_instance_lock(pid: u32, timeout: Duration) -> io::Result<()> {
    let python = std::env::var_os("HLAMP_PYTHON").unwrap_or_else(|| "python".into());
    let script = instance_lock_script();
    let end = Instant::now() + timeout;
    loop {
        let out = Command::new(&python)
            .arg(&script)
            .arg(pid.to_string())
            .output()
            .map_err(|e| io::Error::new(e.kind(), format!("could not run python: {e}")))?;
        if out.status.success() {
            return Ok(());
        }
        if Instant::now() >= end {
            let said = String::from_utf8_lossy(&out.stdout).to_string()
                + &String::from_utf8_lossy(&out.stderr);
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!(
                    "the instance lock of process {pid} was not closed: {}",
                    said.trim()
                ),
            ));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Joins arguments into one Windows command line, quoting as the C runtime
/// expects (only arguments with spaces, tabs or quotes need it).
pub fn command_line(exe: &Path, args: &[String]) -> String {
    let mut out = String::new();
    let all = std::iter::once(exe.display().to_string()).chain(args.iter().cloned());
    for (i, arg) in all.enumerate() {
        if i > 0 {
            out.push(' ');
        }
        if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
            out.push_str(&arg);
            continue;
        }
        out.push('"');
        let mut backslashes = 0;
        for c in arg.chars() {
            match c {
                '\\' => backslashes += 1,
                '"' => {
                    out.extend(std::iter::repeat('\\').take(backslashes * 2 + 1));
                    out.push('"');
                    backslashes = 0;
                }
                _ => {
                    out.extend(std::iter::repeat('\\').take(backslashes));
                    out.push(c);
                    backslashes = 0;
                }
            }
        }
        out.extend(std::iter::repeat('\\').take(backslashes * 2));
        out.push('"');
    }
    out
}

/// A copy of the game this tool started. Dropping it ends the process if it
/// is still running, so a failed or interrupted check never leaves the game
/// behind.
pub struct Game {
    #[cfg(windows)]
    proc: Option<win::Process>,
    /// The game folder whose `video.txt` (and, after a watch run, key
    /// binding files) to put back.
    restore_video: Option<PathBuf>,
}

impl Game {
    pub fn start(game_dir: &Path, launch: &Launch) -> io::Result<Game> {
        let exe = exe(game_dir);
        if !exe.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("the game is not at {}", exe.display()),
            ));
        }
        #[cfg(windows)]
        {
            // Every game this tool starts has a window, whose size the game
            // saves in `video.txt` (HM-269: quiet ones too), so the player's
            // own copy is put back when the last copy closes.
            save_video_settings(game_dir)?;
            if let View::Watch { .. } = launch.view {
                save_key_settings(game_dir)?;
            }
            let restore_video = Some(game_dir.to_path_buf());
            let cmdline = command_line(&exe, &launch.args());
            let desktop = launch.view.is_quiet().then_some(DESKTOP);
            // A watch window opens without taking the focus.
            let show = (!launch.view.is_quiet()).then_some(win::SW_SHOWNOACTIVATE);
            let proc = win::Process::start(&exe, &cmdline, exe.parent().unwrap(), desktop, show)?;
            if let View::Watch {
                window: Some(rect), ..
            } = launch.view
            {
                let pid = proc.id;
                std::thread::spawn(move || win::keep_window_at(pid, rect));
            }
            Ok(Game {
                proc: Some(proc),
                restore_video,
            })
        }
        #[cfg(not(windows))]
        {
            let _ = launch;
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the game only runs on Windows",
            ))
        }
    }

    pub fn id(&self) -> Option<u32> {
        #[cfg(windows)]
        return self.proc.as_ref().map(|p| p.id);
        #[cfg(not(windows))]
        None
    }

    /// Whether the process is still running.
    pub fn alive(&mut self) -> bool {
        #[cfg(windows)]
        return self.proc.as_ref().is_some_and(|p| p.running());
        #[cfg(not(windows))]
        false
    }

    /// Waits up to `timeout` for the game to exit by itself (after `quit`),
    /// then ends it. Returns true if it exited by itself.
    pub fn wait_or_kill(&mut self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        while Instant::now() < end {
            if !self.alive() {
                self.end();
                return true;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        self.end();
        false
    }

    /// Ends the process if it still runs, and frees its handles.
    fn end(&mut self) {
        #[cfg(windows)]
        if let Some(p) = self.proc.take() {
            p.kill_and_close();
        }
        if let Some(dir) = self.restore_video.take() {
            let _ = restore_video_settings(&dir);
            let _ = restore_key_settings(&dir);
        }
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        self.end();
    }
}

#[cfg(windows)]
mod win {
    //! The Windows calls std doesn't offer: starting a process on another
    //! desktop (`STARTUPINFOW.lpDesktop`), and finding and placing the game's
    //! window in watch mode.

    use std::ffi::c_void;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use std::time::{Duration, Instant};

    use crate::view::Rect;

    type Handle = *mut c_void;

    #[repr(C)]
    struct StartupInfoW {
        cb: u32,
        reserved: *mut u16,
        desktop: *mut u16,
        title: *mut u16,
        x: u32,
        y: u32,
        x_size: u32,
        y_size: u32,
        x_count_chars: u32,
        y_count_chars: u32,
        fill_attribute: u32,
        flags: u32,
        show_window: u16,
        cb_reserved2: u16,
        reserved2: *mut u8,
        std_input: Handle,
        std_output: Handle,
        std_error: Handle,
    }

    #[repr(C)]
    struct ProcessInformation {
        process: Handle,
        thread: Handle,
        process_id: u32,
        thread_id: u32,
    }

    const STARTF_USESTDHANDLES: u32 = 0x0000_0100;
    const STARTF_USESHOWWINDOW: u32 = 0x0000_0001;
    /// The first `ShowWindow` of a watch-mode game shows its window without
    /// activating it, so it doesn't take the focus as it starts.
    pub const SW_SHOWNOACTIVATE: u16 = 4;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const GENERIC_ALL: u32 = 0x1000_0000;
    const WAIT_TIMEOUT: u32 = 0x0000_0102;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateProcessW(
            application: *const u16,
            command_line: *mut u16,
            process_attributes: *const c_void,
            thread_attributes: *const c_void,
            inherit_handles: i32,
            creation_flags: u32,
            environment: *const c_void,
            current_directory: *const u16,
            startup_info: *const StartupInfoW,
            process_information: *mut ProcessInformation,
        ) -> i32;
        fn WaitForSingleObject(handle: Handle, millis: u32) -> u32;
        fn TerminateProcess(handle: Handle, exit_code: u32) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetCurrentThreadId() -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn CreateDesktopW(
            name: *const u16,
            device: *const u16,
            devmode: *const c_void,
            flags: u32,
            desired_access: u32,
            security: *const c_void,
        ) -> Handle;
        fn CloseDesktop(desktop: Handle) -> i32;
        fn SetProcessDPIAware() -> i32;
        fn SystemParametersInfoW(action: u32, param: u32, out: *mut c_void, flags: u32) -> i32;
        fn EnumWindows(callback: extern "system" fn(Handle, isize) -> i32, param: isize) -> i32;
        fn GetWindowThreadProcessId(window: Handle, process_id: *mut u32) -> u32;
        fn IsWindowVisible(window: Handle) -> i32;
        fn GetWindow(window: Handle, cmd: u32) -> Handle;
        fn GetWindowRect(window: Handle, rect: *mut WinRect) -> i32;
        fn GetForegroundWindow() -> Handle;
        fn SetForegroundWindow(window: Handle) -> i32;
        fn AttachThreadInput(attach: u32, to: u32, on: i32) -> i32;
        fn ShowWindowAsync(window: Handle, cmd: i32) -> i32;
        fn SetWindowPos(
            window: Handle,
            after: Handle,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            flags: u32,
        ) -> i32;
        #[cfg(test)]
        fn SetThreadDesktop(desktop: Handle) -> i32;
    }

    /// Tests only: moves this thread to desktop `name`, so window calls see
    /// that desktop's windows (the desktop is never shown).
    #[cfg(test)]
    pub fn use_desktop(name: &str) -> io::Result<()> {
        let n = wide(name);
        let h = unsafe { CreateDesktopW(n.as_ptr(), null(), null(), 0, GENERIC_ALL, null()) };
        if h.is_null() || unsafe { SetThreadDesktop(h) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Tests only: where the process's main window is.
    #[cfg(test)]
    pub fn window_rect(pid: u32) -> Option<Rect> {
        main_window(pid).and_then(rect_of)
    }

    #[repr(C)]
    #[derive(Default)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    const SPI_GETWORKAREA: u32 = 0x0030;
    const GW_OWNER: u32 = 4;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;

    /// The main screen's work area, in real pixels (the tool marks itself
    /// DPI-aware first, so the sizes match what the game uses).
    pub fn work_area() -> Option<Rect> {
        let mut r = WinRect::default();
        let ok = unsafe {
            SetProcessDPIAware();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut WinRect as *mut c_void, 0)
        };
        (ok != 0 && r.right > r.left && r.bottom > r.top).then(|| Rect {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        })
    }

    fn rect_of(window: Handle) -> Option<Rect> {
        let mut r = WinRect::default();
        (unsafe { GetWindowRect(window, &mut r) } != 0).then(|| Rect {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        })
    }

    struct Search {
        pid: u32,
        best: Handle,
        best_area: i64,
    }

    extern "system" fn visit(window: Handle, param: isize) -> i32 {
        let search = unsafe { &mut *(param as *mut Search) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
        if pid == search.pid
            && unsafe { IsWindowVisible(window) } != 0
            && unsafe { GetWindow(window, GW_OWNER) }.is_null()
        {
            if let Some(r) = rect_of(window) {
                let area = r.w as i64 * r.h as i64;
                if area > search.best_area {
                    search.best = window;
                    search.best_area = area;
                }
            }
        }
        1
    }

    /// The process's largest visible top-level window on this thread's
    /// desktop.
    fn main_window(pid: u32) -> Option<Handle> {
        let mut search = Search {
            pid,
            best: null_mut(),
            best_area: 0,
        };
        unsafe { EnumWindows(visit, &mut search as *mut Search as isize) };
        (!search.best.is_null()).then_some(search.best)
    }

    /// Moves the process's main window to `rect` if it has one and it is not
    /// there yet. Returns whether it found a window.
    pub fn place_window(pid: u32, rect: Rect) -> bool {
        let Some(w) = main_window(pid) else {
            return false;
        };
        if rect_of(w) != Some(rect) {
            unsafe {
                SetWindowPos(
                    w,
                    null_mut(),
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
        }
        true
    }

    /// How long after the game's window appears it may not keep the focus:
    /// the game brings itself to the front as it starts (a watch run saw
    /// each copy do it 1 to 4 s after it started, HM-24). Later the windows
    /// are left alone, so the tester can bring them to the front.
    const START_FOCUS_GUARD: Duration = Duration::from_secs(15);

    /// Waits for the game's window (up to 3 minutes), moves it to `rect`,
    /// and keeps it there for 30 s after it first appears, as the game may
    /// move or resize it again while it starts. Until [`START_FOCUS_GUARD`]
    /// has passed, if the game takes the focus it is given back to the
    /// window that had it.
    pub fn keep_window_at(pid: u32, rect: Rect) {
        unsafe { SetProcessDPIAware() };
        let start = Instant::now();
        let mut found: Option<Instant> = None;
        let mut before = unsafe { GetForegroundWindow() };
        while start.elapsed() < Duration::from_secs(180) {
            if place_window(pid, rect) && found.is_none() {
                found = Some(Instant::now());
            }
            if found.map_or(true, |t| t.elapsed() < START_FOCUS_GUARD) {
                let fg = unsafe { GetForegroundWindow() };
                if !fg.is_null() && pid_of(fg) == pid {
                    if !before.is_null() && pid_of(before) != pid {
                        give_focus_back(fg, before);
                    }
                } else if !fg.is_null() {
                    before = fg;
                }
            }
            if found.is_some_and(|t| t.elapsed() > Duration::from_secs(30)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn pid_of(window: Handle) -> u32 {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
        pid
    }

    /// Brings `to` back to the front after the game's window `from` took
    /// the focus. Windows refuses a plain `SetForegroundWindow` from a
    /// process that isn't in front, so this thread shares the game window's
    /// input state for the call, and minimizes and re-shows the game's
    /// window if that is refused too.
    fn give_focus_back(from: Handle, to: Handle) {
        unsafe {
            let theirs = GetWindowThreadProcessId(from, null_mut());
            let ours = GetCurrentThreadId();
            let attached = theirs != 0 && AttachThreadInput(ours, theirs, 1) != 0;
            SetForegroundWindow(to);
            if attached {
                AttachThreadInput(ours, theirs, 0);
            }
            if GetForegroundWindow() == from {
                // Refused anyway: minimizing the game's window makes Windows
                // activate the window below it, and showing it again
                // without activating it leaves the focus there.
                ShowWindowAsync(from, SW_MINIMIZE);
                ShowWindowAsync(from, SW_SHOWNOACTIVATE_CMD);
            }
        }
    }

    const SW_MINIMIZE: i32 = 6;
    const SW_SHOWNOACTIVATE_CMD: i32 = SW_SHOWNOACTIVATE as i32;

    fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain(Some(0)).collect()
    }

    pub struct Process {
        pub id: u32,
        process: Handle,
        desktop: Option<Handle>,
    }

    impl Process {
        /// Starts `exe` with `command_line` (which starts with the exe),
        /// with no standard input or output, on `desktop` (created if
        /// needed; `None` = this desktop), and with `show` as the first
        /// show command of its window (`None`: the program's own).
        pub fn start(
            exe: &Path,
            command_line: &str,
            dir: &Path,
            desktop: Option<&str>,
            show: Option<u16>,
        ) -> io::Result<Process> {
            let mut desktop_name = desktop.map(wide);
            let desktop_handle = match &desktop_name {
                Some(name) => {
                    // Opens the desktop if it exists already.
                    let h = unsafe {
                        CreateDesktopW(name.as_ptr(), null(), null(), 0, GENERIC_ALL, null())
                    };
                    if h.is_null() {
                        return Err(io::Error::last_os_error());
                    }
                    Some(h)
                }
                None => None,
            };
            let exe_w = wide(exe);
            let mut cmd_w = wide(command_line);
            let dir_w = wide(dir);
            let si = StartupInfoW {
                cb: std::mem::size_of::<StartupInfoW>() as u32,
                reserved: null_mut(),
                desktop: desktop_name
                    .as_mut()
                    .map(|n| n.as_mut_ptr())
                    .unwrap_or(null_mut()),
                title: null_mut(),
                x: 0,
                y: 0,
                x_size: 0,
                y_size: 0,
                x_count_chars: 0,
                y_count_chars: 0,
                fill_attribute: 0,
                // No standard handles: the game writes start-up lines (with
                // the Steam ID in them) there. The check reads VConsole.
                flags: STARTF_USESTDHANDLES
                    | if show.is_some() {
                        STARTF_USESHOWWINDOW
                    } else {
                        0
                    },
                show_window: show.unwrap_or(0),
                cb_reserved2: 0,
                reserved2: null_mut(),
                std_input: null_mut(),
                std_output: null_mut(),
                std_error: null_mut(),
            };
            let mut pi = ProcessInformation {
                process: null_mut(),
                thread: null_mut(),
                process_id: 0,
                thread_id: 0,
            };
            let ok = unsafe {
                CreateProcessW(
                    exe_w.as_ptr(),
                    cmd_w.as_mut_ptr(),
                    null(),
                    null(),
                    0,
                    DETACHED_PROCESS,
                    null(),
                    dir_w.as_ptr(),
                    &si,
                    &mut pi,
                )
            };
            if ok == 0 {
                let err = io::Error::last_os_error();
                if let Some(h) = desktop_handle {
                    unsafe { CloseDesktop(h) };
                }
                return Err(err);
            }
            unsafe { CloseHandle(pi.thread) };
            Ok(Process {
                id: pi.process_id,
                process: pi.process,
                desktop: desktop_handle,
            })
        }

        pub fn running(&self) -> bool {
            unsafe { WaitForSingleObject(self.process, 0) == WAIT_TIMEOUT }
        }

        pub fn kill_and_close(self) {
            unsafe {
                if self.running() {
                    TerminateProcess(self.process, 1);
                    WaitForSingleObject(self.process, 10_000);
                }
                CloseHandle(self.process);
                if let Some(d) = self.desktop {
                    CloseDesktop(d);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_copies_are_told_by_novr() {
        let exe = r#""C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx\game\bin\win64\hlvr.exe""#;
        assert!(is_desktop_copy(&format!(
            "{exe} -novr -console -vconsole -vconport 29010 -novid"
        )));
        assert!(!is_desktop_copy(&format!(
            "{exe} -vr -console -vconsole -vconport 29000 -novid"
        )));
        // Steam's own launch: VR, no console link.
        assert!(!is_desktop_copy(&format!("{exe} -vr")));
        assert!(!is_desktop_copy(&format!("{exe} +map -novrx")));
    }

    /// Live: with copies of the game running, their command lines are read.
    #[test]
    #[ignore]
    fn running_command_lines_live() {
        let lines = running_command_lines();
        assert_eq!(lines.len(), running_pids().len(), "{lines:?}");
        for l in &lines {
            println!("desktop={} {}", is_desktop_copy(l), l.contains("hlvr.exe"));
        }
    }

    #[test]
    fn tasklist_pids() {
        let out = "\"hlvr.exe\",\"18016\",\"Console\",\"1\",\"941,356 K\"\r\n\
                   \"HLVR.EXE\",\"32512\",\"Console\",\"1\",\"1,075,672 K\"\r\n";
        assert_eq!(parse_tasklist_pids(out), [18016, 32512]);
        let none = "INFO: No tasks are running which match the specified criteria.\r\n";
        assert!(parse_tasklist_pids(none).is_empty());
    }

    /// HM-269: a quiet game gets a tiny window (on the hidden desktop), never
    /// `-nowindow`, which made it write a crash file at every start.
    #[test]
    fn quiet_launch_has_a_tiny_window_and_no_sound() {
        let a = Launch {
            port: 29000,
            view: View::Quiet,
        }
        .args_with(false);
        assert_eq!(
            a,
            [
                "-novr",
                "-console",
                "-vconsole",
                "-vconport",
                "29000",
                "-novid",
                "-windowed",
                "-w",
                "64",
                "-h",
                "36",
                "-nosound"
            ]
        );
    }

    /// HM-65: for pictures, a quiet game draws into a window (on the hidden
    /// desktop), still with no sound and no input options of watch mode.
    #[test]
    fn quiet_window_launch_draws_without_sound() {
        let a = Launch {
            port: 29000,
            view: View::Quiet,
        }
        .args_with(true);
        let line = a.join(" ");
        assert!(line.contains("-windowed -w 960 -h 540"), "{line}");
        assert!(a.iter().any(|s| s == "-nosound"));
        assert!(
            !a.iter().any(|s| s == "-nowindow" || s.starts_with('+')),
            "{line}"
        );
    }

    #[test]
    fn shown_launch_keeps_window_and_sound() {
        let a = Launch {
            port: 29001,
            view: View::Watch {
                window: None,
                sound: true,
            },
        }
        .args();
        assert!(a.contains(&"29001".to_string()));
        assert!(!a.iter().any(|s| s == "-nowindow" || s == "-nosound"));
        assert!(
            !a.iter()
                .any(|s| s.starts_with("+map") || s.starts_with("+addon_play")),
            "no +map: {a:?}"
        );
    }

    #[test]
    fn watch_launch_sets_the_window_size_and_mutes_later_copies() {
        let a = Launch {
            port: 29002,
            view: View::Watch {
                window: Some(Rect {
                    x: 960,
                    y: 0,
                    w: 960,
                    h: 540,
                }),
                sound: false,
            },
        }
        .args();
        let line = a.join(" ");
        assert!(line.contains("-windowed -w 960 -h 540"), "{line}");
        assert!(a.iter().any(|s| s == "-nosound"));
        assert!(!a.iter().any(|s| s == "-nowindow"));
        // The game ignores the tester's mouse and keyboard (HM-24).
        assert!(
            line.contains("+mouse_disableinput 1 +cl_mouseenable 0 +unbindall"),
            "{line}"
        );
    }

    #[test]
    fn quiet_launch_leaves_input_and_keys_alone() {
        let line = Launch {
            port: 29000,
            view: View::Quiet,
        }
        .args()
        .join(" ");
        assert!(!line.contains("unbindall"), "{line}");
        assert!(!line.contains("mouse"), "{line}");
    }

    #[test]
    fn key_settings_are_saved_once_and_put_back() {
        if already_running() {
            return; // restoring waits for the game to close
        }
        let dir = std::env::temp_dir().join(format!("hlamp-keys-test-{}", std::process::id()));
        let cfg = video_settings(&dir).parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&cfg).unwrap();
        let own = cfg.join("user_keys_0_slot0.vcfg");
        let other = cfg.join("machine.vcfg");
        std::fs::write(&own, "player's own").unwrap();
        std::fs::write(&other, "not a key file").unwrap();
        save_key_settings(&dir).unwrap();
        std::fs::write(&own, "unbound by copy 1").unwrap();
        // A second copy must not save the changed file over the player's own.
        save_key_settings(&dir).unwrap();
        let added = cfg.join("user_keys_1_slot0.vcfg");
        std::fs::write(&added, "made by the run").unwrap();
        std::fs::write(&other, "changed").unwrap();
        assert!(restore_key_settings(&dir).unwrap());
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "player's own");
        assert!(!added.exists(), "a key file the run made is removed");
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "changed");
        assert!(!key_settings_backup(&dir).exists());
        assert!(
            !restore_key_settings(&dir).unwrap(),
            "nothing left to restore"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn video_settings_are_saved_once_and_put_back() {
        if already_running() {
            return; // restoring waits for the game to close
        }
        let dir = std::env::temp_dir().join(format!("hlamp-video-test-{}", std::process::id()));
        let file = video_settings(&dir);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "player's own").unwrap();
        save_video_settings(&dir).unwrap();
        std::fs::write(&file, "changed by copy 1").unwrap();
        // A second copy must not save the changed file over the player's own.
        save_video_settings(&dir).unwrap();
        std::fs::write(&file, "changed by copy 2").unwrap();
        assert!(restore_video_settings(&dir).unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "player's own");
        assert!(!video_settings_backup(&dir).exists());
        assert!(
            !restore_video_settings(&dir).unwrap(),
            "nothing left to restore"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn command_line_quotes_only_what_needs_it() {
        let exe = Path::new(r"C:\Program Files (x86)\game\hlvr.exe");
        let args: Vec<String> = ["-novr", "a b", "", r#"say "hi""#, r"dir\"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            command_line(exe, &args),
            r#""C:\Program Files (x86)\game\hlvr.exe" -novr "a b" "" "say \"hi\"" dir\"#
        );
        assert_eq!(
            command_line(exe, &["with space\\".to_string()]),
            r#""C:\Program Files (x86)\game\hlvr.exe" "with space\\""#
        );
    }

    #[test]
    fn a_missing_game_is_a_clear_error() {
        let err = Game::start(
            Path::new("Z:/no/such/game"),
            &Launch {
                port: 29000,
                view: View::Quiet,
            },
        )
        .err()
        .unwrap();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        assert!(err.to_string().contains("hlvr.exe"));
    }

    /// A hidden desktop of this test's own (HM-247). The tests used the
    /// checks' `hlamp_check` desktop, which other tests and a real quiet run
    /// open and close at the same time: a process started while another one
    /// let go of the desktop failed with "Access is denied", and a window
    /// started then never showed up.
    #[cfg(windows)]
    fn own_desktop(test: &str) -> String {
        format!("hlamp_test_{}_{test}", std::process::id())
    }

    /// Starting a real process on a hidden desktop, and ending it.
    #[cfg(windows)]
    #[test]
    fn starts_and_ends_a_process_on_the_hidden_desktop() {
        let desktop = own_desktop("start");
        let exe = PathBuf::from(std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()))
            .join("System32")
            .join("ping.exe");
        let cmd = command_line(&exe, &["-n".into(), "30".into(), "127.0.0.1".into()]);
        let p =
            win::Process::start(&exe, &cmd, exe.parent().unwrap(), Some(&desktop), None).unwrap();
        assert!(p.id > 0);
        assert!(p.running());
        p.kill_and_close();
    }

    /// Placing a real window, on a hidden desktop so nobody sees it.
    #[cfg(windows)]
    #[test]
    fn places_a_window_where_the_layout_says() {
        let exe = PathBuf::from(std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()))
            .join("System32")
            .join("charmap.exe");
        if !exe.is_file() {
            return;
        }
        let desktop = own_desktop("place");
        std::thread::spawn(move || {
            win::use_desktop(&desktop).unwrap();
            let cmd = command_line(&exe, &[]);
            let p = win::Process::start(&exe, &cmd, exe.parent().unwrap(), Some(&desktop), None)
                .unwrap();
            let want = Rect {
                x: 123,
                y: 77,
                w: 640,
                h: 360,
            };
            let end = Instant::now() + Duration::from_secs(15);
            let mut got = None;
            while Instant::now() < end {
                if win::place_window(p.id, want) {
                    std::thread::sleep(Duration::from_millis(300));
                    got = win::window_rect(p.id);
                    if got == Some(want) {
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            p.kill_and_close();
            assert_eq!(got, Some(want));
        })
        .join()
        .unwrap();
    }
}
