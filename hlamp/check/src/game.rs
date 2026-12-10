//! Starting and stopping Half-Life: Alyx for a check.
//!
//! The game runs without a headset with `-novr`
//! (`docs/research/testing-without-vr.md`). By default it also runs
//! **quietly**, so a check doesn't get in the way of someone using the PC:
//! - `-nosound`: no sound;
//! - `-nowindow`: no visible game window;
//! - and it is started on a **separate, hidden Windows desktop**. With
//!   `-nowindow` alone the game still owns an invisible window that takes the
//!   keyboard focus (a real run showed it as the foreground window), so keys
//!   typed elsewhere would go to it. On its own desktop it can't take the
//!   focus at all.
//!
//! VScript and VConsole work the same. `--show` in `hlamp-check` turns all
//! three off.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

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

/// How to start the game.
#[derive(Clone, Debug)]
pub struct Launch {
    /// VConsole port (`-vconport`).
    pub port: u16,
    /// No window, no sound, on a hidden desktop.
    pub quiet: bool,
}

impl Launch {
    /// The command-line options. No `+map`: the map is loaded later over
    /// VConsole with `addon_play`, because `+addon_play` on the command line
    /// loads the map without the addon.
    pub fn args(&self) -> Vec<String> {
        let mut args: Vec<String> = ["-novr", "-console", "-vconsole", "-vconport"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        args.push(self.port.to_string());
        args.push("-novid".into());
        if self.quiet {
            args.push("-nowindow".into());
            args.push("-nosound".into());
        }
        args
    }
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
            let cmdline = command_line(&exe, &launch.args());
            let desktop = launch.quiet.then_some(DESKTOP);
            let proc = win::Process::start(&exe, &cmdline, exe.parent().unwrap(), desktop)?;
            Ok(Game { proc: Some(proc) })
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
    //! desktop (`STARTUPINFOW.lpDesktop`).

    use std::ffi::c_void;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};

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
    }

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
        /// needed; `None` = this desktop).
        pub fn start(
            exe: &Path,
            command_line: &str,
            dir: &Path,
            desktop: Option<&str>,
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
                flags: STARTF_USESTDHANDLES,
                show_window: 0,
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
    fn quiet_launch_has_no_window_and_no_sound() {
        let a = Launch {
            port: 29000,
            quiet: true,
        }
        .args();
        assert_eq!(
            a,
            [
                "-novr",
                "-console",
                "-vconsole",
                "-vconport",
                "29000",
                "-novid",
                "-nowindow",
                "-nosound"
            ]
        );
    }

    #[test]
    fn shown_launch_keeps_window_and_sound() {
        let a = Launch {
            port: 29001,
            quiet: false,
        }
        .args();
        assert!(a.contains(&"29001".to_string()));
        assert!(!a.iter().any(|s| s == "-nowindow" || s == "-nosound"));
        assert!(!a.iter().any(|s| s.starts_with('+')), "no +map: {a:?}");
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
                quiet: true,
            },
        )
        .err()
        .unwrap();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        assert!(err.to_string().contains("hlvr.exe"));
    }

    /// Starting a real process on the hidden desktop, and ending it.
    #[cfg(windows)]
    #[test]
    fn starts_and_ends_a_process_on_the_hidden_desktop() {
        let exe = PathBuf::from(std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()))
            .join("System32")
            .join("ping.exe");
        let cmd = command_line(&exe, &["-n".into(), "30".into(), "127.0.0.1".into()]);
        let p = win::Process::start(&exe, &cmd, exe.parent().unwrap(), Some(DESKTOP)).unwrap();
        assert!(p.id > 0);
        assert!(p.running());
        p.kill_and_close();
    }
}
