//! The launcher window (feature `gui`, on by default; Windows only): Host or
//! Join, then the status of Steam, the game and the session, the join code
//! with Copy and Invite buttons, and who is connected with their ping.
//!
//! Before a launch the host picks where to start from a drop-down list
//! ([`crate::launcher::START_MAPS`], plus the `--map` given, if another).
//!
//! Plain Win32 controls through `windows-sys`. A GUI crate such as
//! eframe/egui was tried first, but today's builds of its Windows crates
//! (`windows-link`) need `dlltool.exe` on the PATH under the GNU toolchain,
//! which a plain Rust install doesn't have; `windows-sys` 0.59 links through
//! import libraries that ship with the crate, so `cargo build` just works.
//! The window is small (a few edit boxes, buttons and lists), so native
//! controls cost little code and look like any Windows tool.
//!
//! The work runs on its own thread ([`crate::launcher::run`]); the window
//! reads [`Status`] four times a second and sends [`Cmd`]s.

use std::cell::RefCell;
use std::fs::File;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{GetStockObject, DEFAULT_GUI_FONT};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::launcher::{self, describe_players, Cmd, Plan, Reporter, Role, Status};

const ID_NAME: i32 = 101;
const ID_HOST: i32 = 102;
const ID_CODE: i32 = 103;
const ID_JOIN: i32 = 104;
const ID_WAIT_INVITE: i32 = 105;
const ID_COPY: i32 = 106;
const ID_INVITE: i32 = 107;
const ID_LEAVE: i32 = 108;
const ID_MAP: i32 = 109;
const ID_RESIN: i32 = 110;
const TIMER: usize = 1;
/// Tests only: closes the window when it fires.
const TIMER_CLOSE: usize = 2;

// Constants windows-sys keeps under features this window doesn't need.
const CF_UNICODETEXT: u32 = 13;
const EM_SETSEL: u32 = 0x00B1;
const EM_SCROLLCARET: u32 = 0x00B7;
const COLOR_BTNFACE: i32 = 15;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_SETCURSEL: u32 = 0x014E;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;
const BS_AUTOCHECKBOX: u32 = 0x0003;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// A launch the window started.
struct Running {
    status: Arc<Mutex<Status>>,
    cmds: Sender<Cmd>,
    thread: Option<JoinHandle<String>>,
}

impl Running {
    fn stop(&mut self) {
        let _ = self.cmds.send(Cmd::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The controls, by what they are for.
#[derive(Default)]
struct Controls {
    /// Shown before a launch.
    start: Vec<HWND>,
    /// Shown during one.
    running: Vec<HWND>,
    name: HWND,
    /// The host's start map (a drop-down list).
    map: HWND,
    /// The host's resin setting (HM-43): checked, everyone gets all the
    /// resin anyone finds; unchecked, whoever stores it keeps it.
    resin: HWND,
    code: HWND,
    info: HWND,
    copy: HWND,
    invite: HWND,
    leave: HWND,
    players: HWND,
    log: HWND,
}

struct Gui {
    template: Plan,
    status_log: Option<PathBuf>,
    echo: bool,
    hwnd: HWND,
    c: Controls,
    /// The map of each row of the start map list.
    maps: Vec<String>,
    run: Option<Running>,
    /// What the controls show now, so they are only rewritten on change.
    shown: (String, Vec<String>, usize, Option<String>, bool),
    /// Tests only: what the status box and the log showed when the window
    /// closed.
    last_info: String,
    last_log: String,
}

thread_local! {
    static GUI: RefCell<Option<Gui>> = const { RefCell::new(None) };
}

fn text_of(hwnd: HWND) -> String {
    // SAFETY: hwnd is one of our controls; the buffer is sized to the text.
    unsafe {
        let n = GetWindowTextLengthW(hwnd);
        let mut buf = vec![0u16; n as usize + 1];
        let got = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..got.max(0) as usize])
    }
}

fn set_text(hwnd: HWND, text: &str) {
    let w = wide(text);
    // SAFETY: w is NUL-terminated and outlives the call.
    unsafe { SetWindowTextW(hwnd, w.as_ptr()) };
}

fn show(hwnd: HWND, on: bool) {
    // SAFETY: plain call on our own control.
    unsafe { ShowWindow(hwnd, if on { SW_SHOW } else { SW_HIDE }) };
}

fn copy_to_clipboard(owner: HWND, text: &str) -> bool {
    let w = wide(text);
    // SAFETY: the clipboard is opened and closed here; the memory handed to
    // SetClipboardData is sized for `w` and owned by the system after.
    unsafe {
        if OpenClipboard(owner) == 0 {
            return false;
        }
        EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        let mut ok = false;
        if !mem.is_null() {
            let p = GlobalLock(mem) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                GlobalUnlock(mem);
                ok = !SetClipboardData(CF_UNICODETEXT, mem as _).is_null();
            }
        }
        CloseClipboard();
        ok
    }
}

impl Gui {
    /// Makes a child control at (x, y, w, h).
    #[allow(clippy::too_many_arguments)]
    fn control(
        &self,
        class: &str,
        text: &str,
        style: u32,
        ex: u32,
        rect: (i32, i32, i32, i32),
        id: i32,
    ) -> HWND {
        let (class, text) = (wide(class), wide(text));
        // SAFETY: strings are NUL-terminated and outlive the call; the
        // parent is our window.
        unsafe {
            let h = CreateWindowExW(
                ex,
                class.as_ptr(),
                text.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                rect.0,
                rect.1,
                rect.2,
                rect.3,
                self.hwnd,
                id as usize as _,
                GetModuleHandleW(null_mut()),
                null_mut(),
            );
            SendMessageW(h, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as usize, 1);
            h
        }
    }

    fn build(&mut self) {
        let label = |g: &Gui, t: &str, r| g.control("STATIC", t, 0, 0, r, 0);
        let button = |g: &Gui, t: &str, r, id| {
            g.control("BUTTON", t, WS_TABSTOP | BS_PUSHBUTTON as u32, 0, r, id)
        };
        let edit = |g: &Gui, t: &str, r, id| {
            g.control(
                "EDIT",
                t,
                WS_TABSTOP | ES_AUTOHSCROLL as u32,
                WS_EX_CLIENTEDGE,
                r,
                id,
            )
        };

        let title = label(self, "HLA-MP: co-op Half-Life: Alyx", (16, 12, 420, 20));
        // Before a launch.
        let l1 = label(self, "Your name:", (16, 44, 80, 20));
        self.c.name = edit(
            self,
            &self.template.name.clone(),
            (100, 40, 200, 24),
            ID_NAME,
        );
        let l2 = label(
            self,
            "Host: start a game and get a join code for your friends.",
            (16, 84, 420, 20),
        );
        let host = button(self, "Host a game", (16, 106, 140, 30), ID_HOST);
        self.c.resin = self.control(
            "BUTTON",
            "Everyone gets all resin found",
            WS_TABSTOP | BS_AUTOCHECKBOX,
            0,
            (166, 110, 280, 24),
            ID_RESIN,
        );
        let everyone = self.template.resin == hlamp_net::resin::Mode::Everyone;
        // SAFETY: a message to our own check box.
        unsafe {
            SendMessageW(
                self.c.resin,
                BM_SETCHECK,
                if everyone { BST_CHECKED } else { 0 },
                0,
            )
        };
        let lm = label(self, "Start at:", (16, 146, 60, 20));
        // The drop-down's height includes its open list.
        self.c.map = self.control(
            "COMBOBOX",
            "",
            WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST,
            0,
            (80, 142, 366, 200),
            ID_MAP,
        );
        let (rows, pick) = start_rows(self.template.map.as_deref());
        for (_, text) in &rows {
            let w = wide(text);
            // SAFETY: messages to our own drop-down; w outlives the call.
            unsafe { SendMessageW(self.c.map, CB_ADDSTRING, 0, w.as_ptr() as LPARAM) };
        }
        // SAFETY: as above.
        unsafe { SendMessageW(self.c.map, CB_SETCURSEL, pick, 0) };
        self.maps = rows.into_iter().map(|(m, _)| m).collect();
        let l3 = label(
            self,
            "Join: paste the join code your friend gave you.",
            (16, 192, 420, 20),
        );
        self.c.code = edit(self, "", (16, 216, 140, 24), ID_CODE);
        let join = button(self, "Join", (164, 214, 80, 28), ID_JOIN);
        let wait = button(
            self,
            "Wait for a Steam invite",
            (16, 252, 180, 30),
            ID_WAIT_INVITE,
        );
        let mut start = vec![
            l1,
            self.c.name,
            l2,
            host,
            self.c.resin,
            lm,
            self.c.map,
            l3,
            self.c.code,
            join,
            wait,
        ];
        if !self.template.vr {
            start.push(label(
                self,
                "Started with --novr: the game runs without VR.",
                (16, 296, 420, 20),
            ));
        }
        self.c.start = start;

        // During one.
        self.c.info = label(self, "", (16, 40, 430, 84));
        self.c.copy = button(self, "Copy code", (16, 128, 100, 28), ID_COPY);
        self.c.invite = button(
            self,
            "Invite friends (Steam)",
            (124, 128, 170, 28),
            ID_INVITE,
        );
        let lp = label(self, "Players (slot, name, ping):", (16, 166, 300, 20));
        // SAFETY: plain style constants.
        self.c.players = self.control(
            "LISTBOX",
            "",
            WS_VSCROLL | LBS_NOINTEGRALHEIGHT as u32 | LBS_NOSEL as u32,
            WS_EX_CLIENTEDGE,
            (16, 188, 430, 110),
            0,
        );
        self.c.leave = button(self, "Leave", (16, 306, 100, 30), ID_LEAVE);
        let ll = label(self, "Log:", (16, 344, 100, 20));
        self.c.log = self.control(
            "EDIT",
            "",
            WS_VSCROLL | ES_MULTILINE as u32 | ES_READONLY as u32 | ES_AUTOVSCROLL as u32,
            WS_EX_CLIENTEDGE,
            (16, 364, 430, 150),
            0,
        );
        self.c.running = vec![
            self.c.info,
            self.c.copy,
            self.c.invite,
            lp,
            self.c.players,
            self.c.leave,
            ll,
            self.c.log,
        ];
        let _ = title;
        self.layout();
    }

    /// Shows the controls for the current state.
    fn layout(&mut self) {
        let running = self.run.is_some();
        for &h in &self.c.start {
            show(h, !running);
        }
        for &h in &self.c.running {
            show(h, running);
        }
        if running {
            self.shown = Default::default();
            self.refresh();
        }
    }

    /// The map picked in the start map list.
    fn picked_map(&self) -> Option<String> {
        // SAFETY: a message to our own drop-down.
        let i = unsafe { SendMessageW(self.c.map, CB_GETCURSEL, 0, 0) };
        usize::try_from(i)
            .ok()
            .and_then(|i| self.maps.get(i).cloned())
    }

    /// The host's resin setting as the check box says (HM-43).
    fn picked_resin(&self) -> hlamp_net::resin::Mode {
        // SAFETY: a message to our own check box.
        let c = unsafe { SendMessageW(self.c.resin, BM_GETCHECK, 0, 0) };
        if c as usize == BST_CHECKED {
            hlamp_net::resin::Mode::Everyone
        } else {
            hlamp_net::resin::Mode::First
        }
    }

    /// Tests only: picks `map` in the start map list, as a click would.
    #[cfg(test)]
    fn pick_map(&mut self, map: &str) {
        let i = self.maps.iter().position(|m| m == map).expect("map listed");
        // SAFETY: a message to our own drop-down.
        unsafe { SendMessageW(self.c.map, CB_SETCURSEL, i, 0) };
    }

    fn start(&mut self, role: Role) {
        let mut plan = self.template.clone();
        if matches!(role, Role::Host { .. }) {
            plan.map = self.picked_map().or(plan.map);
            plan.resin = self.picked_resin();
        }
        plan.role = role;
        plan.name = text_of(self.c.name).trim().to_string();
        let file = match &self.status_log {
            Some(p) => match File::create(p) {
                Ok(f) => Some(f),
                Err(e) => {
                    self.message(&format!("Could not write {}: {e}", p.display()));
                    return;
                }
            },
            None => None,
        };
        let status = Arc::new(Mutex::new(Status::default()));
        let report = Reporter::new(status.clone(), self.echo, file);
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::spawn(move || launcher::run(plan, report, rx));
        self.run = Some(Running {
            status,
            cmds: tx,
            thread: Some(thread),
        });
        self.layout();
    }

    fn message(&self, text: &str) {
        let (t, c) = (wide(text), wide("HLA-MP"));
        // SAFETY: strings outlive the call.
        unsafe {
            MessageBoxW(
                self.hwnd,
                t.as_ptr(),
                c.as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            )
        };
    }

    fn command(&mut self, id: i32) {
        match id {
            ID_HOST => {
                let listen = crate::cli::DEFAULT_LISTEN.parse().expect("valid address");
                self.start(Role::Host { listen });
            }
            ID_JOIN => {
                let code = text_of(self.c.code).trim().to_string();
                if code.is_empty() {
                    self.message("Paste the join code first.");
                } else {
                    self.start(Role::JoinCode(code));
                }
            }
            ID_WAIT_INVITE => self.start(Role::JoinInvite),
            ID_COPY => {
                let code = self
                    .run
                    .as_ref()
                    .and_then(|r| r.status.lock().unwrap().code.clone());
                if let Some(code) = code {
                    if !copy_to_clipboard(self.hwnd, &code) {
                        self.message("Could not copy to the clipboard.");
                    }
                }
            }
            ID_INVITE => {
                if let Some(r) = &self.run {
                    let _ = r.cmds.send(Cmd::Invite);
                }
            }
            ID_LEAVE => {
                let finished = self
                    .run
                    .as_ref()
                    .is_some_and(|r| r.status.lock().unwrap().finished.is_some());
                if let Some(r) = self.run.as_mut() {
                    if finished {
                        // Back to Host / Join.
                        r.stop();
                        self.run = None;
                        self.layout();
                    } else {
                        let _ = r.cmds.send(Cmd::Stop);
                        set_text(self.c.leave, "Leaving...");
                    }
                }
            }
            _ => {}
        }
    }

    /// Brings the controls in line with the launch's status.
    fn refresh(&mut self) {
        let Some(run) = &self.run else { return };
        let st = run.status.lock().unwrap().clone();
        let mut info = format!(
            "Steam: {}\r\nGame: {}\r\nSession: {}",
            st.steam, st.game, st.session
        );
        if let Some(code) = &st.code {
            info.push_str(&format!("\r\nJoin code: {code}"));
        }
        if let Some(why) = &st.finished {
            info.push_str(&format!("\r\nEnded: {why}"));
        }
        if info != self.shown.0 {
            set_text(self.c.info, &info);
            self.shown.0 = info;
        }

        let rows: Vec<String> = if st.players.is_empty() {
            vec!["none yet".into()]
        } else {
            st.players
                .iter()
                .map(|p| describe_players(std::slice::from_ref(p)))
                .collect()
        };
        if rows != self.shown.1 {
            // SAFETY: messages to our own list box; strings outlive them.
            unsafe {
                SendMessageW(self.c.players, LB_RESETCONTENT, 0, 0);
                for r in &rows {
                    let w = wide(r);
                    SendMessageW(self.c.players, LB_ADDSTRING, 0, w.as_ptr() as LPARAM);
                }
            }
            self.shown.1 = rows;
        }

        let last = st.log.last().cloned();
        if st.log.len() != self.shown.2 || last != self.shown.3 {
            set_text(self.c.log, &st.log.join("\r\n"));
            // SAFETY: scrolls our own edit box to the end.
            unsafe {
                SendMessageW(
                    self.c.log,
                    EM_SETSEL,
                    usize::MAX >> 1,
                    (isize::MAX >> 1) as LPARAM,
                );
                SendMessageW(self.c.log, EM_SCROLLCARET, 0, 0);
            }
            self.shown.2 = st.log.len();
            self.shown.3 = last;
        }

        let has_code = st.code.is_some() && st.finished.is_none();
        show(self.c.copy, has_code);
        show(self.c.invite, has_code && st.can_invite);
        let finished = st.finished.is_some();
        if finished != self.shown.4 {
            set_text(self.c.leave, if finished { "Back" } else { "Leave" });
            self.shown.4 = finished;
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Controls send messages back while the window state is borrowed (for
    // example when their text is set); those go to the default handling.
    let handled = GUI.with(|g| {
        let Ok(mut g) = g.try_borrow_mut() else {
            return None;
        };
        let gui = g.as_mut()?;
        match msg {
            WM_COMMAND => {
                let id = (wp & 0xffff) as i32;
                let note = ((wp >> 16) & 0xffff) as u32;
                if note == BN_CLICKED {
                    gui.command(id);
                    return Some(0);
                }
                None
            }
            WM_TIMER if wp == TIMER_CLOSE => {
                gui.refresh();
                gui.last_info = text_of(gui.c.info);
                gui.last_log = text_of(gui.c.log);
                // Closed through the queue: destroying it here would run
                // WM_DESTROY while the state is still borrowed.
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                Some(0)
            }
            WM_TIMER => {
                gui.refresh();
                Some(0)
            }
            WM_DESTROY => {
                if let Some(r) = gui.run.as_mut() {
                    r.stop();
                }
                PostQuitMessage(0);
                Some(0)
            }
            _ => None,
        }
    });
    match handled {
        Some(r) => r,
        None => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// The start map list's rows (map, text) and which is picked: `given` (the
/// `--map`) if any, added at the end when it isn't one of
/// [`START_MAPS`](crate::launcher::START_MAPS), else the first.
fn start_rows(given: Option<&str>) -> (Vec<(String, String)>, usize) {
    let mut rows: Vec<(String, String)> = crate::launcher::START_MAPS
        .iter()
        .map(|(m, t)| (m.to_string(), t.to_string()))
        .collect();
    let pick = match given {
        None => 0,
        Some(m) => match rows.iter().position(|(r, _)| r == m) {
            Some(i) => i,
            None => {
                rows.push((m.to_string(), format!("{m} (given with --map)")));
                rows.len() - 1
            }
        },
    };
    (rows, pick)
}

/// Opens the window; returns when it is closed. With `start`, the template's
/// launch begins at once.
pub fn open(
    template: Plan,
    start: bool,
    status_log: Option<PathBuf>,
    echo: bool,
) -> Result<(), String> {
    run_window(template, start, status_log, echo, None).map(|_| ())
}

/// Tests only: what the hidden window does by itself.
#[allow(dead_code)]
struct Script {
    /// Closes it after this many milliseconds.
    close_after: u32,
    /// Picks this start map and clicks Host a game.
    host_at: Option<String>,
}

/// The window's life. With a `script` (tests) it is never shown, so it
/// can't take the focus, and closes by itself; returns what its status box
/// and its log said last.
fn run_window(
    template: Plan,
    start: bool,
    status_log: Option<PathBuf>,
    echo: bool,
    script: Option<Script>,
) -> Result<(String, String), String> {
    let class = wide("hlamp_launcher");
    let title = wide("HLA-MP");
    // SAFETY: standard Win32 window set-up and message loop on this thread;
    // every string outlives the call that takes it.
    unsafe {
        let inst = GetModuleHandleW(null_mut());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as usize as _,
            lpszMenuName: null_mut(),
            lpszClassName: class.as_ptr(),
        };
        // Fails harmlessly when the class is registered already (a second
        // window in one process); making the window then says if it's real.
        RegisterClassW(&wc);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            480,
            570,
            null_mut(),
            null_mut(),
            inst,
            null_mut(),
        );
        if hwnd.is_null() {
            return Err("the window could not be made".into());
        }
        let mut gui = Gui {
            template: template.clone(),
            status_log,
            echo,
            hwnd,
            c: Controls::default(),
            maps: Vec::new(),
            run: None,
            shown: Default::default(),
            last_info: String::new(),
            last_log: String::new(),
        };
        gui.build();
        GUI.with(|g| *g.borrow_mut() = Some(gui));
        if start {
            GUI.with(|g| {
                if let Some(gui) = g.borrow_mut().as_mut() {
                    gui.start(template.role.clone());
                }
            });
        }
        SetTimer(hwnd, TIMER, 250, None);
        match script {
            Some(script) => {
                #[cfg(test)]
                if let Some(map) = &script.host_at {
                    GUI.with(|g| {
                        if let Some(gui) = g.borrow_mut().as_mut() {
                            gui.pick_map(map);
                            gui.command(ID_HOST);
                        }
                    });
                }
                SetTimer(hwnd, TIMER_CLOSE, script.close_after, None);
            }
            None => {
                ShowWindow(hwnd, SW_SHOW);
            }
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let last = GUI.with(|g| g.borrow_mut().take().map(|g| (g.last_info, g.last_log)));
        Ok(last.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::Net;

    #[test]
    fn the_window_runs_a_launch_and_shows_how_it_ended() {
        // Nobody listens on port 9: the join fails (Windows retries for about
        // 2 s), and the hidden
        // window must show that in its status box.
        let plan = Plan::new(Net::Local, Role::JoinAddr("127.0.0.1:9".parse().unwrap()));
        let script = Script {
            close_after: 6000,
            host_at: None,
        };
        let (info, _) = run_window(plan, true, None, false, Some(script)).unwrap();
        assert!(
            info.contains("Ended: failed: could not reach the host"),
            "{info:?}"
        );
        assert!(info.contains("Steam: not used"), "{info:?}");
    }

    #[test]
    fn the_host_starts_at_the_map_picked_in_the_window() {
        // The local transport and a game folder that isn't one: the launch
        // says where it starts, then fails at once without starting a game.
        let mut plan = Plan::new(
            Net::Local,
            Role::Host {
                listen: "127.0.0.1:0".parse().unwrap(),
            },
        );
        plan.game_dir = Some(std::env::temp_dir().join("hlamp-no-game-here"));
        let script = Script {
            close_after: 1500,
            host_at: Some("a2_quarantine_entrance".into()),
        };
        let (info, log) = run_window(plan, false, None, false, Some(script)).unwrap();
        assert!(
            log.contains("host: starting at a2_quarantine_entrance"),
            "{log:?}"
        );
        assert!(log.contains("host: resin: everyone"), "{log:?}");
        assert!(
            info.contains("Ended: failed: the game is not in"),
            "{info:?}"
        );
    }

    #[test]
    fn the_start_map_list_offers_the_chapters_and_a_given_map() {
        let (rows, pick) = start_rows(None);
        assert_eq!(rows[pick].0, crate::launcher::DEFAULT_MAP);
        assert!(rows.iter().any(|(m, _)| m == "a2_quarantine_entrance"));
        let (rows, pick) = start_rows(Some("a2_pistol"));
        assert_eq!(rows[pick].0, "a2_pistol");
        assert_eq!(rows.len(), crate::launcher::START_MAPS.len());
        let (rows, pick) = start_rows(Some("a3_station_street"));
        assert_eq!(rows.len(), crate::launcher::START_MAPS.len() + 1);
        assert_eq!(rows[pick].0, "a3_station_street");
    }
}
