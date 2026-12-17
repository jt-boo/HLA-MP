//! The addon's world lines and commands (console protocol 3, HM-29).
//!
//! The addon lists the shared entities of a map once it loaded
//! (`hlamp_wlist host|client`: one `WENT` line each, then `WLIST`), reports
//! what happens to them (`WGONE`, `WHP`, `WEVENT`, on the host also `WMOVE`
//! and `WSPAWN`), and takes world commands by id. See `addon/README.md`.
//!
//! On the host the addon gives each listed entity its id (its place in the
//! game's walk order) and is ready at once. On a client the app matches the
//! list to the host's and gives the ids with `hlamp_wids`, then
//! `hlamp_wready`; the addon answers `WREADY`.

use hlamp_net::matching::Local;
use hlamp_net::world::{flags, EntState, QTransform};
use hlamp_net::{Action, Transform};

use crate::protocol::{parse_transform, Tagged};

/// Longest single console command the game runs (510 characters; see
/// `docs/research/hla-modding.md`), with room to spare.
pub const MAX_COMMAND: usize = 480;

/// A listed entity, from `WENT n=<n> id=<id|-> i=<index> class=<c>
/// name=<name|-> pos=<x,y,z> [at=<x,y,z,pitch,yaw,roll>] [tied=1]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Went {
    pub n: u32,
    /// Given by the host's addon; `None` on a client until the app gives it.
    pub id: Option<u32>,
    pub index: i32,
    pub class: String,
    pub name: String,
    pub pos: [f32; 3],
    /// The host's physics props: the exact place and angles at load
    /// (`at=<x,y,z,pitch,yaw,roll>`), their first rest (HM-73).
    pub at: Option<Transform>,
    /// The host's physics props held by constraints at load (`tied=1`,
    /// HM-79): their first rest is marked tied too.
    pub tied: bool,
}

fn field<'a>(t: &'a Tagged, key: &str) -> Result<&'a str, String> {
    t.get(key)
        .ok_or_else(|| format!("{} line has no {key}", t.tag))
}

fn num<T: std::str::FromStr>(t: &Tagged, key: &str) -> Result<T, String> {
    let v = field(t, key)?;
    v.parse()
        .map_err(|_| format!("{} {key}: {v:?} is not a number", t.tag))
}

fn name_field(t: &Tagged) -> Result<String, String> {
    let n = field(t, "name")?;
    Ok(if n == "-" {
        String::new()
    } else {
        n.to_string()
    })
}

fn point(text: &str) -> Result<[f32; 3], String> {
    let v: Vec<f32> = text
        .split(',')
        .map(|n| {
            n.parse::<f32>()
                .map_err(|_| format!("{n:?} is not a number"))
        })
        .collect::<Result<_, _>>()?;
    if v.len() != 3 || v.iter().any(|x| !x.is_finite()) {
        return Err(format!("{text:?} is not three numbers"));
    }
    Ok([v[0], v[1], v[2]])
}

impl Went {
    pub fn from_tagged(t: &Tagged) -> Result<Went, String> {
        let id = match field(t, "id")? {
            "-" => None,
            v => Some(v.parse().map_err(|_| format!("WENT id: {v:?}"))?),
        };
        Ok(Went {
            n: num(t, "n")?,
            id,
            index: num(t, "i")?,
            class: field(t, "class")?.to_string(),
            name: name_field(t)?,
            pos: point(field(t, "pos")?).map_err(|e| format!("WENT pos: {e}"))?,
            at: match t.get("at") {
                Some(a) => parse_transform(a).map_err(|e| format!("WENT at: {e}"))?,
                None => None,
            },
            tied: t.get("tied") == Some("1"),
        })
    }

    pub fn local(&self) -> Local {
        Local {
            n: self.n,
            class: self.class.clone(),
            name: self.name.clone(),
            pos: self.pos,
        }
    }
}

/// Who caused a change the addon reports (HM-41). A client asks the host for
/// a change only when its own player caused it; anything else that happens
/// in its game (map logic still running, its own AI, physics knocks, game
/// cleanup) is local drift, left for the host's state to put right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cause {
    /// This game's own player: the activator or attacker was the player, a
    /// hand or weapon of theirs, or an object they hold or just threw.
    Player,
    /// Anything else, and lines without `by=` (never a request).
    #[default]
    World,
}

impl Cause {
    fn from_tagged(t: &Tagged) -> Cause {
        match t.get("by") {
            Some("player") => Cause::Player,
            _ => Cause::World,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Cause::Player => "player",
            Cause::World => "world",
        }
    }
}

/// One prop's sample in a `WMOVE` line (HM-31).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub id: u32,
    pub at: Transform,
    /// Units a second.
    pub vel: [f32; 3],
    /// Held or thrown: sent 30 a second rather than 10.
    pub fast: bool,
}

fn sample(part: &str) -> Result<Sample, String> {
    let (id, rest) = part
        .split_once(':')
        .ok_or_else(|| format!("WMOVE part {part:?} has no ':'"))?;
    let id: u32 = id.parse().map_err(|_| format!("WMOVE id {id:?}"))?;
    let nums: Vec<&str> = rest.split(',').collect();
    if !matches!(nums.len(), 6 | 9 | 10) {
        return Err(format!("WMOVE part {part:?}: 6, 9 or 10 numbers"));
    }
    let at = parse_transform(&nums[..6].join(","))?.ok_or("WMOVE transform is none")?;
    let mut vel = [0.0f32; 3];
    if nums.len() >= 9 {
        for (k, v) in vel.iter_mut().enumerate() {
            *v = nums[6 + k]
                .parse()
                .ok()
                .filter(|x: &f32| x.is_finite())
                .ok_or_else(|| format!("WMOVE velocity {part:?}"))?;
        }
    }
    let fast = nums.len() == 10 && nums[9] == "1";
    Ok(Sample { id, at, vel, fast })
}

/// One enemy's sample in a `WNPC` line (HM-32): where the host's enemy
/// is and what it is doing (`hlamp_net::enemies::anim`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcSample {
    pub id: u32,
    pub at: Transform,
    pub anim: u16,
}

fn npc_sample(part: &str) -> Result<NpcSample, String> {
    let (id, rest) = part
        .split_once(':')
        .ok_or_else(|| format!("WNPC part {part:?} has no ':'"))?;
    let id: u32 = id.parse().map_err(|_| format!("WNPC id {id:?}"))?;
    let nums: Vec<&str> = rest.split(',').collect();
    if nums.len() != 7 {
        return Err(format!("WNPC part {part:?}: 7 numbers"));
    }
    let at = parse_transform(&nums[..6].join(","))?.ok_or("WNPC transform is none")?;
    let anim: u16 = nums[6]
        .parse()
        .map_err(|_| format!("WNPC animation {part:?}"))?;
    Ok(NpcSample { id, at, anim })
}

/// What the addon reports about a listed entity.
#[derive(Clone, Debug, PartialEq)]
pub enum Report {
    /// `WGONE id=<id> by=<player|world>`: it is gone from this game.
    Gone(u32, Cause),
    /// `WHP id=<id> hp=<n> by=<player|world>`: its health changed.
    Health(u32, i32, Cause),
    /// `WEVENT id=<id> out=<output> by=<player|world>`: it fired a hooked
    /// output (pressed, used, touched, solved).
    Event(u32, String, Cause),
    /// `WDOOR id=<id> flags=<f> at=<t|none> by=<player|world>` (HM-30): a
    /// door's state as this game sees it: open, moving and locked bits, and
    /// where it stopped once settled (`none` while it moves). On the host
    /// every change; on a client only when it differs from the host's.
    /// HM-360: `side=<0|1|2>` is which way it turned from closed (see
    /// [`DOOR_CCW`]); 0, or no field, when it can't tell.
    Door {
        id: u32,
        flags: u16,
        at: Option<Transform>,
        by: Cause,
        side: u8,
    },
    /// `WMOVE list=<id>:<x,y,z,p,y,r>[,<vx,vy,vz>,<fast>]|...`: where the
    /// props this game simulates are, with the velocity the addon measured
    /// between its own consecutive looks, and whether the prop is held or
    /// thrown (sent 30 a second) (HM-31).
    Move(Vec<Sample>),
    /// `WPROG id=<id> value=<thousandths> by=<player|world>` (HM-33): a
    /// wheel or handle in this game is turned this far (0 to 1000).
    Progress(u32, u32, Cause),
    /// `WCLAIM id=<id>` (HM-31): this game's player picked up, pulled or
    /// pushed a prop, and this game simulates it from now on (the app asks
    /// the host).
    Claim(u32),
    /// `WREST id=<id> at=<t> [tied=1]` (HM-31): a prop this game simulates
    /// settled. With `tied=1` (HM-74, host) it still hangs on its
    /// constraints there: it swung (a lid opened), it didn't come loose.
    Rest(u32, Transform, bool),
    /// `WSWING id=<id> at=<t>` (HM-74, client): our player swung a prop
    /// still held by its constraints (a hinged lid), and it settled here.
    /// The app asks the host to set its own there.
    Swing(u32, Transform),
    /// `WLOOSE id=<id>` (HM-79): a prop held by constraints in this game
    /// has none left (they broke). From the host's game, or from the game
    /// that simulates the prop (its player pulled it off).
    Loose(u32),
    /// `WHOLD id=<id> hand=<0|1|-> at=<t|none> [hat=<t>]` (HM-31): this
    /// game's player holds the prop in that hand (VR), or let go of it
    /// (`-`). HM-358: `hat` is where that hand was at the same moment, so
    /// the prop's place in the hand is measured against it rather than the
    /// newest pose; it is sent again as that place changes.
    Hold(u32, Option<(u8, Transform, Option<Transform>)>),
    /// `WNPC list=<id>:<x,y,z,p,y,r>,<anim>|...` (HM-32, host): where the
    /// host's enemies are and what they are doing, sent while they move or
    /// change and at least once a second.
    Npc(Vec<NpcSample>),
    /// `WHIT id=<id> dmg=<n> by=<player|world> [grp=<part> at=<x,y,z>
    /// dir=<x,y,z>]` (HM-32, client): our puppet of an enemy was hit for
    /// this much. With `grp` (HM-53) it was our player's shot: the part it
    /// hit (`hlamp_net::enemies::group`), where on it (units from that part,
    /// in the enemy's axes) and which way it went.
    Hit(u32, i32, Cause, Option<hlamp_net::world::Shot>),
    /// `WNPCHIT slot=<slot> id=<id> dmg=<n>` (HM-32, host): the host's
    /// enemy hit the avatar of the player in `slot`.
    Attack { slot: u8, id: u32, dmg: i32 },
    /// `WACT slot=<slot> in=<input> p=<param> d=<delay-ms> ok=1` (HM-110,
    /// host): the host's game fired a trigger for the player in `slot`, and
    /// one of its outputs is aimed at !activator: that player's game applies
    /// it to its own player. `param` is percent-encoded (`-` for none). A
    /// line with `ok=0` (an input never sent, such as Kill) is no report.
    Act {
        slot: u8,
        input: String,
        param: String,
        delay_ms: u32,
    },
    /// `WBLAST id=<id|-> at=<x,y,z>` (HM-339, client): our player's own frag
    /// grenade exploded there in our game (`-`: one our game alone has, as
    /// one taken from the backpack). The app asks the host for the blast.
    Blast(Option<u32>, [f32; 3]),
    /// `WSPAWN n=<n> i=<index> class=<c> name=<name|-> model=<m|-> at=<t>`:
    /// the host's game made a shared entity after the map loaded.
    Spawn {
        n: u32,
        class: String,
        name: String,
        model: String,
        at: Transform,
    },
    /// `WLOOK id=<id> look=<look>` (HM-52, host): how the host's enemy looks
    /// (its body parts, material group, scale, colour and clothing), in the
    /// text form of [`hlamp_net::enemies::Look`]. Sent once it has an id and
    /// again when it changes.
    Look(u32, String),
    /// `WSCRIPT id=<id> s=<script>|-` (HM-55, host): a scripted animation
    /// the host's enemy plays (or `-`: it plays none now, it is back to its
    /// AI), in the text form of [`hlamp_net::enemies::Script`] with `started`
    /// holding how many ms ago it began.
    Script(u32, Option<hlamp_net::enemies::Script>),
    /// `WCUE id=<id> in=<input> p=<param> d=<delay-ms> k=<once|music|state>`
    /// (HM-51, host): the host's story started a cue on this entity (a
    /// scene, sound, music, speech line, fade, moving part or teleport); it
    /// takes effect `d` ms from now. `p` is percent-encoded, `-` for none.
    Cue {
        id: u32,
        input: String,
        param: String,
        delay_ms: u32,
        kind: hlamp_net::cues::Kind,
    },
}

impl Report {
    /// Reads a world report line; `Ok(None)` for any other tag.
    pub fn from_tagged(t: &Tagged) -> Result<Option<Report>, String> {
        Ok(Some(match t.tag.as_str() {
            "WGONE" => Report::Gone(num(t, "id")?, Cause::from_tagged(t)),
            "WHP" => Report::Health(num(t, "id")?, num(t, "hp")?, Cause::from_tagged(t)),
            "WEVENT" => Report::Event(
                num(t, "id")?,
                field(t, "out")?.to_string(),
                Cause::from_tagged(t),
            ),
            "WDOOR" => Report::Door {
                id: num(t, "id")?,
                flags: num(t, "flags")?,
                at: parse_transform(field(t, "at")?)?,
                by: Cause::from_tagged(t),
                side: match t.get("side") {
                    Some("1") => DOOR_CCW,
                    Some("2") => DOOR_CW,
                    _ => 0,
                },
            },
            "WMOVE" => Report::Move(
                field(t, "list")?
                    .split('|')
                    .filter(|p| !p.is_empty())
                    .map(sample)
                    .collect::<Result<_, _>>()?,
            ),
            "WCLAIM" => Report::Claim(num(t, "id")?),
            "WPROG" => Report::Progress(num(t, "id")?, num(t, "value")?, Cause::from_tagged(t)),
            "WNPC" => Report::Npc(
                field(t, "list")?
                    .split('|')
                    .filter(|p| !p.is_empty())
                    .map(npc_sample)
                    .collect::<Result<_, _>>()?,
            ),
            "WLOOK" => {
                let look = field(t, "look")?;
                let parsed = hlamp_net::enemies::Look::parse(look)
                    .ok_or_else(|| format!("WLOOK look {look:?}"))?;
                Report::Look(num(t, "id")?, parsed.text())
            }
            "WSCRIPT" => {
                let s = field(t, "s")?;
                let script = if s == "-" {
                    None
                } else {
                    Some(
                        hlamp_net::enemies::Script::parse(s)
                            .ok_or_else(|| format!("WSCRIPT s {s:?}"))?,
                    )
                };
                Report::Script(num(t, "id")?, script)
            }
            "WCUE" => {
                let k = field(t, "k")?;
                Report::Cue {
                    id: num(t, "id")?,
                    input: field(t, "in")?.to_string(),
                    param: field(t, "p")?.to_string(),
                    delay_ms: num(t, "d")?,
                    kind: hlamp_net::cues::Kind::parse(k).ok_or_else(|| format!("WCUE k {k:?}"))?,
                }
            }
            "WHIT" => {
                let dmg: i32 = num(t, "dmg")?;
                let shot = match t.get("grp") {
                    None => None,
                    Some(g) => {
                        let group = hlamp_net::enemies::group::parse(g)
                            .ok_or_else(|| format!("WHIT grp {g:?}"))?;
                        let (at, dir) =
                            hlamp_net::enemies::shot_numbers(field(t, "at")?, field(t, "dir")?)
                                .ok_or("WHIT at or dir")?;
                        Some(hlamp_net::world::Shot {
                            dmg,
                            group,
                            at,
                            dir,
                        })
                    }
                };
                Report::Hit(num(t, "id")?, dmg, Cause::from_tagged(t), shot)
            }
            "WACT" if t.get("ok") != Some("1") => return Ok(None),
            "WACT" => Report::Act {
                slot: num(t, "slot")?,
                input: field(t, "in")?.to_string(),
                param: field(t, "p")?.to_string(),
                delay_ms: num(t, "d")?,
            },
            "WNPCHIT" => Report::Attack {
                slot: num(t, "slot")?,
                id: num(t, "id")?,
                dmg: num(t, "dmg")?,
            },
            "WREST" => Report::Rest(
                num(t, "id")?,
                parse_transform(field(t, "at")?)?.ok_or("WREST at is none")?,
                t.get("tied") == Some("1"),
            ),
            "WLOOSE" => Report::Loose(num(t, "id")?),
            "WBLAST" => {
                let id = match field(t, "id")? {
                    "-" => None,
                    v => Some(v.parse().map_err(|_| format!("WBLAST id {v:?}"))?),
                };
                let at = field(t, "at")?;
                let v: Vec<f32> = at
                    .split(',')
                    .map(|x| x.parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| format!("WBLAST at {at:?}"))?;
                if v.len() != 3 || v.iter().any(|x| !x.is_finite()) {
                    return Err(format!("WBLAST at {at:?}"));
                }
                Report::Blast(id, [v[0], v[1], v[2]])
            }
            "WSWING" => Report::Swing(
                num(t, "id")?,
                parse_transform(field(t, "at")?)?.ok_or("WSWING at is none")?,
            ),
            "WHOLD" => {
                let id = num(t, "id")?;
                match field(t, "hand")? {
                    "-" => Report::Hold(id, None),
                    h => {
                        let hand: u8 = h.parse().map_err(|_| format!("WHOLD hand {h:?}"))?;
                        let at = parse_transform(field(t, "at")?)?.ok_or("WHOLD at is none")?;
                        let hat = match t.get("hat") {
                            Some(v) => parse_transform(v)?,
                            None => None,
                        };
                        Report::Hold(id, Some((hand.min(1), at, hat)))
                    }
                }
            }
            "WSPAWN" => {
                let model = field(t, "model")?;
                Report::Spawn {
                    n: num(t, "n")?,
                    class: field(t, "class")?.to_string(),
                    name: name_field(t)?,
                    model: if model == "-" {
                        String::new()
                    } else {
                        model.to_string()
                    },
                    at: parse_transform(field(t, "at")?)?.ok_or("WSPAWN at is none")?,
                }
            }
            _ => return Ok(None),
        }))
    }
}

/// `hlamp_wlist host|client`: list the shared entities (and on a client,
/// take away the authority of shared logic).
pub fn list_command(host: bool) -> String {
    format!("hlamp_wlist {}", if host { "host" } else { "client" })
}

/// `hlamp_wids n_id,n_id,...` commands giving a client's entities the
/// host's ids, each under the game's length limit, then `hlamp_wready`.
/// (Not `n:id`: the game's console splits arguments at `:`.)
pub fn ids_commands(ids: &[(u32, u32)]) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::from("hlamp_wids ");
    let empty = cur.len();
    for (n, id) in ids {
        let pair = format!("{n}_{id}");
        if cur.len() + pair.len() + 1 > MAX_COMMAND {
            out.push(std::mem::replace(&mut cur, String::from("hlamp_wids ")));
        }
        if cur.len() > empty {
            cur.push(',');
        }
        cur.push_str(&pair);
    }
    if cur.len() > empty {
        out.push(cur);
    }
    out.push("hlamp_wready".to_string());
    out
}

fn health_arg(hp: Option<i32>) -> String {
    hp.map_or("-".to_string(), |h| h.to_string())
}

fn set_args(id: u32, s: &EntState) -> String {
    let rest = s.rest.as_ref().map_or("-".to_string(), transform_args);
    format!(
        "hlamp_wset {id} {} {} {} {rest}",
        s.flags,
        health_arg(s.health),
        s.count
    )
}

/// `hlamp_wlook <id> <look>` (HM-52): the host's look for an enemy, set on
/// a client's puppet and copy. Only a look that reads as one is written.
pub fn look_command(id: u32, look: &str) -> Option<String> {
    hlamp_net::enemies::Look::parse(look).map(|l| format!("hlamp_wlook {id} {}", l.text()))
}

/// `hlamp_wscript <id> <idle|act> <loop> <age-ms> <yaw> <a> <b> <c>` (HM-55):
/// the host's enemy plays a scripted animation, begun `age_ms` ago; the
/// client's puppet plays the same. `hlamp_wscript <id> -`: it plays none
/// (back to the animation codes).
pub fn script_command(id: u32, script: Option<&hlamp_net::enemies::Script>, age_ms: u32) -> String {
    match script {
        None => format!("hlamp_wscript {id} -"),
        Some(s) => {
            let n = |a: &String| {
                if a.is_empty() {
                    "-".to_string()
                } else {
                    a.clone()
                }
            };
            format!(
                "hlamp_wscript {id} {} {} {age_ms} {} {} {} {}",
                if s.act { "act" } else { "idle" },
                s.looped as u8,
                s.yaw,
                n(&s.anims[0]),
                n(&s.anims[1]),
                n(&s.anims[2])
            )
        }
    }
}

/// `hlamp_wcue <id> <input> <param> <delay-ms>` (HM-51): a client's game
/// plays the host's story cue on its own entity, after `delay_ms`.
pub fn cue_command(id: u32, cue: &hlamp_net::cues::Cue, delay_ms: u32) -> String {
    format!("hlamp_wcue {id} {} {} {delay_ms}", cue.input, cue.param)
}

/// `hlamp_wss <name> <target> <flags> <loop> <x> <y> <z> <yaw> <idle>
/// <entry> <play> <post>` (HM-55): one of the map's scripted sequences that
/// poses an enemy, as the map's `.vpk` has it (`-` for no animation). The
/// host's addon watches it and reports what its enemy plays; a client's
/// addon removes its own copy, so only the host's runs. `None` when a name
/// isn't safe to put on the console.
pub fn ss_command(s: &crate::maps::ScriptSeq) -> Option<String> {
    let safe = |x: &str| {
        !x.is_empty()
            && x.len() <= 80
            && x.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    let anim = |x: &String| {
        if x.is_empty() {
            Some("-".to_string())
        } else {
            safe(x).then(|| x.clone())
        }
    };
    if !safe(&s.name) || !safe(&s.target) {
        return None;
    }
    Some(format!(
        "hlamp_wss {} {} {} {} {:.1} {:.1} {:.1} {:.1} {} {} {} {}",
        s.name,
        s.target,
        s.flags,
        s.looped as u8,
        s.at[0],
        s.at[1],
        s.at[2],
        s.yaw,
        anim(&s.idle)?,
        anim(&s.entry)?,
        anim(&s.play)?,
        anim(&s.post)?
    ))
}

/// `hlamp_wset <id> <flags> <hp|-> <count> <x y z pitch yaw roll|->`: the
/// host's state for an entity, applied in a client's game as a replay (the
/// addon records it and doesn't report it back). `count` is a button's
/// presses (each new one is replayed once); the transform is where a door
/// stopped (HM-30).
pub fn set_command(id: u32, state: &EntState) -> String {
    set_args(id, state)
}

/// The same with `force`: puts an entity back to the host's state after
/// local drift or a refused request (HM-41). Unlike a plain set, the addon
/// re-applies every part (open or closed, locked or not, health, where a
/// door stands), since the game may differ from the state it last recorded.
pub fn restore_command(id: u32, state: &EntState) -> String {
    format!("{} force", set_args(id, state))
}

/// `hlamp_wobs [all]` (HM-40): the addon answers one `WOBS` line for each
/// shared entity whose look changed since the last time (every one with
/// `all`), a `WUNKNOWN` line for each entity of a shared class its game
/// made that has no id, then `WOBSEND`.
pub fn obs_command(all: bool) -> String {
    if all {
        "hlamp_wobs all".to_string()
    } else {
        "hlamp_wobs".to_string()
    }
}

/// `hlamp_wrevive <id> [x y z pitch yaw roll]` (HM-40): our game lost a
/// shared entity the host's still has; the addon makes it again (the class,
/// model and name it had at load) at this transform (or where it last was)
/// and gives it the host's id. Answers `WREVIVED id=<id> ok=<0|1>`.
pub fn revive_command(id: u32, at: Option<&QTransform>) -> String {
    match at {
        Some(t) => format!("hlamp_wrevive {id} {}", transform_args(t)),
        None => format!("hlamp_wrevive {id}"),
    }
}

/// `hlamp_wrevive <id> <x y z pitch yaw roll | - - - - - -> <class>
/// <model|-> <name|->` (HM-82): as [`revive_command`], for an id our game
/// may know nothing of (it lost the entity before its id came, or never had
/// it): what the host's world knows of it. Our own unbound entity of that
/// class and name near there is bound; otherwise one is made, a prop only
/// when its model is known.
pub fn revive_as_command(
    id: u32,
    at: Option<&QTransform>,
    class: &str,
    model: &str,
    name: &str,
) -> String {
    let t = at.map_or_else(|| "- - - - - -".to_string(), transform_args);
    format!(
        "hlamp_wrevive {id} {t} {} {} {}",
        word(class),
        word(model),
        word(name)
    )
}

/// `hlamp_wpark <id> <x y z pitch yaw roll> [tied]` (HM-40): a prop our
/// game has somewhere else than the host's rest is put there frozen, until
/// the host moves it or our player comes near (a prop the host's game holds
/// up, such as a nailed board, would otherwise fall again here). `tied`
/// (HM-74): the host's still hangs on its constraints there, so a tied copy
/// is set there with motion on, never frozen or broken loose.
pub fn park_command(id: u32, rest: &QTransform, tied: bool) -> String {
    format!(
        "hlamp_wpark {id} {}{}",
        transform_args(rest),
        if tied { " tied" } else { "" }
    )
}

/// `hlamp_wloose <id>` (HM-79): the host's prop came loose from its
/// constraints, so a client's copy still held by them is broken loose too
/// (their `OnBreak` wiring runs, as in the host's game). The only thing that
/// unties a client's copy: a tied copy that is merely somewhere else is put
/// back on its constraints at the host's rest.
pub fn loose_command(id: u32) -> String {
    format!("hlamp_wloose {id}")
}

/// `hlamp_wkill <index>` (HM-40): removes an entity our game made that the
/// host's world doesn't have, by its entity index from `WUNKNOWN`.
pub fn kill_command(index: u32) -> String {
    format!("hlamp_wkill {index}")
}

/// Doors (HM-30): shared as state (open, closed, moving, locked, where they
/// stopped), never by replaying their outputs.
pub fn is_door(class: &str) -> bool {
    class.starts_with("prop_door_rotating") || class.starts_with("func_door")
}

/// HM-360: a door that turned from closed with its yaw growing
/// (counter-clockwise seen from above). Kept in a door's state as its
/// `count`, which a door doesn't otherwise use, so the other game opens it
/// the same way.
pub const DOOR_CCW: u8 = 1;
/// HM-360: a door that turned from closed with its yaw shrinking.
pub const DOOR_CW: u8 = 2;

/// HM-360: the request a client's door opened by its player asks of the
/// host's: open, the way it turned (`OnOpenCcw`, `OnOpenCw`), or just
/// `OnOpen` when that isn't known.
pub fn door_open_output(side: u8) -> &'static str {
    match side {
        DOOR_CCW => "OnOpenCcw",
        DOOR_CW => "OnOpenCw",
        _ => "OnOpen",
    }
}

/// The output a press of a button of this class fires (HM-30), if it is
/// one: a press is shared as a count, each new press replayed once.
pub fn press_output(class: &str) -> Option<&'static str> {
    if class.starts_with("func_physical_button") {
        Some("OnIn")
    } else if class.starts_with("func_button") {
        Some("OnPressed")
    } else {
        None
    }
}

/// The puzzle kind of a class (HM-33), if it is one: `hack` (a holo
/// hacking plug), `console` (the Combine console), `path` (a wire puzzle's
/// path), `handle` (a wheel or handle, `prop_animinteractable`) or `aim`
/// (HM-361: a `point_grabbable` steering a `point_aimat`). Each is shared
/// as state (solved, powered, how far turned); a plug next to a crafting
/// station is per player, and a grab point that steers nothing is each
/// game's own (the addon leaves them alone).
pub fn puzzle_kind(class: &str) -> Option<&'static str> {
    match class {
        "info_hlvr_holo_hacking_plug" => Some("hack"),
        "item_combine_console" => Some("console"),
        "info_hlvr_toner_path" => Some("path"),
        "prop_animinteractable" => Some("handle"),
        // HM-361: a grab point steering a point_aimat (the tripod camera);
        // its turn is the aim's yaw, in thousandths of a whole turn.
        "point_grabbable" => Some("aim"),
        _ => None,
    }
}

/// Triggers a player's touch fires (HM-30). On a client they are disabled
/// (rule 4); the addon tests whether its player is inside and asks the host.
pub fn is_touch_trigger(class: &str) -> bool {
    class == "trigger_once" || class == "trigger_multiple"
}

/// Outputs that are something a player did (a press, a touch) rather than a
/// state: a client's report of one is never an echo of the host's state.
pub fn is_action(out: &str) -> bool {
    matches!(out, "OnIn" | "OnPressed" | "OnStartTouch" | "OnEndTouch")
}

/// A number with no more digits than it needs (fixed-point values are
/// exact: 1/32 steps have at most five decimals).
fn exact(v: f32) -> String {
    let s = format!("{v:.5}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

fn transform_args(t: &QTransform) -> String {
    let f = t.to_transform();
    format!(
        "{} {} {} {} {} {}",
        exact(f.pos[0]),
        exact(f.pos[1]),
        exact(f.pos[2]),
        exact(f.ang[0]),
        exact(f.ang[1]),
        exact(f.ang[2])
    )
}

/// `hlamp_wmove <id> <x y z pitch yaw roll> <vx vy vz>`: where another
/// game has a prop now, and how fast it goes (kept for a hand-over). One
/// command per prop (all joined with `;` into one packet by the caller).
pub fn move_commands(list: &[(u32, Transform, [f32; 3])]) -> Vec<String> {
    list.iter()
        .map(|(id, t, v)| {
            format!(
                "hlamp_wmove {id} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {:.0} {:.0} {:.0}",
                t.pos[0], t.pos[1], t.pos[2], t.ang[0], t.ang[1], t.ang[2], v[0], v[1], v[2]
            )
        })
        .collect()
}

/// `hlamp_wnpc <id> <x y z pitch yaw roll> <anim>` (HM-32): where the
/// host's enemy is now (played back 100 ms behind) and what it is doing,
/// for a client's puppet and the copy under it. One command per enemy.
pub fn npc_commands(list: &[(u32, Transform, u16)]) -> Vec<String> {
    list.iter()
        .map(|(id, t, anim)| {
            format!(
                "hlamp_wnpc {id} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {anim}",
                t.pos[0], t.pos[1], t.pos[2], t.ang[0], t.ang[1], t.ang[2]
            )
        })
        .collect()
}

/// `hlamp_whurt <amount> <id>` (HM-32): the host's enemy `id` hit our
/// player; our game applies it to our player's health.
pub fn hurt_command(id: u32, amount: i32) -> String {
    format!("hlamp_whurt {amount} {id}")
}

/// `hlamp_wact <input> <param> <delay-ms>` (HM-110): a client's game applies
/// to its own player an output the host's trigger aimed at !activator for
/// it. `None` when the input or param isn't one safe word (they travel as
/// console arguments).
pub fn act_command(input: &str, param: &str, delay_ms: u32) -> Option<String> {
    let one = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_graphic() && !matches!(c, ';' | '"' | '\''))
    };
    (one(input) && one(param)).then(|| format!("hlamp_wact {input} {param} {delay_ms}"))
}

/// Who simulates a prop, as one game sees it (HM-31).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// This game: it reports the prop's moves and its rest.
    Mine,
    /// The host's game (a client's view of a prop nobody holds): resting
    /// here with motion on, frozen and following while the host moves it.
    Host,
    /// Another player's game: frozen here and following that game.
    Player,
}

impl Mode {
    pub fn word(self) -> &'static str {
        match self {
            Mode::Mine => "mine",
            Mode::Host => "host",
            Mode::Player => "player",
        }
    }
}

/// `hlamp_wown <id> <mine|host|player> [x y z pitch yaw roll [tied]]`
/// (HM-31): who simulates the prop now, and where it rests once it settled
/// (set exactly, in every game). `tied` (HM-74): the host's still hangs on
/// its constraints at that rest (it swung there), so a client's tied copy
/// is set there too instead of being broken loose.
pub fn own_command(id: u32, mode: Mode, rest: Option<&QTransform>, tied: bool) -> String {
    match rest {
        Some(r) => format!(
            "hlamp_wown {id} {} {}{}",
            mode.word(),
            transform_args(r),
            if tied { " tied" } else { "" }
        ),
        None => format!("hlamp_wown {id} {}", mode.word()),
    }
}

/// `own_command` ending in ` refused` (HM-377): the host refused this game's
/// claim on the prop. The game lets go of its copy and follows the host's,
/// without claiming it again from where it is (HM-362's re-claim is for a
/// rest that came back late) or from the player's shot that was refused.
pub fn refused_own_command(id: u32, mode: Mode, rest: Option<&QTransform>, tied: bool) -> String {
    format!("{} refused", own_command(id, mode, rest, tied))
}

/// `hlamp_wride <id> <slot> <hand> <x y z pitch yaw roll>` or `hlamp_wride
/// <id> -` (HM-31): a prop held by another player rides that player's
/// avatar hand at this place in it, or stops riding.
pub fn ride_command(id: u32, ride: Option<(u8, u8, &QTransform)>) -> String {
    match ride {
        Some((slot, hand, off)) => {
            format!("hlamp_wride {id} {slot} {hand} {}", transform_args(off))
        }
        None => format!("hlamp_wride {id} -"),
    }
}

fn word(s: &str) -> String {
    if s.is_empty() {
        "-".to_string()
    } else {
        s.chars()
            .map(|c| {
                if c.is_whitespace() || c == ';' || c == '"' {
                    '_'
                } else {
                    c
                }
            })
            .collect()
    }
}

/// `hlamp_wspawn <id> <class> <model|-> <x y z pitch yaw roll> <name|->`:
/// make an entity the host's game made.
pub fn spawn_command(id: u32, class: &str, model: &str, at: &QTransform, name: &str) -> String {
    format!(
        "hlamp_wspawn {id} {} {} {} {}",
        word(class),
        word(model),
        transform_args(at),
        word(name)
    )
}

/// `hlamp_wid <n> <id>`: the host's addon gives a spawned entity its id.
pub fn spawned_id_command(n: u32, id: u32) -> String {
    format!("hlamp_wid {n} {id}")
}

/// `hlamp_wdo <id> remove | fire <output> [slot] | damage <n> | shot <n>
/// <part> <x,y,z> <dx,dy,dz> | progress <thousandths>`: the host's
/// app applies a client's request to its own game. Not a replay: the result
/// is reported like any change, and goes to everyone. `slot` is the asking
/// player's: for a touch the addon checks that player's avatar is inside
/// the trigger (HM-30). Empty for prop ownership actions (HM-31).
pub fn do_command(id: u32, action: &Action, slot: Option<u8>) -> String {
    match action {
        Action::Remove => format!("hlamp_wdo {id} remove"),
        Action::Event(out) => match slot {
            Some(s) => format!("hlamp_wdo {id} fire {} {s}", word(out)),
            None => format!("hlamp_wdo {id} fire {}", word(out)),
        },
        Action::Damage(n) => format!("hlamp_wdo {id} damage {n}"),
        // HM-53: a player's shot, applied to the same part of the host's
        // enemy, scaled as the game scales that part.
        Action::Shot(s) => {
            let (at, dir) = hlamp_net::enemies::shot_text(s);
            format!(
                "hlamp_wdo {id} shot {} {} {at} {dir}",
                s.dmg,
                hlamp_net::enemies::group::name(s.group)
            )
        }
        Action::Progress(v) => format!("hlamp_wdo {id} progress {v}"),
        // Prop ownership (HM-31) is the host app's business: its game is
        // told with `hlamp_wown` and `hlamp_wride`, never `hlamp_wdo`.
        Action::Claim(_) | Action::Rest(..) | Action::Hold(..) | Action::Loose(_) => String::new(),
        // HM-74: a tied prop a client's player swung; the host's game sets
        // its own there (one argument, as `hlamp_wdo` takes few).
        Action::Swing(at) => format!(
            "hlamp_wdo {id} swing {}",
            transform_args(at).replace(' ', ",")
        ),
        // Resin found (HM-43) is counted by the host's app; the item's
        // removal is its own `Remove`.
        Action::Resin(_) => String::new(),
        // HM-339: a client's grenade exploded there; the host's game makes
        // the blast (`hlamp_wblast <slot|-> <x> <y> <z> <id|->`). Not
        // `hlamp_wdo`: a backpack grenade has no entity in the host's game.
        Action::Blast(at) => {
            let p = QTransform {
                pos: *at,
                ang: [0; 3],
            }
            .to_transform()
            .pos;
            format!(
                "hlamp_wblast {} {} {} {} {}",
                slot.map_or("-".to_string(), |s| s.to_string()),
                exact(p[0]),
                exact(p[1]),
                exact(p[2]),
                if id == hlamp_net::world::NO_ENTITY {
                    "-".to_string()
                } else {
                    id.to_string()
                }
            )
        }
    }
}

/// `hlamp_winfo <id>`: the addon answers `WINFO id=<id> valid=<0|1>
/// known=<flags> hp=<n|->`, for checks.
pub fn info_command(id: u32) -> String {
    format!("hlamp_winfo {id}")
}

/// What a player's output means for the entity's shared state: the flags it
/// sets and clears. Outputs not named here change no flag (they still go to
/// the host as a request on a client). A button's press (`OnIn`,
/// `OnPressed`) is counted, not a flag (HM-30): a button pops back out.
pub fn output_flags(out: &str) -> (u16, u16) {
    match out {
        "OnOpen" | "OnFullyOpen" | "OnOpenCcw" | "OnOpenCw" => (flags::OPEN, 0),
        "OnClose" | "OnFullyClosed" => (0, flags::OPEN),
        "OnLockedUse" => (flags::LOCKED, 0),
        "OnBreak" => (flags::BROKEN, 0),
        "OnHackSuccess" | "OnCompleted" | "OnCompletionA" | "OnSolved" => (flags::SOLVED, 0),
        // A wire puzzle's path (HM-33): power comes and goes as junctions turn.
        "OnPowerOn" => (flags::ON, 0),
        "OnPowerOff" => (0, flags::ON),
        // A Combine fence (HM-92): the addon names its own change, since a
        // fence has no output of its own for it.
        "OnFenceOn" => (flags::ON, 0),
        "OnFenceOff" => (0, flags::ON),
        "OnTrigger" | "OnStartTouch" | "OnUser1" => (flags::FIRED, 0),
        _ => (0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::parse;

    #[test]
    fn reads_went_lines() {
        let t =
            parse("HLAMP 3 WENT n=12 id=12 i=301 class=prop_physics name=- pos=1.50,-2.00,64.00")
                .unwrap();
        let w = Went::from_tagged(&t).unwrap();
        assert_eq!(w.n, 12);
        assert_eq!(w.id, Some(12));
        assert_eq!(w.index, 301);
        assert_eq!(w.name, "");
        assert_eq!(w.pos, [1.5, -2.0, 64.0]);
        assert_eq!(w.at, None);
        let t = parse("HLAMP 3 WENT n=3 id=- i=4 class=c name=door pos=0,0,0").unwrap();
        assert_eq!(Went::from_tagged(&t).unwrap().id, None);
        // HM-73: a host's physics prop carries its exact place and angles.
        let t = parse(
            "HLAMP 3 WENT n=7 id=7 i=9 class=prop_physics name=- pos=-208.81,911.03,383.12 at=-208.81,911.03,383.12,0.50,-90.25,12.00",
        )
        .unwrap();
        let at = Went::from_tagged(&t).unwrap().at.unwrap();
        assert_eq!(at.pos, [-208.81, 911.03, 383.12]);
        assert_eq!(at.ang, [0.5, -90.25, 12.0]);
        assert!(!Went::from_tagged(&t).unwrap().tied);
        // HM-79: and whether constraints hold it at load.
        let t = parse(
            "HLAMP 3 WENT n=7 id=7 i=9 class=prop_physics name=- pos=0,0,0 at=0,0,0,0,0,0 tied=1",
        )
        .unwrap();
        assert!(Went::from_tagged(&t).unwrap().tied);
        let bad =
            parse("HLAMP 3 WENT n=7 id=7 i=9 class=prop_physics name=- pos=0,0,0 at=1,2").unwrap();
        assert!(Went::from_tagged(&bad).is_err());
        let bad = parse("HLAMP 3 WENT n=3 id=- i=4 class=c name=door pos=0,0").unwrap();
        assert!(Went::from_tagged(&bad).is_err());
    }

    #[test]
    fn reads_reports() {
        let r = |l: &str| Report::from_tagged(&parse(l).unwrap()).unwrap();
        assert_eq!(r("HLAMP 3 WGONE id=4"), Some(Report::Gone(4, Cause::World)));
        assert_eq!(
            r("HLAMP 3 WGONE id=4 by=player"),
            Some(Report::Gone(4, Cause::Player))
        );
        assert_eq!(
            r("HLAMP 3 WHP id=4 hp=-3 by=world"),
            Some(Report::Health(4, -3, Cause::World))
        );
        assert_eq!(
            r("HLAMP 3 WHP id=4 hp=-3 by=player"),
            Some(Report::Health(4, -3, Cause::Player))
        );
        assert_eq!(
            r("HLAMP 3 WEVENT id=9 out=OnPressed"),
            Some(Report::Event(9, "OnPressed".into(), Cause::World))
        );
        assert_eq!(
            r("HLAMP 3 WDOOR id=5 flags=130 at=none by=player"),
            Some(Report::Door {
                id: 5,
                flags: 130,
                at: None,
                by: Cause::Player,
                side: 0,
            })
        );
        match r("HLAMP 3 WDOOR id=5 flags=2 at=1.00,2.00,3.00,0.00,-20.00,0.00").unwrap() {
            Report::Door {
                at: Some(t),
                by,
                side,
                ..
            } => {
                assert_eq!(t.ang[1], -20.0);
                assert_eq!(by, Cause::World);
                assert_eq!(side, 0, "an older addon's line has no side");
            }
            other => panic!("{other:?}"),
        }
        // HM-360: which way it turned.
        for (text, want) in [("1", DOOR_CCW), ("2", DOOR_CW), ("0", 0), ("x", 0)] {
            let line = format!("HLAMP 3 WDOOR id=5 flags=130 at=none by=player side={text}");
            match r(&line).unwrap() {
                Report::Door { side, .. } => assert_eq!(side, want, "{line}"),
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(door_open_output(DOOR_CCW), "OnOpenCcw");
        assert_eq!(door_open_output(DOOR_CW), "OnOpenCw");
        assert_eq!(door_open_output(0), "OnOpen");
        assert_eq!(output_flags("OnOpenCw"), (flags::OPEN, 0));
        match r("HLAMP 3 WMOVE list=1:1.00,2.00,3.00,0.00,90.00,0.00|2:0,0,0,0,0,0,5,-6,7.5,1")
            .unwrap()
        {
            Report::Move(l) => {
                assert_eq!(l.len(), 2);
                assert_eq!(l[0].id, 1);
                assert_eq!(l[0].at.ang[1], 90.0);
                assert_eq!((l[0].vel, l[0].fast), ([0.0; 3], false));
                assert_eq!((l[1].vel, l[1].fast), ([5.0, -6.0, 7.5], true));
            }
            other => panic!("{other:?}"),
        }
        assert!(
            Report::from_tagged(&parse("HLAMP 3 WMOVE list=1:1,2,3,4,5,6,7").unwrap()).is_err()
        );
        assert_eq!(r("HLAMP 3 WCLAIM id=7"), Some(Report::Claim(7)));
        // HM-339: a client's own grenade exploded, shared or its game's alone.
        assert_eq!(
            r("HLAMP 3 WBLAST id=7 at=1,-2.5,3"),
            Some(Report::Blast(Some(7), [1.0, -2.5, 3.0]))
        );
        assert_eq!(
            r("HLAMP 3 WBLAST id=- at=10,20,-14"),
            Some(Report::Blast(None, [10.0, 20.0, -14.0]))
        );
        assert!(Report::from_tagged(&parse("HLAMP 3 WBLAST id=- at=1,2").unwrap()).is_err());
        assert!(Report::from_tagged(&parse("HLAMP 3 WBLAST id=x at=1,2,3").unwrap()).is_err());
        match r("HLAMP 3 WREST id=7 at=1,2,3,4,5,6").unwrap() {
            Report::Rest(7, t, false) => assert_eq!(t.pos, [1.0, 2.0, 3.0]),
            other => panic!("{other:?}"),
        }
        // HM-74: a tied prop's swing (host), and a client's player's swing.
        match r("HLAMP 3 WREST id=7 at=1,2,3,-76,12,0 tied=1").unwrap() {
            Report::Rest(7, t, true) => assert_eq!(t.ang[0], -76.0),
            other => panic!("{other:?}"),
        }
        match r("HLAMP 3 WSWING id=7 at=1,2,3,-76,12,0").unwrap() {
            Report::Swing(7, t) => assert_eq!(t.ang[0], -76.0),
            other => panic!("{other:?}"),
        }
        // HM-79: a tied prop came loose.
        assert_eq!(r("HLAMP 3 WLOOSE id=7"), Some(Report::Loose(7)));
        assert_eq!(loose_command(7), "hlamp_wloose 7");
        assert_eq!(
            r("HLAMP 3 WHOLD id=7 hand=- at=none"),
            Some(Report::Hold(7, None))
        );
        match r("HLAMP 3 WHOLD id=7 hand=1 at=1,2,3,4,5,6").unwrap() {
            Report::Hold(7, Some((1, t, None))) => assert_eq!(t.ang, [4.0, 5.0, 6.0]),
            other => panic!("{other:?}"),
        }
        // HM-358: with the hand where it was at the same moment.
        match r("HLAMP 3 WHOLD id=7 hand=0 at=1,2,3,4,5,6 hat=7,8,9,0,90,0").unwrap() {
            Report::Hold(7, Some((0, t, Some(h)))) => {
                assert_eq!(t.pos, [1.0, 2.0, 3.0]);
                assert_eq!(h.ang, [0.0, 90.0, 0.0]);
            }
            other => panic!("{other:?}"),
        }
        match r("HLAMP 3 WSPAWN n=990 i=991 class=npc_headcrab name=- model=- at=1,2,3,0,0,0")
            .unwrap()
        {
            Report::Spawn { n, name, model, .. } => {
                assert_eq!((n, name.as_str(), model.as_str()), (990, "", ""));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(r("HLAMP 3 PONG id=1"), None);
        assert!(Report::from_tagged(&parse("HLAMP 3 WHP id=x hp=1").unwrap()).is_err());
    }

    #[test]
    fn ids_commands_fit_the_console_and_end_with_ready() {
        let ids: Vec<(u32, u32)> = (0..1400).map(|n| (n, 100_000 + n)).collect();
        let cmds = ids_commands(&ids);
        assert_eq!(cmds.last().unwrap(), "hlamp_wready");
        let mut back = Vec::new();
        for c in &cmds[..cmds.len() - 1] {
            assert!(c.len() <= MAX_COMMAND, "{} characters", c.len());
            assert_eq!(c.split_whitespace().count(), 2, "one argument");
            for pair in c["hlamp_wids ".len()..].split(',') {
                let (n, id) = pair.split_once('_').unwrap();
                back.push((n.parse().unwrap(), id.parse().unwrap()));
            }
        }
        assert_eq!(back, ids);
        assert_eq!(ids_commands(&[]), vec!["hlamp_wready".to_string()]);
    }

    #[test]
    fn transforms_go_to_the_game_exactly() {
        let q = QTransform {
            pos: [1, -33, 0],
            ang: [-1, 18000, 4550],
        };
        let c = vec![own_command(7, Mode::Host, Some(&q), false)];
        assert_eq!(
            c,
            vec!["hlamp_wown 7 host 0.03125 -1.03125 0 -0.01 180 45.5".to_string()]
        );
        // What the game is told quantises back to the same numbers.
        let words: Vec<f32> = c[0]
            .split_whitespace()
            .skip(3)
            .map(|w| w.parse().unwrap())
            .collect();
        let t = Transform {
            pos: [words[0], words[1], words[2]],
            ang: [words[3], words[4], words[5]],
        };
        assert_eq!(QTransform::from_transform(&t), q);
        assert_eq!(
            own_command(7, Mode::Player, None, false),
            "hlamp_wown 7 player"
        );
        assert_eq!(
            own_command(7, Mode::Host, Some(&q), true),
            "hlamp_wown 7 host 0.03125 -1.03125 0 -0.01 180 45.5 tied"
        );
        assert_eq!(
            park_command(7, &q, true),
            "hlamp_wpark 7 0.03125 -1.03125 0 -0.01 180 45.5 tied"
        );
        assert_eq!(
            do_command(7, &Action::Swing(q), Some(1)),
            "hlamp_wdo 7 swing 0.03125,-1.03125,0,-0.01,180,45.5"
        );
        assert_eq!(ride_command(7, None), "hlamp_wride 7 -");
        assert_eq!(
            ride_command(7, Some((2, 1, &q))),
            "hlamp_wride 7 2 1 0.03125 -1.03125 0 -0.01 180 45.5"
        );
        let m = move_commands(&[(
            4,
            Transform {
                pos: [1.004, -2.5, 3.0],
                ang: [0.0, 90.0, -45.126],
            },
            [120.4, -3.6, 0.0],
        )]);
        assert_eq!(
            m,
            vec!["hlamp_wmove 4 1.00 -2.50 3.00 0.00 90.00 -45.13 120 -4 0"]
        );
    }

    #[test]
    fn commands_are_single_words_where_needed() {
        let st = |flags: u16, health: Option<i32>| EntState {
            flags,
            health,
            ..EntState::default()
        };
        assert_eq!(set_command(3, &st(5, None)), "hlamp_wset 3 5 - 0 -");
        assert_eq!(set_command(3, &st(0, Some(-2))), "hlamp_wset 3 0 -2 0 -");
        assert_eq!(
            restore_command(3, &st(2, Some(40))),
            "hlamp_wset 3 2 40 0 - force"
        );
        let door = EntState {
            flags: flags::OPEN,
            count: 4,
            rest: Some(QTransform {
                pos: [32, 64, -16],
                ang: [0, 9000, 0],
            }),
            ..EntState::default()
        };
        assert_eq!(set_command(7, &door), "hlamp_wset 7 2 - 4 1 2 -0.5 0 90 0");
        assert_eq!(do_command(3, &Action::Remove, None), "hlamp_wdo 3 remove");
        // HM-339: a client's grenade's blast, with or without a shared id.
        let at = hlamp_net::world::quantise_pos([1500.5, -20.0, -6.25]);
        assert_eq!(
            do_command(hlamp_net::world::NO_ENTITY, &Action::Blast(at), Some(1)),
            "hlamp_wblast 1 1500.5 -20 -6.25 -"
        );
        assert_eq!(
            do_command(9, &Action::Blast(at), None),
            "hlamp_wblast - 1500.5 -20 -6.25 9"
        );
        assert_eq!(
            do_command(3, &Action::Event("On Pressed;quit".into()), None),
            "hlamp_wdo 3 fire On_Pressed_quit"
        );
        assert_eq!(
            do_command(3, &Action::Event("OnStartTouch".into()), Some(2)),
            "hlamp_wdo 3 fire OnStartTouch 2"
        );
        assert_eq!(
            spawn_command(9, "npc_headcrab", "", &QTransform::default(), "a b"),
            "hlamp_wspawn 9 npc_headcrab - 0 0 0 0 0 0 a_b"
        );
        // HM-82: the transform keeps its six places when unknown.
        assert_eq!(
            revive_as_command(9, None, "prop_physics", "", "a b"),
            "hlamp_wrevive 9 - - - - - - prop_physics - a_b"
        );
        assert_eq!(
            revive_as_command(9, Some(&QTransform::default()), "item_x", "m.vmdl", ""),
            "hlamp_wrevive 9 0 0 0 0 0 0 item_x m.vmdl -"
        );
    }

    #[test]
    fn kinds_of_entity() {
        assert!(is_door("prop_door_rotating_physics"));
        assert!(is_door("func_door_rotating"));
        assert!(!is_door("func_movelinear"));
        assert_eq!(press_output("func_physical_button"), Some("OnIn"));
        assert_eq!(press_output("func_button"), Some("OnPressed"));
        assert_eq!(press_output("prop_animinteractable"), None);
        assert!(is_touch_trigger("trigger_once"));
        assert!(!is_touch_trigger("trigger_look"));
        assert!(is_action("OnStartTouch") && !is_action("OnOpen"));
        assert_eq!(output_flags("OnIn"), (0, 0));
        assert_eq!(output_flags("OnPowerOn"), (flags::ON, 0));
        assert_eq!(output_flags("OnPowerOff"), (0, flags::ON));
        assert_eq!(output_flags("OnFenceOn"), (flags::ON, 0));
        assert_eq!(output_flags("OnFenceOff"), (0, flags::ON));
        assert!(!is_action("OnFenceOn"));
        // A fence is not a puzzle the puzzles step solves.
        assert_eq!(puzzle_kind("func_combine_barrier"), None);
        assert_eq!(output_flags("OnCompletionA"), (flags::SOLVED, 0));
        assert_eq!(puzzle_kind("info_hlvr_holo_hacking_plug"), Some("hack"));
        assert_eq!(puzzle_kind("prop_physics"), None);
        assert_eq!(puzzle_kind("point_grabbable"), Some("aim")); // HM-361
        assert_eq!(
            do_command(4, &Action::Progress(250), Some(1)),
            "hlamp_wdo 4 progress 250"
        );
        let t = parse("HLAMP 3 WPROG id=9 value=730 by=player").unwrap();
        assert_eq!(
            Report::from_tagged(&t).unwrap(),
            Some(Report::Progress(9, 730, Cause::Player))
        );
    }

    /// The addon's flag numbers are the session's.
    #[test]
    fn flag_numbers_match_lua() {
        // Every addon Lua file, CRLF made LF (HM-61).
        let lua = crate::addon_lua();
        for (name, v) in [
            ("REMOVED", flags::REMOVED),
            ("OPEN", flags::OPEN),
            ("LOCKED", flags::LOCKED),
            ("FIRED", flags::FIRED),
            ("SOLVED", flags::SOLVED),
            ("BROKEN", flags::BROKEN),
            ("ON", flags::ON),
            ("MOVING", flags::MOVING),
        ] {
            let want = format!("WF_{name} = {v}\n");
            assert!(
                lua.contains(&want),
                "the addon's Lua should say `{}`",
                want.trim()
            );
        }
        // HM-53: the parts a shot hits.
        use hlamp_net::enemies::group;
        for (name, v) in [
            ("GENERIC", group::GENERIC),
            ("HEAD", group::HEAD),
            ("CHEST", group::CHEST),
        ] {
            let want = format!("local G_{name} = {v}\n");
            assert!(
                lua.contains(&want),
                "the addon's Lua should say `{}`",
                want.trim()
            );
        }
        use hlamp_net::enemies::anim;
        for (name, v) in [
            ("IDLE", anim::IDLE),
            ("WALK", anim::WALK),
            ("RUN", anim::RUN),
            ("ATTACK", anim::ATTACK),
            ("ATTACK2", anim::ATTACK2),
            ("FLINCH", anim::FLINCH),
            ("THREAT", anim::THREAT),
        ] {
            let want = format!("A_{name} = {v}\n");
            assert!(
                lua.contains(&want),
                "the addon's Lua should say `{}`",
                want.trim()
            );
        }
    }

    /// HM-92: the addon shares Combine fences and names their changes with
    /// the outputs [`output_flags`] turns into the ON flag.
    #[test]
    fn fences_match_lua() {
        let lua = crate::addon_lua();
        // The SHARED list, in whichever addon file holds it.
        let shared = crate::addon_lua_files()
            .into_iter()
            .find_map(|(_, text)| {
                let rest = text.split("local SHARED = {").nth(1)?;
                Some(rest.split("\n}").next()?.to_string())
            })
            .expect("the addon's Lua has its SHARED list");
        assert!(shared.contains("\"func_combine_barrier\""));
        for out in ["OnFenceOn", "OnFenceOff"] {
            assert!(
                lua.contains(&format!("\"{out}\"")),
                "the addon reports {out}"
            );
            assert_ne!(output_flags(out), (0, 0));
        }
        assert!(lua.contains("func_combine_barrier = { kind = \"fence\""));
        assert!(lua.contains("fences = {\n"), "S.MAP_KEYS has its fences");
    }

    #[test]
    fn enemy_lines_and_commands() {
        let t = crate::protocol::parse(
            "HLAMP 3 WNPC list=12:1.5,-2.25,336.00,0.00,90.50,0.00,3|13:0,0,0,0,0,0,0",
        )
        .unwrap();
        let Ok(Some(Report::Npc(list))) = Report::from_tagged(&t) else {
            panic!("not a WNPC report");
        };
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, 12);
        assert_eq!(list[0].anim, 3);
        assert_eq!(list[0].at.pos, [1.5, -2.25, 336.0]);
        assert_eq!(list[0].at.ang[1], 90.5);
        let bad = crate::protocol::parse("HLAMP 3 WNPC list=12:1,2,3,0,0,0").unwrap();
        assert!(Report::from_tagged(&bad).is_err());
        let t = crate::protocol::parse("HLAMP 3 WHIT id=12 dmg=10 by=player").unwrap();
        assert_eq!(
            Report::from_tagged(&t),
            Ok(Some(Report::Hit(12, 10, Cause::Player, None)))
        );
        // HM-53: a shot carries the part, the point and the direction.
        let t = crate::protocol::parse(
            "HLAMP 3 WHIT id=12 dmg=8 by=player grp=head at=1.5,-0.25,2 dir=0.6,0.8,0",
        )
        .unwrap();
        let shot = hlamp_net::world::Shot {
            dmg: 8,
            group: hlamp_net::enemies::group::HEAD,
            at: [6, -1, 8],
            dir: [600, 800, 0],
        };
        assert_eq!(
            Report::from_tagged(&t),
            Ok(Some(Report::Hit(12, 8, Cause::Player, Some(shot))))
        );
        assert_eq!(
            do_command(12, &Action::Shot(shot), None),
            "hlamp_wdo 12 shot 8 head 1.5,-0.25,2 0.6,0.8,0"
        );
        let bad = crate::protocol::parse(
            "HLAMP 3 WHIT id=12 dmg=8 by=player grp=knee at=0,0,0 dir=1,0,0",
        )
        .unwrap();
        assert!(Report::from_tagged(&bad).is_err());
        // HM-52: an enemy's look; a bad one is refused, never passed on.
        let jacket = "models/creatures/zombie_classic/zombie_jacket.vmdl";
        let line = format!(
            "HLAMP 3 WLOOK id=12 look=1790905671,6478392321118212,100,255,255,255,{jacket}"
        );
        let t = crate::protocol::parse(&line).unwrap();
        let look = format!("1790905671,6478392321118212,100,255,255,255,{jacket}");
        assert_eq!(
            Report::from_tagged(&t),
            Ok(Some(Report::Look(12, look.clone())))
        );
        assert_eq!(
            look_command(12, &look),
            Some(format!("hlamp_wlook 12 {look}"))
        );
        assert_eq!(look_command(12, "1,2,3;quit"), None);
        let t = crate::protocol::parse("HLAMP 3 WLOOK id=12 look=1,2,x").unwrap();
        assert!(Report::from_tagged(&t).is_err());
        let t = crate::protocol::parse(
            "HLAMP 3 WSCRIPT id=7 s=act,0,350,270,-737,1069,385,zombie_act_busy_wall_lean_facing,zombie_act_busy_train_window_wander_02,-",
        )
        .unwrap();
        match Report::from_tagged(&t) {
            Ok(Some(Report::Script(7, Some(s)))) => {
                assert!(s.act && !s.looped);
                assert_eq!(s.started, 350);
                assert_eq!(
                    script_command(7, Some(&s), 120),
                    "hlamp_wscript 7 act 0 120 270 zombie_act_busy_wall_lean_facing zombie_act_busy_train_window_wander_02 -"
                );
            }
            other => panic!("{other:?}"),
        }
        let t = crate::protocol::parse("HLAMP 3 WSCRIPT id=7 s=-").unwrap();
        assert_eq!(Report::from_tagged(&t), Ok(Some(Report::Script(7, None))));
        assert_eq!(script_command(7, None, 0), "hlamp_wscript 7 -");
        let t =
            crate::protocol::parse("HLAMP 3 WSCRIPT id=7 s=act,0,1,2,3,4,5,a;quit,-,-").unwrap();
        assert!(Report::from_tagged(&t).is_err());
        let mut ss = crate::maps::ScriptSeq {
            name: "4517_ss_zombie_lean_on_pillar".into(),
            target: "4517_npc_zombie_leaning_on_wall".into(),
            flags: 240,
            at: [-736.875, 1068.9558, 384.6284],
            yaw: 270.0,
            idle: "zombie_act_busy_wall_lean_facing_idle".into(),
            entry: "zombie_act_busy_wall_lean_facing".into(),
            play: "zombie_act_busy_train_window_wander_02".into(),
            looped: true,
            ..Default::default()
        };
        assert_eq!(
            ss_command(&ss).as_deref(),
            Some("hlamp_wss 4517_ss_zombie_lean_on_pillar 4517_npc_zombie_leaning_on_wall 240 1 -736.9 1069.0 384.6 270.0 zombie_act_busy_wall_lean_facing_idle zombie_act_busy_wall_lean_facing zombie_act_busy_train_window_wander_02 -")
        );
        ss.play = "x;quit".into();
        assert_eq!(ss_command(&ss), None);

        let t = crate::protocol::parse(
            "HLAMP 3 WACT slot=1 in=SetAnchorParent p=elev_base_ent d=250 ok=1",
        )
        .unwrap();
        assert_eq!(
            Report::from_tagged(&t),
            Ok(Some(Report::Act {
                slot: 1,
                input: "SetAnchorParent".into(),
                param: "elev_base_ent".into(),
                delay_ms: 250
            }))
        );
        // An input the host never sends (Kill) is no report.
        let t = crate::protocol::parse("HLAMP 3 WACT slot=1 in=Kill p=- d=0 ok=0").unwrap();
        assert_eq!(Report::from_tagged(&t), Ok(None));
        assert_eq!(
            act_command("SetDamageFilter", "damage_filter_grenade", 0).as_deref(),
            Some("hlamp_wact SetDamageFilter damage_filter_grenade 0")
        );
        assert_eq!(act_command("SetHealth", "1;quit", 0), None);

        let t = crate::protocol::parse("HLAMP 3 WNPCHIT slot=2 id=12 dmg=10").unwrap();
        assert_eq!(
            Report::from_tagged(&t),
            Ok(Some(Report::Attack {
                slot: 2,
                id: 12,
                dmg: 10
            }))
        );
        let t = Transform {
            pos: [1.0, 2.5, -3.0],
            ang: [0.0, 179.99, 0.0],
        };
        assert_eq!(
            npc_commands(&[(7, t, 2)]),
            vec!["hlamp_wnpc 7 1.00 2.50 -3.00 0.00 179.99 0.00 2".to_string()]
        );
        assert_eq!(hurt_command(7, 15), "hlamp_whurt 15 7");
    }

    #[test]
    fn story_cues_are_read_and_played() {
        use hlamp_net::cues::{Cue, Kind};
        let t = crate::protocol::parse(
            "HLAMP 3 WCUE id=572 in=SpeakConcept p=speech%3Abarnacle_warning d=10 k=once",
        )
        .unwrap();
        assert_eq!(
            Report::from_tagged(&t),
            Ok(Some(Report::Cue {
                id: 572,
                input: "SpeakConcept".into(),
                param: "speech%3Abarnacle_warning".into(),
                delay_ms: 10,
                kind: Kind::Once,
            }))
        );
        let t = crate::protocol::parse("HLAMP 3 WCUE id=1 in=Start p=- d=0 k=loud").unwrap();
        assert!(Report::from_tagged(&t).is_err());
        let c = Cue::next(None, "Close", "-", 5, 0, Kind::State);
        assert_eq!(cue_command(40, &c, 250), "hlamp_wcue 40 Close - 250");
    }
}
