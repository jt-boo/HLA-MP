//! The Steam side, over the `steamworks` crate (cargo feature `steam`).
//!
//! [`Steam::init`] starts the Steam API as an App ID (Half-Life: Alyx's by
//! default, see [`crate::lobby::app_id`]). Then:
//! - [`Steam::wait_relays`] waits until the relay network is usable;
//! - [`Steam::host_lobby`] makes a friends-only lobby, writes the
//!   [`LobbyInfo`] into it and gives its join code;
//! - [`Steam::join_code`] / [`Steam::join_lobby`] join one and read the
//!   host from it;
//! - [`Steam::host_transport`] / [`Steam::client_transport`] give the
//!   [`MessagesTransport`] over Steam Networking Messages;
//! - [`Steam::invites`] gives the lobbies of Steam invites the player
//!   accepted while our app runs.
//!
//! Steam IDs are never printed by this module.

use std::collections::HashSet;
use std::io;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use steamworks::networking_messages::NetworkingMessages;
use steamworks::networking_types::{NetworkingAvailability, NetworkingIdentity, SendFlags};
use steamworks::{CallbackHandle, Client, GameLobbyJoinRequested, LobbyId, LobbyType, SteamId};

use crate::code;
use crate::lobby::LobbyInfo;
use crate::messages::{MessagesTransport, Wire};

/// The most players a lobby takes ([`hlamp_net::MAX_PLAYERS`]).
const LOBBY_SIZE: u32 = hlamp_net::MAX_PLAYERS as u32;

/// A started Steam API.
pub struct Steam {
    client: Client,
    app: u32,
    invites: Option<(CallbackHandle, Receiver<u64>)>,
}

/// A lobby this process is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lobby {
    pub id: u64,
}

impl Lobby {
    /// Its join code.
    pub fn code(&self) -> String {
        code::encode(self.id)
    }
}

impl Steam {
    /// Starts the Steam API as `app`. Steam must be running and signed in.
    pub fn init(app: u32) -> Result<Steam, String> {
        let client = Client::init_app(app).map_err(|e| format!("Steam did not start: {e}"))?;
        Ok(Steam {
            client,
            app,
            invites: None,
        })
    }

    /// The App ID this runs as.
    pub fn app_id(&self) -> u32 {
        self.app
    }

    /// The `steamworks` client, for anything not wrapped here.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// The signed-in player's Steam ID.
    pub fn my_id(&self) -> u64 {
        self.client.user().steam_id().raw()
    }

    /// Runs Steam callbacks for `time`.
    pub fn pump(&self, time: Duration) {
        let end = Instant::now() + time;
        loop {
            self.client.run_callbacks();
            if Instant::now() >= end {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Asks for the relay network and waits until it is usable. Returns how
    /// long that took.
    pub fn wait_relays(&self, timeout: Duration) -> Result<Duration, String> {
        let net = self.client.networking_utils();
        net.init_relay_network_access();
        let start = Instant::now();
        loop {
            self.client.run_callbacks();
            let s = net.detailed_relay_network_status();
            match s.availability() {
                Ok(NetworkingAvailability::Current) => return Ok(start.elapsed()),
                Err(e) => {
                    return Err(format!(
                        "the relay network is not available ({e:?}): {}",
                        s.debugging_message()
                    ))
                }
                _ => {}
            }
            if start.elapsed() >= timeout {
                return Err(format!(
                    "the relay network was not ready within {}s: {}",
                    timeout.as_secs(),
                    s.debugging_message()
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Waits for a Steam call result sent to `rx`.
    fn wait<T>(&self, rx: &Receiver<T>, timeout: Duration, what: &str) -> Result<T, String> {
        let start = Instant::now();
        loop {
            self.client.run_callbacks();
            if let Ok(v) = rx.try_recv() {
                return Ok(v);
            }
            if start.elapsed() >= timeout {
                return Err(format!(
                    "no answer from Steam to {what} within {}s",
                    timeout.as_secs()
                ));
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    /// Makes a friends-only lobby with our [`LobbyInfo`] in it. Friends can
    /// see it on the friends list; nobody else can find it.
    pub fn host_lobby(&self, timeout: Duration) -> Result<Lobby, String> {
        let mm = self.client.matchmaking();
        let (tx, rx) = mpsc::channel();
        mm.create_lobby(LobbyType::FriendsOnly, LOBBY_SIZE, move |r| {
            let _ = tx.send(r);
        });
        let id = self
            .wait(&rx, timeout, "making a lobby")?
            .map_err(|e| format!("Steam refused to make a lobby: {e}"))?;
        for (k, v) in LobbyInfo::ours(self.my_id()).to_pairs() {
            if !mm.set_lobby_data(id, k, &v) {
                mm.leave_lobby(id);
                return Err(format!("could not write \"{k}\" into the lobby"));
            }
        }
        Ok(Lobby { id: id.raw() })
    }

    /// Joins the lobby a join code names and reads its host.
    pub fn join_code(
        &self,
        join_code: &str,
        timeout: Duration,
    ) -> Result<(Lobby, LobbyInfo), String> {
        let id = code::decode(join_code).map_err(|e| e.to_string())?;
        self.join_lobby(id, timeout)
    }

    /// Joins a lobby by id and reads its host. Leaves it again if it is not
    /// a game we can join.
    pub fn join_lobby(&self, id: u64, timeout: Duration) -> Result<(Lobby, LobbyInfo), String> {
        let mm = self.client.matchmaking();
        let (tx, rx) = mpsc::channel();
        mm.join_lobby(LobbyId::from_raw(id), move |r| {
            let _ = tx.send(r);
        });
        let lobby = self.wait(&rx, timeout, "joining the lobby")?.map_err(|_| {
            "Steam could not join that lobby (gone, full, or not a friend's)".to_string()
        })?;
        let info = LobbyInfo::read(|k| mm.lobby_data(lobby, k));
        match info {
            Ok(info) => Ok((Lobby { id: lobby.raw() }, info)),
            Err(e) => {
                mm.leave_lobby(lobby);
                Err(e.to_string())
            }
        }
    }

    /// Leaves a lobby (a host's lobby goes away when its last member leaves).
    pub fn leave(&self, lobby: Lobby) {
        self.client
            .matchmaking()
            .leave_lobby(LobbyId::from_raw(lobby.id));
        self.pump(Duration::from_millis(200));
    }

    /// Opens Steam's overlay dialog for inviting friends to `lobby`. The
    /// player picks who gets an invite; nothing is sent without that. Needs
    /// the Steam overlay, which our own process may not have: then nothing
    /// shows.
    pub fn invite_dialog(&self, lobby: Lobby) {
        self.client
            .friends()
            .activate_invite_dialog(LobbyId::from_raw(lobby.id));
    }

    /// The signed-in player's Steam name, as friends see it.
    pub fn my_name(&self) -> String {
        self.client.friends().name()
    }

    /// How many are in a lobby.
    pub fn members(&self, lobby: Lobby) -> usize {
        self.client
            .matchmaking()
            .lobby_member_count(LobbyId::from_raw(lobby.id))
    }

    /// The lobby data key `key`, as Steam has it now ("" if not set).
    pub fn lobby_data(&self, lobby: Lobby, key: &str) -> Option<String> {
        self.client
            .matchmaking()
            .lobby_data(LobbyId::from_raw(lobby.id), key)
    }

    /// Lobbies of Steam invites the player accepted (or "Join game" on a
    /// friend) while this app runs. Steam sends them to our process only if
    /// it runs as the same App ID as the friend's lobby.
    pub fn invites(&mut self) -> &Receiver<u64> {
        if self.invites.is_none() {
            let (tx, rx) = mpsc::channel();
            let handle = self
                .client
                .register_callback(move |r: GameLobbyJoinRequested| {
                    let _ = tx.send(r.lobby_steam_id.raw());
                });
            self.invites = Some((handle, rx));
        }
        &self.invites.as_ref().unwrap().1
    }

    /// A host's transport: Steam IDs in `lobby` may connect.
    pub fn host_transport(&self, lobby: Lobby) -> MessagesTransport<SteamWire> {
        let wire = SteamWire::new(&self.client, Allowed::LobbyMembers(lobby.id));
        let allowed = wire.allowed.clone();
        MessagesTransport::host(wire, move |id| allowed.lock().unwrap().contains(&id))
    }

    /// A client's transport to the host with Steam ID `host`.
    pub fn client_transport(&self, host: u64, timeout: Duration) -> MessagesTransport<SteamWire> {
        MessagesTransport::client(
            SteamWire::new(&self.client, Allowed::Only(host)),
            host,
            timeout,
        )
    }
}

/// Whose session requests a [`SteamWire`] accepts.
enum Allowed {
    /// Members of this lobby, re-read on every receive.
    LobbyMembers(u64),
    /// One Steam ID (a client's host).
    Only(u64),
}

/// Steam Networking Messages as a [`Wire`]. Messages travel over Steam's
/// relays; Steam sets up a session the first time two Steam IDs exchange
/// messages.
pub struct SteamWire {
    client: Client,
    msgs: NetworkingMessages,
    who: Allowed,
    allowed: Arc<Mutex<HashSet<u64>>>,
    failed: Arc<Mutex<Vec<u64>>>,
    last_failure: Arc<Mutex<Option<String>>>,
    me: u64,
    from_self: usize,
}

impl SteamWire {
    fn new(client: &Client, who: Allowed) -> SteamWire {
        let msgs = client.networking_messages();
        let allowed = Arc::new(Mutex::new(HashSet::new()));
        let failed = Arc::new(Mutex::new(Vec::new()));
        let last_failure = Arc::new(Mutex::new(None));
        {
            let allowed = allowed.clone();
            msgs.session_request_callback(move |req| {
                let id = req.remote().steam_id().map(|s| s.raw());
                if id.is_some_and(|id| allowed.lock().unwrap().contains(&id)) {
                    req.accept();
                } else {
                    req.reject();
                }
            });
        }
        {
            let failed = failed.clone();
            let last = last_failure.clone();
            msgs.session_failed_callback(move |info| {
                *last.lock().unwrap() = Some(format!("{:?}", info.end_reason()));
                if let Some(id) = info.identity_remote().and_then(|i| i.steam_id()) {
                    failed.lock().unwrap().push(id.raw());
                }
            });
        }
        let wire = SteamWire {
            client: client.clone(),
            msgs,
            who,
            allowed,
            failed,
            last_failure,
            me: client.user().steam_id().raw(),
            from_self: 0,
        };
        wire.refresh_allowed();
        wire
    }

    fn refresh_allowed(&self) {
        let set: HashSet<u64> = match self.who {
            Allowed::Only(id) => [id].into(),
            Allowed::LobbyMembers(lobby) => self
                .client
                .matchmaking()
                .lobby_members(LobbyId::from_raw(lobby))
                .into_iter()
                .map(|s| s.raw())
                .collect(),
        };
        *self.allowed.lock().unwrap() = set;
    }

    /// How many messages came back from our own Steam ID. Steam delivers a
    /// message sent to yourself to your own process (a loopback "pipe"),
    /// not to another process signed in to the same account.
    pub fn from_self(&self) -> usize {
        self.from_self
    }

    /// Why the last session failed, as Steam put it.
    pub fn last_failure(&self) -> Option<String> {
        self.last_failure.lock().unwrap().clone()
    }

    /// Steam's view of the session with `who`: its state and, if it ended,
    /// why. For logs.
    pub fn session_state(&self, who: u64) -> String {
        let id = NetworkingIdentity::new_steam_id(SteamId::from_raw(who));
        let (state, info, _) = self.msgs.get_session_connection_info(&id);
        match info.and_then(|i| i.end_reason()) {
            Some(end) => format!("{state:?}, ended: {end:?}"),
            None => format!("{state:?}"),
        }
    }
}

impl Wire for SteamWire {
    fn send(&mut self, to: u64, channel: u32, data: &[u8], reliable: bool) -> io::Result<()> {
        let flags = if reliable {
            SendFlags::RELIABLE_NO_NAGLE
        } else {
            SendFlags::UNRELIABLE_NO_NAGLE
        } | SendFlags::AUTO_RESTART_BROKEN_SESSION;
        let id = NetworkingIdentity::new_steam_id(SteamId::from_raw(to));
        self.msgs
            .send_message_to_user(id, flags, data, channel)
            .map_err(|e| io::Error::other(format!("Steam send failed: {e}")))
    }

    fn receive(&mut self, channel: u32) -> Vec<(u64, Vec<u8>)> {
        self.refresh_allowed();
        self.client.run_callbacks();
        let mut out = Vec::new();
        loop {
            let batch = self.msgs.receive_messages_on_channel(channel, 64);
            let n = batch.len();
            for m in batch {
                if let Some(id) = m.identity_peer().steam_id() {
                    if id.raw() == self.me {
                        self.from_self += 1;
                    }
                    out.push((id.raw(), m.data().to_vec()));
                }
            }
            if n < 64 {
                break;
            }
        }
        out
    }

    fn failed(&mut self) -> Vec<u64> {
        std::mem::take(&mut *self.failed.lock().unwrap())
    }
}
