//! A fake game for the bot tests: a fake console that plays the addon
//! (avatars drawn exactly where they are sent, no smoothing; the local
//! player's pose 30 times a second; `setpos` moves the player).

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use fake_console::FakeConsole;
use hlamp_app::ADDON_VERSION;
use hlamp_check::protocol;
use hlamp_net::{Pose, Transform};

/// A game at the main menu whose addon draws avatars exactly where they are
/// sent and prints the local player's pose 30 times a second.
pub struct FakeGame {
    pub fake: Arc<FakeConsole>,
    stop: Arc<AtomicBool>,
}

#[derive(Default)]
struct GameState {
    map: Option<String>,
    running: bool,
    avatars: BTreeMap<u8, (String, Option<Pose>)>,
    /// The local player's eyes.
    head: [f32; 3],
    /// Ignore `setpos` (a game where it needs cheats).
    stuck: bool,
}

fn read_transform(w: &[&str], i: &mut usize) -> Option<Option<Transform>> {
    if w.get(*i) == Some(&"-") {
        *i += 1;
        return Some(None);
    }
    let v: Vec<f32> = w
        .get(*i..*i + 6)?
        .iter()
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    *i += 6;
    Some(Some(Transform {
        pos: [v[0], v[1], v[2]],
        ang: [v[3], v[4], v[5]],
    }))
}

impl FakeGame {
    pub fn start() -> FakeGame {
        FakeGame::start_with(false)
    }

    /// `stuck`: `setpos` does nothing.
    pub fn start_with(stuck: bool) -> FakeGame {
        let state = Arc::new(Mutex::new(GameState {
            head: [10.0, 20.0, 64.0],
            stuck,
            ..GameState::default()
        }));
        let st = state.clone();
        let fake = FakeConsole::builder()
            .buffered(["Player has joined the game"])
            .respond(move |cmd| {
                let mut s = st.lock().unwrap();
                let w: Vec<&str> = cmd.split_whitespace().collect();
                let arg = |i: usize| w.get(i).copied().unwrap_or("");
                match arg(0) {
                    "addon_enable" => Some(vec![format!("Addon '{}' enabled", arg(1))]),
                    "addon_play" => {
                        s.map = Some(arg(1).to_string());
                        s.running = false;
                        s.avatars.clear();
                        Some(vec!["Player has joined the game".to_string()])
                    }
                    "ent_create" if cmd.contains("hlamp_main") => {
                        let map = s.map.clone()?;
                        s.running = true;
                        Some(vec![format!("HLAMP 3 HELLO version={ADDON_VERSION} map={map}")])
                    }
                    "hlamp_ping" if s.running => {
                        let map = s.map.clone().unwrap_or_default();
                        Some(vec![format!("HLAMP 3 PONG id={} map={map}", arg(1))])
                    }
                    "hlamp_add" if s.running => {
                        let slot: u8 = arg(1).parse().ok()?;
                        s.avatars.insert(slot, (arg(2).to_string(), None));
                        Some(vec![format!("HLAMP 3 SLOT slot={slot} state=added name={}", arg(2))])
                    }
                    "hlamp_remove" if s.running => {
                        let slot: u8 = arg(1).parse().ok()?;
                        let what = if s.avatars.remove(&slot).is_some() { "removed" } else { "missing" };
                        Some(vec![format!("HLAMP 3 SLOT slot={slot} state={what}")])
                    }
                    "hlamp_pose" if s.running => {
                        let mut i = 1;
                        while i < w.len() {
                            let slot: u8 = w[i].parse().ok()?;
                            i += 1;
                            let head = read_transform(&w, &mut i)??;
                            let left = read_transform(&w, &mut i)?;
                            let right = read_transform(&w, &mut i)?;
                            if let Some(a) = s.avatars.get_mut(&slot) {
                                a.1 = Some(Pose { seq: 0, head, left, right, ..Default::default() });
                            }
                        }
                        Some(vec![])
                    }
                    // setpos sets the origin; the eyes are 64 units above it,
                    // and the player drops to the floor (the pair check lifts
                    // it 4 units).
                    "setpos" => {
                        let v: Vec<f32> = w[1..].iter().filter_map(|x| x.parse().ok()).collect();
                        if v.len() == 3 && !s.stuck {
                            s.head = [v[0], v[1], v[2] + 64.0 - 4.0];
                        }
                        Some(vec![])
                    }
                    "hlamp_dump" if s.running => {
                        let mut out = Vec::new();
                        for (slot, (name, pose)) in &s.avatars {
                            let t = |x: Option<&Transform>| protocol::format_transform(x);
                            out.push(format!(
                                "HLAMP 3 AVATAR slot={slot} name={name} ok=1 head={} left={} right={}",
                                t(pose.as_ref().map(|p| &p.head)),
                                t(pose.as_ref().and_then(|p| p.left.as_ref())),
                                t(pose.as_ref().and_then(|p| p.right.as_ref())),
                            ));
                        }
                        out.push(format!("HLAMP 3 DUMP count={}", s.avatars.len()));
                        Some(out)
                    }
                    _ => None,
                }
            })
            .start()
            .unwrap();
        let fake = Arc::new(fake);
        let stop = Arc::new(AtomicBool::new(false));
        let (f, st, stop2) = (fake.clone(), state, stop.clone());
        thread::spawn(move || {
            let mut seq = 0;
            while !stop2.load(Ordering::SeqCst) {
                let (running, h) = {
                    let s = st.lock().unwrap();
                    (s.running, s.head)
                };
                if running {
                    seq += 1;
                    let _ = f.print(&format!(
                        "HLAMP 3 POSE seq={seq} vr=0 head={:.2},{:.2},{:.2},0.00,90.00,0.00 left=none right=none",
                        h[0], h[1], h[2]
                    ));
                }
                thread::sleep(Duration::from_millis(33));
            }
        });
        FakeGame { fake, stop }
    }
}

impl Drop for FakeGame {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
