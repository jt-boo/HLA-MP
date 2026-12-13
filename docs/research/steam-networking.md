# Steam networking, lobbies and the App ID question

history: see crates/steam/README.md

Research for P-1 (see `docs/projects/P-1.md`), ticket HM-3. Desk research only:
nothing here initialised the Steam API or ran anything under the user's Steam
account. Keep this doc current: HM-7 (the App ID probe) should correct it with
what it measures.

## How to read the source tags

Same tags as `docs/research/hla-modding.md`:

- **[game]**: read from the installed game's own files, read-only, on
  2026-12-09 (strings found with `grep -a`, file versions from Windows). Proves
  a name *exists* in this build, not how it behaves.
- **[docs]**: Valve's Steamworks documentation, crate docs and community
  knowledge, **from memory**. This session had no web access (fetches were
  refused), so none of it was re-checked. Treat it as leads. Pages to re-check
  once web access is allowed:
  - Steamworks "Steam Networking" overview and "Steam Datagram Relay"
    (https://partner.steamgames.com/doc/features/multiplayer/networking,
    https://partner.steamgames.com/doc/features/multiplayer/steamdatagramrelay).
  - `ISteamNetworkingSockets`, `ISteamNetworkingMessages`,
    `ISteamNetworkingUtils` API pages
    (https://partner.steamgames.com/doc/api/ISteamNetworkingSockets, ...).
  - Matchmaking and lobbies
    (https://partner.steamgames.com/doc/features/multiplayer/matchmaking) and
    `ISteamMatchmaking` / `ISteamFriends` API pages.
  - Rich presence (https://partner.steamgames.com/doc/features/enhancedrichpresence).
  - `SteamAPI_Init` / `steam_api.h` and "Initialization and shutdown"
    (https://partner.steamgames.com/doc/sdk/api).
  - Steamworks SDK redistribution terms (the Steamworks SDK Access Agreement,
    https://partner.steamgames.com/documentation/sdk_access_agreement).
  - steamworks-rs (https://github.com/Noxime/steamworks-rs,
    https://crates.io/crates/steamworks, https://docs.rs/steamworks).
  - Valve's open-source GameNetworkingSockets
    (https://github.com/ValveSoftware/GameNetworkingSockets).
- **[untested]**: a belief or inference nobody has run yet. The list at the
  end says how HM-7 can test each one.

## Summary

- **Steam Networking with SDR** gives P2P connections addressed by Steam ID,
  relayed through Valve's servers, with no port forwarding and no IP addresses
  shown. For P2P it is believed to be available to every Steam app with no
  per-app setup. [docs, untested]
- **Lobbies and invites** (`ISteamMatchmaking`, `ISteamFriends`) do the
  "host, friends join" flow. They belong to whatever App ID the process
  initialised with, and Steam's "Join game" launches *that app's* executable
  when the friend isn't already running it. That last point matters more for
  the App ID choice than networking does. [docs]
- **Rust:** the `steamworks` crate (steamworks-rs, MIT OR Apache-2.0) covers
  everything we need. It ships Valve's `steam_api64.dll`, which we put next to
  our exe; Valve's SDK terms allow that, but it is Valve's licence, not an open
  one. [docs, untested]
- **App ID 546560 (Half-Life: Alyx)** probably *can* be used by a second
  process while the game runs (launchers do this), and the game itself ships an
  SDR-capable networking library. But it has side effects (status, playtime,
  "game already running", friends' "Join game" launching HLA itself) and it is
  Valve's app, used without Valve's say. **HM-7's probe: it works.** Init,
  the relay network and a private lobby all worked from our own process with
  the game closed, running, or started afterwards, and the game kept working.
  See "Probe results (HM-7)". [tested]
- **Fallbacks, best first:** Source SDK Base 2013 Multiplayer (243750, free,
  the App ID Source mods use), then Spacewar (480, Valve's shared test app).
  A third option, our own App ID through Steam Direct, is noted for later.

## What the game install already tells us

- `game/bin/win64/steam_api64.dll`: file version 10.87.46.89, 319,128 bytes.
  Interface versions inside it include `SteamClient023`, `SteamUser023`,
  `SteamFriends018`, `SteamMatchMaking009`, `SteamNetworkingSockets013`,
  `SteamNetworkingMessages002`, `SteamNetworkingUtils004`,
  `STEAMAPPS_INTERFACE_VERSION009`. So the game was built against a recent
  Steamworks SDK (1.5x or later; the exact SDK number isn't in the file).
  [game]
- Its own error text: "No appID found. Either launch the game from Steam, or
  put the file steam_appid.txt containing the correct appID in your game
  folder." That is the standard SDK init path (see point 4). [game]
- `game/bin/win64/steamnetworkingsockets.dll` (3.5 MB) is shipped next to it,
  with strings such as "SDR functionality is available.", "SDR client %s" and
  "SDR connection to hosted dedicated server". `engine2.dll` has `sdr_port`;
  `client.dll` has `steamdatagram_login`. So the game's own networking is
  SteamNetworkingSockets with SDR support built in. [game] Whether Valve turned
  on relay access for App ID 546560 is not provable from files. [untested]
- `engine2.dll` contains `SteamAppId`, `SteamGameId` and `InitSteamAppId`
  (the environment variables Steam sets when it launches a game), and lobby
  strings such as `sv_allow_lobby_connect_only`, `sv_hosting_lobby`,
  `NETWORK_DISCONNECT_REJECT_NOLOBBY`. Source 2's own multiplayer code knows
  about Steam lobbies, even though Half-Life: Alyx is single-player. [game]
- No `steam_appid.txt` is in the game folder. Installed apps in this Steam
  library: 228980 (Steamworks Common Redistributables), 250820 (SteamVR),
  546560 (Half-Life: Alyx), 993090 (Lossless Scaling), plus Wardogs.
  **Source SDK Base 2013 Multiplayer (243750) is not installed.** [game]
- KCOM never used Steam at all (direct WebSocket over IP). [KCOM]

## 1. Steam Networking and the Steam Datagram Relay

### How P2P with relays works [docs]

- Two APIs sit on the same transport:
  - **`ISteamNetworkingSockets`**: connection-oriented.
    `CreateListenSocketP2P(virtualPort)` on the host, `ConnectP2P(identity,
    virtualPort)` on the client, then `SendMessageToConnection` /
    `ReceiveMessagesOnConnection` (or a poll group for many connections).
    Connection state changes arrive as `SteamNetConnectionStatusChangedCallback_t`.
  - **`ISteamNetworkingMessages`**: connectionless-looking, UDP-like.
    `SendMessageToUser(identity, data, flags, channel)` and
    `ReceiveMessagesOnChannel(channel)`; the session is made on first send and
    the receiver accepts it in `SteamNetworkingMessagesSessionRequest_t`.
    Simplest to use; it is the replacement for the old `ISteamNetworking`
    `SendP2PPacket` API.
- Peers are addressed by `SteamNetworkingIdentity` (a Steam ID), never an IP.
  Steam's servers do the signalling (telling each side how to reach the other).
- Messages can be reliable or unreliable (`k_nSteamNetworkingSend_Reliable`,
  `_Unreliable`, `_NoNagle`, `_NoDelay`), up to about 512 KB reliable each.
  Unreliable is right for head/hand poses; reliable for world events. [docs]
- **SDR**: traffic goes from each player to a nearby Valve relay and across
  Valve's backbone. Players never learn each other's IPs, and neither needs an
  open port. Where both sides allow it, the library can also try a direct
  NAT-punched (ICE) route, and falls back to the relays. Which route it picks
  by default (for example ICE only between friends) is a config value
  (`k_ESteamNetworkingConfig_P2P_Transport_ICE_Enable`). [docs, untested]
- `ISteamNetworkingUtils::InitRelayNetworkAccess()` should be called early,
  so the relay ping data is ready before the first connection;
  `GetRelayNetworkStatus` says when it is. [docs]
- Lag and bandwidth: the relays add a little latency compared with a direct
  route, usually small. Bandwidth for 10 players' poses plus world events is
  well within normal game use. [docs, untested]

### Is SDR available to any App ID? [docs, untested]

- Valve's SDR page (from memory) splits two uses:
  - **P2P through the relays**: available to all Steam games, free, no setup
    with Valve. Spacewar (480) tutorials (for example the Mirror /
    FizzySteamworks and Facepunch.Steamworks samples) rely on this working for
    any app.
  - **Hosted dedicated servers behind SDR** (servers in Valve's data centres,
    or game servers with SDR addresses): needs Valve to enable it for the app.
    We don't need this.
- So SDR is expected to work under 546560, 243750 and 480 alike. For 546560
  the game's own `steamdatagram_login` / SDR strings make it even likelier
  that the app has a network config. HM-7 must still prove it: a P2P message
  between two Steam accounts under each candidate App ID.

## 2. Lobbies and friends-list invites

### Lobbies (`ISteamMatchmaking`) [docs]

- `CreateLobby(type, maxMembers)` -> `LobbyCreated_t`, then
  `LobbyEnter_t`. Types: `k_ELobbyTypePrivate` (invite only),
  `k_ELobbyTypeFriendsOnly`, `k_ELobbyTypePublic`, `k_ELobbyTypeInvisible`.
  Up to 250 members, far more than our 10.
- The creator is the owner (`GetLobbyOwner`); if they leave, Steam picks a new
  owner. For us the owner is the host.
- Lobby data: `SetLobbyData(key, value)` / `GetLobbyData`, plus per-member
  data. Use it for our protocol version, the map, and a marker key
  (`hlamp=1`) so we never mix with other users of the same App ID.
- Joining: `JoinLobby(id)` -> `LobbyEnter_t`. Members come and go via
  `LobbyChatUpdate_t`; data changes via `LobbyDataUpdate_t`.
  `SendLobbyChatMsg` exists but is not a game channel; game traffic goes over
  Steam Networking to the owner's Steam ID.
- Finding lobbies: `AddRequestLobbyListStringFilter` + `RequestLobbyList`
  (scoped to the App ID). We mostly won't need a browser: friends join through
  invites.

### Invites and "Join game" [docs]

- `InviteUserToLobby(lobby, friend)` sends an invite directly;
  `ISteamFriends::ActivateGameOverlayInviteDialog(lobby)` opens the Steam
  overlay's invite list. **The overlay only appears inside a process Steam has
  hooked**, which a plain desktop window may not be. [untested]
- When a friend accepts an invite, or clicks "Join game" on the friends list:
  - if they are already running the App ID, their process gets
    `GameLobbyJoinRequested_t` (lobby id + friend);
  - if not, **Steam launches the App ID's own executable** with
    `+connect_lobby <lobbyid>` on the command line.
- Rich presence: `ISteamFriends::SetRichPresence("connect", "<string>")` makes
  "Join game" appear for friends even without a lobby; accepting gives the
  running process `GameRichPresenceJoinRequested_t` with that string, or
  launches the app with the string on its command line. The text friends see
  (`steam_display`) needs localisation tokens uploaded by the app's owner, so
  under an App ID we don't own we only get the default "Playing <app name>".
  [docs]
- Lobby, invite and "Join game" only work between users who both run the same
  App ID, and Steam checks the joiner owns (or can run) that app. [docs]

### What that means for us

- The host's app creates a friends-only lobby, sets `connect` rich presence,
  and listens on a P2P socket. Friends join via invite or the friends list; our
  app reads the owner's Steam ID from the lobby and connects with
  `ConnectP2P`. Every joiner should have our app running first, because
  "launch the app" means the App ID's executable, not ours (see points 4 and 5).
  [docs, untested]

## 3. Rust options

### steamworks-rs (the `steamworks` crate) [docs, untested]

- Repository `Noxime/steamworks-rs`, crates `steamworks` (safe wrapper) and
  `steamworks-sys` (bindgen bindings). Licence: **MIT OR Apache-2.0** for the
  Rust code. HM-7 used **`steamworks` 0.13.1 / `steamworks-sys` 0.13.0**
  from crates.io (needs Rust 1.80 or newer). It builds and links with the
  GNU toolchain (`x86_64-pc-windows-gnu`) against the `steam_api64.lib` the
  crate bundles; no MSVC and no Steamworks login needed. [tested]
- Covers what we need: `Client::init()` / `init_app(AppId)`,
  `run_callbacks()`, `matchmaking()` (create/join lobby, lobby data, lobby
  list), `friends()` (rich presence, overlay invite dialog, callbacks for
  `GameLobbyJoinRequested`), `networking_messages()`,
  `networking_sockets()` and `networking_utils()` (relay init). Some newer
  functions may be missing; `steamworks-sys` exposes the raw flat API for
  those.
- `init_app(id)` sets the App ID from code (it writes the `SteamAppId`
  environment variable for the process before init), so no `steam_appid.txt`
  is needed. [docs, untested]
- Callbacks are delivered only when `run_callbacks()` is called, so the app
  needs one thread or loop that pumps it every frame-ish (for example every
  10-20 ms).
- Building needs the Steamworks SDK headers and libraries; `steamworks-sys`
  ships the needed parts of the SDK inside the crate (its `lib/steam`
  folder), so no Steamworks partner login is needed to build.

### Other options [docs]

- **Raw `steamworks-sys`** or our own bindgen over `steam_api_flat.h`: more
  work, only worth it if the crate lacks something.
- **Valve's GameNetworkingSockets (open source, BSD-3-Clause)**: the same
  socket API without Steam, but **no SDR relays** (it can do P2P with ICE and
  our own signalling/STUN/TURN). Useful only for the direct-IP test transport
  the plan mentions, and even that can be plain UDP or TCP.
- Wrappers in other languages (Facepunch.Steamworks, Steamworks.NET) prove the
  API surface but don't help a Rust app.

### Shipping `steam_api64.dll` [docs, untested]

- The DLL must sit next to our exe (or on the DLL search path). It must be the
  version our bindings were built for: the interface version strings (for
  example `SteamNetworkingSockets012` vs `013`) must match what the Steam
  client still offers, which it does for old versions too.
- Valve's Steamworks SDK Access Agreement lets developers redistribute the
  SDK's redistributable binaries with their application. It is Valve's
  licence, not an open-source one; our repo should say so, and keep the DLL
  out of our own licence. Re-check the exact wording.
- We must **not** copy the game's own `steam_api64.dll`: the plan's rule is
  that no game files are copied or redistributed. Use the one from the SDK
  (via `steamworks-sys`).

## 4. The App ID question: 546560 from a second process

### How a process picks its App ID [docs]

`SteamAPI_Init` (or `SteamAPI_InitEx` / `SteamAPI_InitFlat` in newer SDKs)
finds the App ID in this order:

1. the `SteamAppId` environment variable (Steam sets it, with `SteamGameId`,
   when it launches a game: the game's `engine2.dll` reads both [game]);
2. a `steam_appid.txt` file in the current working folder (meant for
   development);
3. otherwise it fails with the "No appID found" message quoted above [game].

`SteamAPI_RestartAppIfNecessary(appid)` exists to force a launch through
Steam; we wouldn't call it. Init then asks the running Steam client to attach
this process to that App ID, and **fails if the logged-in user doesn't own the
app** (or can't run it). Everyone playing HLA-MP owns 546560, so ownership is
not a problem there. [docs]

### Two processes on one App ID [docs, untested]

- Steam does allow several processes on one App ID: launchers that init the
  Steam API and then start the real game are common, and both stay attached.
  A Rust app calling `init_app(546560)` while `hlvr.exe` runs **does**
  succeed, and so does starting `hlvr.exe` while the Rust app is attached
  (HM-7, below). [tested]
- Expected side effects (the ones HM-7 could not measure without a second
  account or watching the Steam window are still open):
  - **Status and playtime**: Steam shows "Playing Half-Life: Alyx" and counts
    playtime while *any* attached process runs. Our app running alone (before
    the game starts, or after it closes) would count as HLA playtime and show
    the user as in-game.
  - **"Game already running"**: if our app starts first, clicking Play on HLA
    in the library may only focus the "running" app or say it's already
    running, instead of launching the game. Our app could launch the game
    itself (`steam://rungameid/546560`) or start in the other order. Unknown.
  - **Steam Cloud and the overlay**: Cloud sync of HLA saves runs when the app
    "exits", which may wait until our process also exits. The overlay attaches
    to the game, not to our window.
  - **Join game from the friends list**: a friend who isn't running anything
    yet gets **`hlvr.exe +connect_lobby <id>`** launched by Steam. The engine
    knows Steam lobbies (the `NOLOBBY` / `sv_allow_lobby_connect_only`
    strings) and may try to connect itself and fail. And when both our app and
    the game are attached, which process gets `GameLobbyJoinRequested_t` is
    unknown (one, the other, or both).
  - **SDR**: likely enabled (see point 1), not proven.
- Not a technical point, but the user's call: 546560 is Valve's app. Using it
  for our own lobbies and relay traffic is not something Valve has offered
  mods, and the Steamworks terms are written for an app's own developer. It is
  the nicest for players (nothing extra to install, status reads "Playing
  Half-Life: Alyx"), and the grey area is the cost.

## 5. Fallbacks, best first

### a) Source SDK Base 2013 Multiplayer (App ID 243750) [docs, untested]

- A free Valve tool app that any Steam user can add to their library. Source
  2013 mods (sourcemods) run under it: their `gameinfo.txt` says
  `SteamAppId 243750`, so Steam shows them as "Playing Source SDK Base 2013
  Multiplayer" (or the mod's name for some). The ticket says FiveM shows
  "playing Source SDK" the same way; that is the ticket's claim and unchecked
  here.
- Players need the **licence** (adding it to the library); whether Steam also
  needs it **installed** before `SteamAPI_Init` under 243750 works is unknown.
  It is a few GB if installing is required. `steam://install/243750` opens
  Steam's install dialog. [untested]
- SDR P2P: expected to work (open to all apps). Lobbies and invites: work per
  app, so all players must use 243750. Other mods share its lobby list, which
  our `hlamp=1` filter handles.
- Friends-list "Join game" when our app isn't running launches the Source SDK
  Base's `hl2.exe +connect_lobby`, which is useless; so again, players start
  our app first. Rich presence text is the default only.
- The user's HLA playtime and status are untouched (status reads "Source SDK
  Base 2013 Multiplayer" while our app runs, and the game itself still shows
  HLA when it runs, so friends may see both flip). [untested]

### b) Spacewar, Valve's test App ID 480 [docs]

- Every Steam user can init with 480 without owning anything; SDR P2P and
  lobbies work and are what most Steamworks tutorials use. Status reads
  "Playing Spacewar".
- The lobby list is shared with every developer testing on 480, so filter
  hard (`hlamp=1` plus our protocol version). Fine for development and for
  HM-7's first probe; Valve means it for testing, not for shipping.

### c) Our own App ID (later, for the user to weigh) [docs]

- Steam Direct costs a fee per app (USD 100 when last known) and needs a store
  page and Valve's review. It would give us our own name in the friends list,
  rich presence text, "Join game" launching *our* app, and clean terms. Shipping
  it as a free tool that requires HLA is how some mods do it. Not needed to
  start; worth asking once m2 works.

### Recommendation (for the user to decide)

Build against a configurable App ID (a setting). HM-7's probe showed 546560
works, so it is the default; 480 stays for tests, and 243750 is the fallback
only if the side effects or the grey area become a problem (the user decides
that).
Whatever is chosen, players start the HLA-MP app first, and our app (not
Steam's "Join game" launch) opens the game.

## Probe results (HM-7)

`crates/steam-probe` (`hlamp-steam-probe`) is a small Rust program that starts
the Steam API as **546560 only** (no other App ID was tried), polls
`GetRelayNetworkStatus` after `InitRelayNetworkAccess()` until it is
"current" (or fails, 30 s limit), creates a **private** lobby for 2 (nobody
invited, never listed), sets and reads back `hlamp=probe`, and leaves it. With
`--game` it first starts the game the way `hlamp-check` does (`-novr
-vconsole`) and, before and after each step, checks the game process is
alive and answers `echo` over VConsole. With `--game-after` it attaches to
Steam first and then starts the game. See `crates/README.md` for how to run it.

It ran on 2026-12-10 on the tester's PC (Windows 11, Steam running and signed
in, game build id 26446291), with the game window shown (`--show`) so the
run could be watched. All three cases passed. `<steamid>` below replaces the
account's Steam ID, which the Steam API itself prints on init. [tested]

### Game closed

```
probe: mode: Alone
probe: steam: starting the Steam API as App ID 546560
Setting breakpad minidump AppID = 546560
SteamInternal_SetMinidumpSteamID:  Caching Steam ID:  <steamid> [API loaded no]
probe: steam: init OK
probe: steam: running as App ID 546560
probe: steam: owns the app: true, build id 26446291
probe: steam: signed-in user has a Steam ID: true (not shown)
probe: [    0 ms] relay: overall Ok(Attempting), network config Ok(Attempting), any relay Ok(Waiting), pinging true, "Attempt #1 to fetch config (only-if-cached) from https://api.steampowered.com/ISteamApps/GetSDRConfig/v1?appid=546560"
probe: [  252 ms] relay: overall Ok(Attempting), network config Ok(Attempting), any relay Ok(Waiting), pinging true, "Attempt #2 to fetch config from https://api.steampowered.com/ISteamApps/GetSDRConfig/v1?appid=546560"
probe: [  456 ms] relay: overall Ok(Attempting), network config Ok(Current), any relay Ok(Attempting), pinging true, "Performing ping measurement"
probe: [ 6036 ms] relay: overall Ok(Current), network config Ok(Current), any relay Ok(Current), pinging false, "OK.  Relays: 25 valid, 1 great, 4 good+, 13 ok+, 6 ignored"
probe: relay: AVAILABLE after 6036 ms
probe: lobby: created a private lobby in 229 ms; members 1, I own it: true, set data: true, read back: Some("probe")
probe: lobby: left it
probe: steam: shut down
PASS: App ID 546560: init, relay and lobby all worked
```

### Game running first (`--game`)

```
probe: mode: GameFirst
probe: started the game (shown)
probe: game main menu is up (6s after start)
probe: before: game process alive, console answers
probe: steam: starting the Steam API as App ID 546560
Setting breakpad minidump AppID = 546560
SteamInternal_SetMinidumpSteamID:  Caching Steam ID:  <steamid> [API loaded no]
probe: steam: init OK
probe: after_init: game process alive, console answers
probe: steam: running as App ID 546560
probe: steam: owns the app: true, build id 26446291
probe: steam: signed-in user has a Steam ID: true (not shown)
probe: [    0 ms] relay: overall Ok(Attempting), network config Ok(Attempting), any relay Ok(Waiting), pinging true, "Attempt #1 to fetch config (only-if-cached) from https://api.steampowered.com/ISteamApps/GetSDRConfig/v1?appid=546560"
probe: [   54 ms] relay: overall Ok(Attempting), network config Ok(Current), any relay Ok(Attempting), pinging true, "Performing ping measurement"
probe: [ 6397 ms] relay: overall Ok(Current), network config Ok(Current), any relay Ok(Current), pinging false, "OK.  Relays: 25 valid, 1 great, 4 good+, 15 ok+, 6 ignored"
probe: relay: AVAILABLE after 6397 ms
probe: lobby: created a private lobby in 154 ms; members 1, I own it: true, set data: true, read back: Some("probe")
probe: lobby: left it
probe: while_attached: game process alive, console answers
probe: steam: shut down
probe: after_shutdown: game process alive, console answers
probe: closed the game
PASS: App ID 546560: init, relay and lobby all worked
```

### Probe first, then the game (`--game-after`)

```
probe: mode: GameAfter
probe: steam: starting the Steam API as App ID 546560
Setting breakpad minidump AppID = 546560
SteamInternal_SetMinidumpSteamID:  Caching Steam ID:  <steamid> [API loaded no]
probe: steam: init OK
probe: steam: running as App ID 546560
probe: steam: owns the app: true, build id 26446291
probe: steam: signed-in user has a Steam ID: true (not shown)
probe: [    0 ms] relay: overall Ok(Attempting), network config Ok(Attempting), any relay Ok(Waiting), pinging true, "Attempt #1 to fetch config (only-if-cached) from https://api.steampowered.com/ISteamApps/GetSDRConfig/v1?appid=546560"
probe: [  101 ms] relay: overall Ok(Attempting), network config Ok(Attempting), any relay Ok(Waiting), pinging true, "Attempt #2 to fetch config from https://api.steampowered.com/ISteamApps/GetSDRConfig/v1?appid=546560"
probe: [  155 ms] relay: overall Ok(Attempting), network config Ok(Current), any relay Ok(Attempting), pinging true, "Performing ping measurement"
probe: [ 5788 ms] relay: overall Ok(Current), network config Ok(Current), any relay Ok(Current), pinging false, "OK.  Relays: 25 valid, 1 great, 4 good+, 12 ok+, 6 ignored"
probe: relay: AVAILABLE after 5788 ms
probe: lobby: created a private lobby in 167 ms; members 1, I own it: true, set data: true, read back: Some("probe")
probe: lobby: left it
probe: starting the game while the probe is attached to Steam
probe: started the game (shown)
probe: game main menu is up (6s after start)
probe: game_started_second: game process alive, console answers
probe: steam: shut down
probe: after_shutdown: game process alive, console answers
probe: closed the game
PASS: App ID 546560: init, relay and lobby all worked
```

### What it shows

- **Init:** `init_app(546560)` succeeds from our own exe in every order. No
  `steam_appid.txt` was needed (the crate sets `SteamAppId`).
- **Relays:** Steam fetches the SDR config for `appid=546560` and the relay
  network is "current" (usable) in about 6 seconds, the same with or without
  the game. So SDR is enabled for 546560.
- **Lobby:** a private lobby is created in under a quarter of a second, with
  lobby data that reads back. Creating lobbies under 546560 works.
- **The game:** it reached its main menu and kept answering its console
  before, during and after our process was attached, and after our process
  let go of Steam. Starting `hlvr.exe` while our process was attached worked
  normally (no "already running" problem for a direct start).
- **Not measured here** (need a second account, or someone watching Steam):
  what the friends list shows while only our app runs, whether that counts as
  playtime, what Steam's own Play button does while our app is attached, P2P
  traffic between two players, invites and "Join game". Those belong to m2.

## One account: lobby, join code and transport (HM-14)

HM-14 built the Steam side of the session (`crates/steam`, crate
`hlamp-steam`, see its README) and ran `hlamp-steam-try` with one Steam
account on one PC, App ID 546560, game closed: one process ran `host`, a
second process ran `join` with the code the first wrote. Run twice, same
result both times. Output, with the Steam ID and per-run details left out:

```
host: steam: init OK
host: relays: available after 6091 ms
host: lobby: friends-only lobby made; join code 1NH-ZXPE; members 1; data hlamp=Some("1")
join: steam: init OK
join: relays: available after 5737 ms
join: joining lobby 1NH-ZXPE
join: lobby: joined; 1 members; host's session version 1; host is this same account: true
join: session: disconnected                      (after the 20 s connect timeout)
join: steam: session with the host: ClosedByPeer
join: steam: messages that came back from this account's own Steam ID: 40
host: 0 player(s) joined
```

What one account can and can't do:

- **Can:** start Steam as 546560 in two processes at once, reach the relays
  in each (about 6 s), make a **friends-only** lobby, write and read lobby
  data, and **join it by code from a second process** (Steam answers "joined"
  at once; the member count stays 1, since the account is already in it).
  The joiner reads the session version and the host's Steam ID from the
  lobby data correctly. [tested]
- **Join codes are short:** both lobbies had ids whose top 32 bits are
  `0x01860000` (universe Public, type Chat, lobby flags), so the code is the
  low 32 bits in 7 characters (`1NH-ZXPE`). [tested]
- **Can't: P2P between two processes on the same account.** Steam Networking
  Messages addresses a Steam ID, and a message to your **own** Steam ID is
  delivered back to the **sending process** over a local "pipe"
  (`csteamnetworkingmessages.cpp` asserts "Unlinking connection in state 1"
  for each pipe in the joiner's own output). The joiner received all 40 of
  its own hellos; the host process received nothing. So same-account traffic
  never reaches the other process, and never touches the relays. Real
  traffic between two players is proven only at the m2 gate, with a friend.
  [tested]
- **Not tried** (each reaches another person, so it asks first): sending a
  real invite, a public lobby. Whether an accepted invite reaches our process
  (`GameLobbyJoinRequested`, `hlamp-steam-try join --invite`) or launches the
  game with `+connect_lobby` is checked at the gate.

## What we still need to test

Items 1, 3 (in part) and 5 were done by HM-7 for 546560 (above), and HM-14
did the one-account half of 6 and 7 (above: P2P to yourself stays in your
own process); the rest are for m2. Every item needs the user's go-ahead first, because it
initialises the Steam API under their account (P-1 decision). Items marked "two accounts" need a
second Steam account or a friend. Each one names the App ID(s) to try:
480, 243750 and 546560.

1. **Init works**: a tiny Rust probe (`steamworks` crate) calls
   `init_app(id)` and prints the user's Steam ID and `GetAppID()`, for each
   App ID: with HLA closed, and with `hlvr.exe` running. Record any errors.
2. **Steam's behaviour with two processes on 546560**: what the friends list
   shows, whether playtime counts while only the probe runs, and whether
   clicking Play on HLA while the probe runs launches the game, focuses it, or
   says "already running". Then the reverse order (game first, then probe).
3. **Game unaffected**: with the probe attached to 546560, the game still
   launches into VR (or `-novr`), the overlay works in the game, and saves
   still sync to Steam Cloud when both exit (check the save's timestamp).
4. **243750 needs what**: does init under 243750 work with the app only added
   to the library, or only once installed? (Use `steam://install/243750` and
   cancel the download to test "licence only".)
5. **Relay ready**: `InitRelayNetworkAccess()` then poll
   `GetRelayNetworkStatus` until "available" (or a failure reason), per App ID.
6. **P2P message over SDR** (two accounts): one probe listens with
   `ISteamNetworkingMessages`, the other sends to its Steam ID; round trip
   both ways, reliable and unreliable, and print the connection info
   (relayed or direct, ping). Per App ID.
7. **Lobby and invite** (two accounts): host creates a friends-only lobby with
   `hlamp=1`, invites the other; the other accepts from the Steam friends UI.
   Which process receives `GameLobbyJoinRequested_t` when (a) only the probe
   runs, (b) the probe and HLA both run under 546560, (c) nothing runs
   (what Steam launches, with what command line).
8. **Rich presence connect**: set `connect`, check the friend sees "Join game"
   and what it does in the same three cases.
9. **Shipping**: confirm the `steamworks` crate's current version, its SDK
   version and the `steam_api64.dll` it ships, and re-read the SDK
   redistribution terms (web access needed).
10. **Re-check the [docs] claims** in this file once web access is allowed,
    starting with "SDR P2P is open to every app" and the launch-on-join
    behaviour.

## Open questions this doc leaves

- Which App ID to ship with: 546560 works (HM-7); the plan uses it as a
  setting. The "Join game" launch and Valve's terms are the open points.
- Whether the in-game half (VScript) should see Steam at all: it can't call
  the Steam API from Lua, so all Steam work stays in the Rust app, and the
  game only sees VConsole. [game, untested]
