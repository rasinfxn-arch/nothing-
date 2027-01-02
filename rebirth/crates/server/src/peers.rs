//! Other players. Everybody who plays here has a server of their own on this computer, and a number: the first is whoever
//! owns the computer. At 127.0.0.N, an address that never leaves it, each tells the others ten times a second where its hero is, what it looks like and what it does, and shows
//! its own game the heroes of the others that are on the same map.
//!
//! One message is one JSON object in one packet between two such addresses: `{"who", "run", "name", "map", "at", ...}` with
//! what happened in the last seconds in `did`, so that a lost packet loses nothing; and now and then `{"who", "run",
//! "body"}`, everything the game is told about that hero as it comes into sight.
use crate::codec::Read;
use crate::conn::Conn;
use crate::interest::{Appear, Change};
use crate::part::Part;
use crate::world_push::{asked, tick_of};
use crate::{arena, avatar, clock, data, entity, facing, fields::Fields};
use crate::arena::{Abroad, Folk};
use crate::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::net::UdpSocket;
use std::sync::Mutex;

/// Where a server listens for the others.
pub const PORT: u16 = 20791;
/// So many can play together: 127.0.0.1, 127.0.0.2 and so on.
pub const MOST: u8 = 8;
/// The upper half of their numbers in the world: nobody recorded has these.
const NUMBERS: u64 = 0x0004_7e58_0000_0000;
/// Seconds something that happened is told again, and after which a silent player is gone.
const AGAIN: f64 = 1.5;
const SILENT: f64 = 4.;
/// A game says ten times a second where its hero is, and nothing at all while it stands. After so many seconds of nothing it does,
/// or the others would see it slide on for ever as fast as it was.
const STANDS: f64 = 0.45;
/// Everything about a hero goes out this often even if nothing changed, for whoever just came.
const BODY_EVERY: f64 = 2.;
/// The parts of a hero others are told about: how it moves, who it is and what it wears, its health, how it holds itself. A
/// person of the city has these too, and the other heroes are made from one: DCUO takes only one hero of the sort that is
/// the player's own, and ends when a second one comes. What it learned, its bag and its journal are its own business.
const SHOWN: [i32; 4] = [MOVES, 5, 8, 15];
/// Where it is and how it gets around.
const MOVES: i32 = 2;
/// Changes to a hero that others see too.
const SEEN: [i32; 3] = [5, 8, 15];
/// Not using a power for longer than so many seconds is all the same.
const IDLE: f64 = 60.;
/// More of these in one packet and it would not fit.
const LARGEST: usize = 24_000;

/// When, where, and where it looked.
pub type Point = (f64, [f64; 3], f64);
/// So many points of its way go out each time: a few more than are new, as one may get lost.
const POINTS: usize = 12;

/// What one server says of its hero.
#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct State {
    pub who: u8,
    /// Another number every time the server starts, so nobody takes a new one's for old news.
    pub run: u32,
    pub name: String,
    pub map: String,
    pub at: [f64; 3],
    pub facing: [f64; 3],
    /// Metres a second.
    pub speed: [f64; 3],
    pub moving: bool,
    /// What the game itself says of how its hero moves, as it said it.
    pub input: Vec<i64>,
    /// Its number in its own game, which stands in what it did.
    pub key: u64,
    /// Which body the others should have by now.
    pub body: u32,
    /// (number, what its own game was told)
    pub did: Vec<(u32, String)>,
    /// It boosts.
    pub boosts: bool,
    /// Where it came down hard or went through something: (number, where, how far around, whether it burns there)
    pub blows: Vec<(u32, [f64; 3], f64, bool)>,
    /// It is on its feet.
    pub alive: bool,
    /// How much of its health it has, 0 to 1.
    pub health: f64,
    /// The people its server put into the world, and what this hero did to those of others: (number, whom, how much).
    pub folk: Vec<Folk>,
    pub hits: Vec<(u32, i64, i64)>,
    /// The last hit of each other player that has counted.
    pub counted: Vec<(u8, u32)>,
    /// What its people did to other heroes: (number, which player's, what).
    pub strikes: Vec<(u32, u8, Strike)>,
    /// The bosses it leads, as its own layer shows them; how often the ground shook; and which were beaten: (number, name, cash, might)
    pub boss: Json,
    pub thuds: u32,
    /// The doors it opened or shut on this map: (number, where, whether it is open now).
    pub doors: Vec<(u64, [f64; 3], bool)>,
    /// What its hero and the bosses it leads shoot (`shots.rs`).
    pub shots: Vec<crate::shots::Word>,
    pub gone: Vec<crate::shots::Rest>,
    /// The moves its hero does that DCUO has no effects for (`looks.rs`).
    pub looks: Vec<crate::looks::Word>,
    pub wins: Vec<(u32, String, i64, i64)>,
    /// The cars its server drives through the city (`traffic`).
    pub cars: Vec<crate::traffic::Word>,
    /// Whom its hero holds, and how; from whom it got away; what it says; and the cash it gave: (number, to whom, how much) (`social`).
    pub holds: Option<(u8, u8)>,
    pub refuses: Option<u8>,
    pub words: Vec<crate::social::Word>,
    pub gifts: Vec<(u32, u8, i64)>,
    /// What time it is in the cities, as this server has it: the host's counts (`daytime`).
    pub time: Option<crate::daytime::Time>,
    /// And the weather.
    #[serde(default)]
    pub weather: Option<u8>,
    /// It fights its friends for fun (`spar`).
    #[serde(default)]
    pub spars: bool,
    /// It is one of the bosses now (`bosses::forms`): its number among this server's people.
    pub plays: Option<i64>,
    /// The health it has left, and all of it.
    pub pool: (i64, i64),
    /// Whom its hero has rammed and carries: the number, where, and how fast it goes there (`ram`).
    pub rams: Option<(i64, [f64; 3], [f64; 3])>,
    /// The web it hangs on or swings on: its number, which hand (0: the right one), where it holds, whether that is a wall, and whether its hero
    /// only hangs there.
    pub web: Option<(u32, u8, [f64; 3], bool, bool)>,
    /// The way it takes while its own layer moves it: whether that is over, and the last points of it, each with its time and where it looked.
    pub track: Option<(bool, Vec<Point>)>,
    /// Things of others it took away or put somewhere else: whose, and which.
    pub took: Vec<(u8, u32)>,
    /// What it drives: what that is, its colour, and how far it steers, how fast it goes, and how it is tilted.
    pub rides: Option<(String, u8, [f64; 4])>,
    /// The home it has as long as it plays, and since when.
    pub home: Option<(String, f64)>,
    /// Its own game has it in a fight.
    pub fights: bool,
    /// The colour its player gave its power, what that power is called, and for how many seconds it has not been used: for the effects of
    /// everybody's powers in everybody's own colour (`tint` in the layer).
    pub dye: Option<Dye>,
    /// And the one it gave its auras.
    pub aura: Option<Dye>,
    /// How wide and how high its player stretched its hero (`shape`).
    #[serde(default)]
    pub shape: Option<[f64; 2]>,
    /// What it broke of the buildings that break.
    pub wrecks: Vec<crate::wrecks::Wreck>,
    pub power: String,
    pub idle: f64,
}

/// What a player picked in the Power Color Changer.
#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Dye {
    pub color: [u8; 3],
    /// It goes through all colours.
    pub rainbow: bool,
    /// How much of what is white gets the colour too, 0 to 1.
    pub white: f64,
}

/// What somebody of another player's does to the hero.
#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Strike {
    pub points: i64,
    /// Or this share of all its health, for somebody of that level of might.
    pub share: f64,
    pub level: i64,
    pub knocked: bool,
    /// It is thrown across the city, that way, and so many meters.
    pub thrown: Option<f64>,
    #[serde(default)]
    pub far: f64,
    /// It is no harm at all: that hero has beaten this one.
    #[serde(default)]
    pub beat: bool,
}

#[derive(Serialize, Deserialize)]
struct Body {
    who: u8,
    run: u32,
    body: u32,
    whole: String,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Said {
    Scene(Scene),
    Body(Body),
    State(State),
}

/// What a player put into the world, in pages: `pages` of them, of which this is one.
#[derive(Clone, Serialize, Deserialize)]
struct Scene {
    who: u8,
    version: u32,
    page: usize,
    pages: usize,
    things: Vec<crate::props::Thing>,
}

/// Another player's hero.
#[derive(Clone)]
pub struct Peer {
    pub state: State,
    whole: Option<(u32, Appear)>,
    heard: f64,
    /// The last of its impacts that was passed on. What happened before it came is not.
    blows: Option<u32>,
}

struct Peers {
    /// What a friend's hit did to this server's own hero, until it is told (`spar`).
    own: Vec<Strike>,
    socket: UdpSocket,
    mine: State,
    whole: Option<Appear>,
    did: VecDeque<(u32, f64, String)>,
    last: u32,
    told: f64,
    /// Where the hero was, for its speed.
    before: Option<(f64, [f64; 3])>,
    /// When its game last said where it is.
    said: f64,
    others: BTreeMap<u8, Peer>,
    abroad: Abroad,
    /// When each thing that is told again and again happened, by its number.
    since: VecDeque<(u32, f64)>,
    numbers: u32,
    /// Something was heard that can't be read, and that was noted.
    puzzled: bool,
    /// The last of each other player's strikes, wins and thuds that this one has taken.
    taken: HashMap<u8, (u32, u32, u32)>,
    /// And the last of each one's gifts.
    given: HashMap<u8, u32>,
    /// The last thing it did that went out, and whether it moved since; and whether something of the others is not shown yet.
    out: (u32, bool),
    news: bool,
    /// When the hero last used its power.
    acted: f64,
    /// When its layer last said where it is, and whom that moves by itself, as it said at that time.
    tracked: f64,
    follows: (Vec<u8>, f64),
    /// What its hero holds on to, as the others saw it begin.
    holds: Option<u32>,
    /// What its player put into the world, with a number that changes when that does; None: not read yet. The others', and what came of it so far.
    scene: Option<(u32, Vec<crate::props::Thing>)>,
    scenes: BTreeMap<u8, (u32, Vec<crate::props::Thing>)>,
    pages: BTreeMap<u8, (u32, Vec<Option<Vec<crate::props::Thing>>>)>,
    showed: f64,
}

static PEERS: Mutex<Option<Peers>> = Mutex::new(None);

fn with<T>(what: impl FnOnce(&mut Peers) -> T) -> Option<T> {
    PEERS.lock().ok()?.as_mut().map(what)
}

/// Others are only looked for when whoever starts this server says which player it is for (DCUO_PEERS=1 and up).
pub fn open() -> std::io::Result<()> {
    let Some(who) = std::env::var("DCUO_PEERS").ok().and_then(|who| who.parse().ok()).filter(|who| (1..=MOST).contains(who)) else { return Ok(()) };
    let socket = UdpSocket::bind((std::net::Ipv4Addr::new(127, 0, 0, who), PORT))?;
    socket.set_nonblocking(true)?;
    let run = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |since| since.as_millis() as u32);
    let mine = State { who, run, ..State::default() };
    eprintln!("    others: this is player {}", mine.who);
    *PEERS.lock().map_err(|_| std::io::Error::other("others"))? = Some(Peers { own: Vec::new(), socket, mine, whole: None, did: VecDeque::new(), last: 0, told: 0., before: None, said: 0., others: BTreeMap::new(), abroad: Abroad::default(), since: VecDeque::new(), numbers: 0, puzzled: false, taken: HashMap::new(), given: HashMap::new(), out: (0, false), news: false, acted: f64::NEG_INFINITY, tracked: 0., follows: (Vec::new(), 0.), holds: None, scene: None, scenes: BTreeMap::new(), pages: BTreeMap::new(), showed: 0. });
    Ok(())
}

pub fn is_open() -> bool {
    with(|_| ()).is_some()
}

/// The hero comes into sight on its own map: this is all its game is told about it.
pub fn came(name: &[u8], key: u64, said: &[u8]) {
    with(|peers| {
        let Some(mut whole) = Appear::read(&mut Read::new(said.get(4..).unwrap_or_default())) else { return };
        whole.parts.retain(|part| SHOWN.contains(&part.0));
        (peers.mine.name, peers.mine.key) = (String::from_utf8_lossy(name).into_owned(), key);
        (peers.whole, peers.told) = (Some(whole), 0.);
        peers.mine.body += 1;
    });
}

/// The game says where its hero is.
pub fn hero_at(map: &[u8], at: [u32; 3], looks: [u32; 3], moving: bool, input: Vec<i64>) {
    let floats = |three: [u32; 3]| three.map(|bits| f64::from(f32::from_bits(bits)));
    let now = clock::now();
    with(|peers| {
        peers.said = now;
        let (at, map) = (floats(at), String::from_utf8_lossy(map).into_owned());
        let far = |from: [f64; 3]| (0..3).map(|n| (at[n] - from[n]).powi(2)).sum::<f64>().sqrt();
        match peers.before {
            Some((when, from)) if map == peers.mine.map && now - when < 1. && far(from) / (now - when).max(0.05) < 400. => {
                // Reports often come two at a time; so short a time says nothing.
                if now - when >= 0.06 {
                    peers.mine.speed = std::array::from_fn(|n| (at[n] - from[n]) / (now - when));
                    peers.before = Some((now, at));
                }
            }
            _ => (peers.mine.speed, peers.before) = ([0.; 3], Some((now, at))),
        }
        if map != peers.mine.map {
            peers.mine.doors.clear();
        }
        (peers.mine.map, peers.mine.at, peers.mine.facing, peers.mine.moving, peers.mine.input) = (map, at, floats(looks), moving, input);
        peers.out.1 = true;
    });
}

/// The hero opened or shut a door.
pub fn door(at: [f64; 3], open: bool) {
    with(|peers| {
        // The same door again: only what it is now counts.
        peers.mine.doors.retain(|door| (0..3).any(|n| (door.1[n] - at[n]).abs() > 0.5));
        let number = (u64::from(peers.mine.who) << 48) | (clock::now() * 1000.) as u64 & 0xffff_ffff_ffff;
        peers.mine.doors.push((number, at, open));
        let many = peers.mine.doors.len();
        if many > 24 {
            peers.mine.doors.drain(..many - 24);
        }
    });
}

/// What the others did to the doors of a map.
pub fn doors(map: &str) -> Vec<(u64, [f64; 3], bool)> {
    let mut all: Vec<_> = others().into_iter().filter(|other| other.map == map).flat_map(|other| other.doors).collect();
    all.sort_by_key(|door| door.0 & 0xffff_ffff_ffff);
    all
}

/// What is over of what the others on this map did.
pub fn gone(map: &str) -> Vec<crate::shots::Rest> {
    others().into_iter().filter(|other| other.map == map).flat_map(|other| other.gone).collect()
}

/// What the others on this map shoot.
pub fn shots(map: &str) -> Vec<crate::shots::Word> {
    others().into_iter().filter(|other| other.map == map).flat_map(|other| other.shots).collect()
}

/// The moves of the others on this map that DCUO has no effects for, as their layers show them: (number, whose, which way that one looks,
/// what was said).
pub fn looks(map: &str) -> Vec<(u64, u8, f64, Json)> {
    others().into_iter().filter(|other| other.map == map).flat_map(|other| other.looks.into_iter().map(move |word| (word.0, other.who, word.1, word.2))).collect()
}

/// The cars of the others on this map.
pub fn cars(map: &str) -> Vec<crate::traffic::Word> {
    others().into_iter().filter(|other| other.map == map).flat_map(|other| other.cars).collect()
}

/// And those of this server.
pub fn drives(cars: Vec<crate::traffic::Word>) {
    with(|peers| peers.mine.cars = cars);
}

/// The hero has a web now: which hand, where it holds, whether that is a wall, and whether it only hangs there; or none.
pub fn web(web: Option<(u8, [f64; 3], bool, bool)>) {
    with(|peers| {
        // The same one stays the same.
        if web.is_none() || web != peers.mine.web.map(|web| (web.1, web.2, web.3, web.4)) {
            peers.mine.web = web.map(|(hand, top, wall, hangs)| (peers.number(), hand, top, wall, hangs));
        }
    });
}

/// The one it has now.
pub fn own_web() -> Option<(u8, [f64; 3], bool, bool)> {
    with(|peers| peers.mine.web.map(|web| (web.1, web.2, web.3, web.4))).flatten()
}

/// The webs of the others on this map, as the layer draws them.
pub fn webs(map: &str) -> Vec<(u8, u32, u8, [f64; 3], bool, bool)> {
    others().into_iter().filter(|other| other.map == map).filter_map(|other| other.web.map(|web| (other.who, web.0, web.1, web.2, web.3, web.4))).collect()
}

/// The hero's own layer moves it, and it is there now; or that is over.
pub fn track(point: Point, over: bool) {
    with(|peers| {
        let track = peers.mine.track.get_or_insert_default();
        if track.0 {
            track.1.clear();
        }
        track.0 = over;
        track.1.push(point);
        let many = track.1.len();
        track.1.drain(..many.saturating_sub(POINTS));
        peers.tracked = clock::now();
    });
}

/// The ways of the others on this map.
pub fn tracks(map: &str) -> Vec<(u8, bool, Vec<Point>)> {
    others().into_iter().filter(|other| other.map == map).filter_map(|other| other.track.map(|track| (other.who, track.0, track.1))).collect()
}

/// What the hero's player put into the world is this now.
pub fn scene(things: Vec<crate::props::Thing>) {
    with(|peers| {
        if peers.scene.as_ref().is_none_or(|scene| scene.1 != things) {
            let run = peers.mine.run as u32;
            peers.scene = Some((peers.scene.as_ref().map_or(run & 0xffff, |scene| scene.0).wrapping_add(1), things));
            peers.showed = 0.;
        }
    });
}

pub fn has_scene() -> bool {
    with(|peers| peers.scene.is_some()).unwrap_or(true)
}

/// Everything all players put on a map: whose it is and what. And a word for it that is another one when anything changed.
pub fn scenes(map: &str) -> (String, Vec<(u8, crate::props::Thing)>) {
    with(|peers| {
        let (mut word, mut all) = (String::new(), Vec::new());
        let mine = peers.scene.iter().map(|scene| (peers.mine.who, scene));
        // Whoever is gone takes along what it put there.
        for (who, (version, things)) in mine.chain(peers.scenes.iter().filter(|scene| peers.others.contains_key(scene.0)).map(|(who, scene)| (*who, scene))) {
            word += &format!("{who}.{version} ");
            all.extend(things.iter().filter(|thing| thing.map == map).map(|thing| (who, thing.clone())));
        }
        // What somebody took is gone at once, not only when its owner has heard of it.
        let took: Vec<(u8, u32)> = peers.mine.took.iter().chain(peers.others.values().flat_map(|peer| &peer.state.took)).copied().collect();
        if !took.is_empty() {
            word += &format!("{took:?}");
            all.retain(|one| !took.contains(&(one.0, one.1.id)));
        }
        (word, all)
    }).unwrap_or_default()
}

pub fn takes(who: u8, id: u32) {
    with(|peers| {
        peers.mine.took.push((who, id));
        let many = peers.mine.took.len();
        peers.mine.took.drain(..many.saturating_sub(24));
    });
}

/// What others took of this player's things.
pub fn taken() -> Vec<u32> {
    with(|peers| {
        let me = peers.mine.who;
        let has = |id: &u32| peers.scene.as_ref().is_some_and(|scene| scene.1.iter().any(|thing| thing.id == *id));
        peers.others.values().flat_map(|peer| &peer.state.took).filter(|took| took.0 == me).map(|took| took.1).filter(has).collect()
    }).unwrap_or_default()
}

pub fn rides(what: Option<(String, u8, [f64; 4])>) {
    with(|peers| peers.mine.rides = what);
}

/// The home of the hero here becomes that one, unless it is somebody's. Whoever had one before gives it up.
pub fn lives(home: &str) -> bool {
    with(|peers| {
        let free = peers.others.values().all(|peer| peer.state.home.as_ref().is_none_or(|has| has.0 != home));
        if free {
            let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |since| since.as_secs_f64());
            peers.mine.home = Some((home.to_owned(), since));
        }
        free
    }).unwrap_or(false)
}

/// Who has which home: what it is called, and who that is. Whoever plays no longer has none. Two who took one in the same moment: all servers
/// give it to the same one.
pub fn homes() -> Vec<(String, State)> {
    with(|peers| {
        let mine = peers.mine.clone();
        let mut all: Vec<State> = peers.others.values().map(|peer| peer.state.clone()).chain([mine]).filter(|one| one.home.is_some()).collect();
        let since = |one: &State| one.home.as_ref().map_or(0., |home| home.1);
        all.sort_by(|a, b| since(a).total_cmp(&since(b)).then(a.who.cmp(&b.who)));
        let mut out: Vec<(String, State)> = Vec::new();
        for one in all {
            let name = one.home.as_ref().map(|home| home.0.clone()).unwrap_or_default();
            if out.iter().all(|other| other.0 != name) {
                out.push((name, one));
            } else if one.who == peers.mine.who {
                peers.mine.home = None;
            }
        }
        out
    }).unwrap_or_default()
}

/// Whom the layer here moves by itself along such a way: the game hears nothing of where those are.
pub fn follows(whom: Vec<u8>) {
    with(|peers| peers.follows = (whom, clock::now()));
}

pub fn fights(yes: bool) {
    with(|peers| peers.mine.fights = yes);
}

/// The others saw the hero begin something that goes on while its button is held.
pub fn holds(ability: u32) {
    with(|peers| peers.holds = Some(ability));
}

/// It let go of that, told once; or it was something else.
pub fn lets_go(ability: u32) -> bool {
    with(|peers| peers.holds.take_if(|held| *held == ability).is_some()).unwrap_or(false)
}

/// The hero boosts, or no longer.
pub fn boosts(yes: bool) {
    with(|peers| peers.mine.boosts = yes);
}

/// The colours the player gave the hero's power and its auras, as the layer says them; and what that power is called.
pub fn dyed(dye: Option<Dye>, aura: Option<Dye>, power: &str) {
    with(|peers| {
        (peers.mine.dye, peers.mine.aura) = (dye, aura);
        if peers.mine.power != power {
            peers.mine.power = power.to_owned();
        }
    });
}

/// How the hero is stretched (`shape`).
pub fn shaped(shape: [f64; 2]) {
    with(|peers| peers.mine.shape = (shape != [1.; 2]).then_some(shape));
}

/// What the hero broke of buildings (`wrecks`).
pub fn wrecks(all: Vec<crate::wrecks::Wreck>) {
    with(|peers| peers.mine.wrecks = all);
}

/// The hero uses its power.
pub fn acts() {
    with(|peers| peers.acted = clock::now());
}

/// Everybody on this map, the hero here first: (player, its number in the game here, its power, how long that was not used, its colour, that of its auras,
/// how it is stretched).
pub fn dyes(map: &str) -> Vec<(u8, u64, String, f64, Option<Dye>, Option<Dye>, [f64; 2])> {
    let Some(mine) = with(|peers| (peers.mine.who, peers.mine.key, peers.mine.power.clone(), (clock::now() - peers.acted).min(IDLE), peers.mine.dye, peers.mine.aura, crate::shape::fits(peers.mine.shape.unwrap_or([1.; 2])))) else { return Vec::new() };
    let others = others().into_iter().filter(|other| other.map == map);
    [mine].into_iter().chain(others.map(|other| (other.who, number_of(other.who, crate::bosses::forms::foe(&other)), other.power, other.idle, other.dye, other.aura, crate::shape::fits(other.shape.unwrap_or([1.; 2]))))).collect()
}

/// The hero came down hard here, or went through something: the ground or the wall shows it, also to the others.
pub fn blow(at: Option<[f64; 3]>, reach: f64, fire: bool) {
    with(|peers| {
        let number = peers.mine.blows.last().map_or(1, |blow| blow.0 + 1);
        peers.mine.blows.push((number, at.unwrap_or(peers.mine.at), reach, fire));
        if peers.mine.blows.len() > 6 {
            peers.mine.blows.remove(0);
        }
    });
}

/// Impacts of the others on this map that have not been asked for before.
pub fn blows(map: &[u8]) -> Vec<([f64; 3], f64, bool)> {
    let map = String::from_utf8_lossy(map).into_owned();
    with(|peers| {
        let mut new = Vec::new();
        for peer in peers.others.values_mut() {
            let last = peer.state.blows.last().map_or(0, |blow| blow.0);
            if let Some(told) = peer.blows.filter(|_| peer.state.map == map) {
                new.extend(peer.state.blows.iter().filter(|blow| blow.0 > told).map(|blow| (blow.1, blow.2, blow.3)));
            }
            peer.blows = Some(last);
        }
        new
    }).unwrap_or_default()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Bytes of a part with every field of `new` in the place of its old one.
fn merged(part: i32, old: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let (old, new) = (Part::read(part, old)?, Part::read(part, new)?);
    let mut all: Vec<(u8, &[u8])> = old.0.into_iter().filter(|field| new.0.iter().all(|one| one.0 != field.0)).chain(new.0.iter().copied()).collect();
    all.sort_by_key(|field| field.0);
    Some(Part(all).write())
}

/// Every message to the hero's own game goes by here: what it changes about the hero, the others are told too.
pub fn answered(said: &[u8]) {
    if !said.starts_with(&avatar::CHANGES.to_be_bytes()) {
        return;
    }
    with(|peers| {
        let Some(change) = Change::read(&mut Read::new(&said[4..])).filter(|change| change.key == peers.mine.key && SEEN.contains(&change.part)) else { return };
        if let Some(part) = peers.whole.as_mut().and_then(|whole| whole.parts.iter_mut().find(|part| part.0 == change.part)) {
            if let Some(new) = merged(change.part, &part.1, &change.data) {
                part.1 = new;
            }
        }
        peers.does(&entity::changes(&[change]));
    });
}

/// What the hero did, as its own game is shown it: moves, and what flashes and burns because of them.
pub fn cast(frames: &[Vec<u8>]) {
    if !frames.is_empty() {
        with(|peers| frames.iter().for_each(|frame| peers.does(frame)));
    }
}

impl Peers {
    fn does(&mut self, what: &[u8]) {
        self.last += 1;
        self.did.push_back((self.last, clock::now(), hex(what)));
    }

    fn send(&self, said: &Said) {
        let Ok(line) = serde_json::to_vec(said) else { return };
        for who in (1..=MOST).filter(|who| *who != self.mine.who) {
            // Nobody there is no reason to worry.
            let _ = self.socket.send_to(&line, (std::net::Ipv4Addr::new(127, 0, 0, who), PORT));
        }
    }

    /// How the own hero is, and what it did of late.
    fn says(&mut self, now: f64) {
        while self.did.front().is_some_and(|did| now - did.1 > AGAIN) {
            self.did.pop_front();
        }
        let mut size = 0;
        // The newest matter most, but they go in order.
        self.mine.did = self.did.iter().rev().take_while(|did| {
            size += did.2.len();
            size < LARGEST
        }).map(|did| (did.0, did.2.clone())).collect();
        self.mine.did.reverse();
        self.out = (self.last, false);
        self.send(&Said::State(self.mine.clone()));
    }

    fn hear(&mut self, now: f64) {
        let mut packet = vec![0; 1 << 16];
        for _ in 0..200 {
            let (size, from) = match self.socket.recv_from(&mut packet) {
                Ok(got) => got,
                Err(why) if why.kind() == std::io::ErrorKind::WouldBlock => break,
                // Windows reports an address without a server as an error on the next read.
                Err(_) => continue,
            };
            let std::net::IpAddr::V4(address) = from.ip() else { continue };
            let said = match serde_json::from_slice::<Said>(&packet[..size]) {
                Ok(said) => said,
                Err(why) => {
                    // Another build, or a mistake: either way nobody would be seen, and that has to be said.
                    if !std::mem::replace(&mut self.puzzled, true) {
                        eprintln!("    others: {address} says something this server can't read: {why}");
                    }
                    continue;
                }
            };
            let who = match &said { Said::Scene(scene) => scene.who, Said::Body(body) => body.who, Said::State(state) => state.who };
            // Each speaks for itself only.
            if address.octets() != [127, 0, 0, who] || !(1..=MOST).contains(&who) || who == self.mine.who {
                continue;
            }
            self.news |= !matches!(said, Said::Scene(_));
            match said {
                Said::Scene(scene) => {
                    if self.scenes.get(&who).is_some_and(|had| had.0 == scene.version) || !(1..=64).contains(&scene.pages) || scene.page >= scene.pages {
                        continue;
                    }
                    let (version, pages) = self.pages.entry(who).or_default();
                    if *version != scene.version || pages.len() != scene.pages {
                        (*version, *pages) = (scene.version, vec![None; scene.pages]);
                    }
                    pages[scene.page] = Some(scene.things);
                    if pages.iter().all(Option::is_some) {
                        self.scenes.insert(who, (scene.version, self.pages.remove(&who).map_or(Vec::new(), |pages| pages.1.into_iter().flatten().flatten().collect())));
                    }
                }
                Said::State(state) => match self.others.get_mut(&who) {
                    Some(peer) if peer.state.run == state.run => (peer.state, peer.heard) = (state, now),
                    _ => drop(self.others.insert(who, Peer { state, whole: None, heard: now, blows: None })),
                },
                Said::Body(body) => {
                    let whole = Appear::read(&mut Read::new(data::hex(&body.whole).get(4..).unwrap_or_default()));
                    if let Some((peer, whole)) = self.others.get_mut(&who).filter(|peer| peer.state.run == body.run).zip(whole) {
                        peer.whole = Some((body.body, whole));
                    }
                }
            }
        }
        self.others.retain(|_, peer| now - peer.heard < SILENT);
    }
}

/// What the hero did or where it went goes out now and not with the next turn.
pub fn at_once() {
    with(|peers| {
        if peers.whole.is_some() && peers.out != (peers.last, false) {
            peers.says(clock::now());
        }
    });
}

/// Between two turns: whether there is something new of the others.
pub fn quick() -> bool {
    with(|peers| {
        peers.hear(clock::now());
        std::mem::take(&mut peers.news)
    }) == Some(true)
}

/// Ten times a second: says how the own hero is and hears of the others.
pub fn tick(store: &Store) {
    let now = clock::now();
    if with(|peers| peers.hear(now)).is_none() {
        return;
    }
    mingle(store, now);
    let (pool, shots, gone, time, weather) = (store.vitals(), crate::shots::mine(), crate::shots::rests(), crate::daytime::now(store), crate::daytime::weather(store));
    with(|peers| {
        peers.mine.looks = crate::looks::mine();
        (peers.mine.shots, peers.mine.gone, peers.mine.time, peers.mine.weather) = (shots, gone, Some(time), Some(weather));
        peers.mine.health = pool.current as f64 / pool.maximum.max(1) as f64;
        peers.mine.spars = crate::spar::on();
        peers.mine.idle = (now - peers.acted).min(IDLE);
        if peers.whole.is_none() {
            return;
        }
        if now - peers.said > STANDS {
            peers.mine.stands();
        }
        if now - peers.tracked > 1. {
            peers.mine.track = None;
        }
        peers.says(now);
        if now - peers.showed >= 1. {
            peers.showed = now;
            if let Some((version, things)) = &peers.scene {
                let pages = things.chunks(110).count().max(1);
                for page in 0..pages {
                    peers.send(&Said::Scene(Scene { who: peers.mine.who, version: *version, page, pages, things: things.chunks(110).nth(page).unwrap_or_default().to_vec() }));
                }
            }
        }
        if now - peers.told >= BODY_EVERY {
            peers.told = now;
            if let Some(whole) = &peers.whole {
                let mut out = Vec::new();
                whole.write(&mut out);
                peers.send(&Said::Body(Body { who: peers.mine.who, run: peers.mine.run, body: peers.mine.body, whole: hex(&out) }));
            }
        }
    });
}

/// What a player is called; None: this server's own hero.
pub fn name(whom: Option<u8>) -> String {
    with(|peers| whom.map_or_else(|| peers.mine.name.clone(), |who| peers.others.get(&who).map_or_else(String::new, |peer| peer.state.name.clone()))).filter(|name| !name.is_empty()).unwrap_or_else(|| "you".into())
}

/// The weather as that player's server has it. None: it is not there.
pub fn weather_of(who: u8) -> Option<u8> {
    with(|peers| peers.others.get(&who).and_then(|peer| peer.state.weather)).flatten()
}

/// The time as that player's server has it. None: it is not there.
pub fn time_of(who: u8) -> Option<crate::daytime::Time> {
    with(|peers| peers.others.get(&who).and_then(|peer| peer.state.time)).flatten()
}

/// Which player this server is for.
pub fn who() -> u8 {
    with(|peers| peers.mine.who).unwrap_or(1)
}

/// Whether the bosses of this map are this server's to lead: of all who are there, the first does it.
pub fn leads(map: &[u8]) -> bool {
    leader(map).is_none()
}

/// Whoever leads here, if it is somebody else.
fn leader(map: &[u8]) -> Option<State> {
    let map = String::from_utf8_lossy(map).into_owned();
    with(|peers| {
        // Whoever is a boss is the fight, wherever it is.
        if peers.mine.plays.is_some() {
            return None;
        }
        let here = || peers.others.values().filter(|peer| peer.state.map == map && peer.whole.is_some());
        here().find(|peer| peer.state.plays.is_some()).or_else(|| here().find(|peer| peer.state.who < peers.mine.who)).map(|peer| peer.state.clone())
    }).flatten()
}

/// What the layer is to show of the bosses, where somebody else leads them.
pub fn boss(map: &[u8]) -> Option<Json> {
    leader(map).map(|state| state.boss)
}

/// The other heroes on this map who are on their feet.
pub fn heroes(map: &[u8]) -> Vec<(u8, [f64; 3])> {
    let map = String::from_utf8_lossy(map).into_owned();
    with(|peers| peers.others.values().filter(|peer| peer.state.map == map && peer.state.alive && peer.whole.is_some()).map(|peer| (peer.state.who, peer.state.at)).collect()).unwrap_or_default()
}

impl Peers {
    fn number(&mut self) -> u32 {
        self.numbers += 1;
        self.since.push_back((self.numbers, clock::now()));
        self.numbers
    }
}

/// One of this server's people does that to another player's hero.
pub fn strikes(whom: u8, what: Strike) {
    with(|peers| {
        let number = peers.number();
        peers.mine.strikes.push((number, whom, what));
    });
}

/// What the layer here shows of the bosses this server leads, for the others.
pub fn leads_with(boss: Json, thuds: u32) {
    with(|peers| (peers.mine.boss, peers.mine.thuds) = (boss, thuds));
}

/// A boss was beaten, and everybody who is there has won.
pub fn wins(name: &str, cash: i64, might: i64) {
    with(|peers| {
        let number = peers.number();
        peers.mine.wins.push((number, name.into(), cash, might));
    });
}

/// What the others' servers did to this hero, what was won with them, and how often the ground shook, since this was last asked.
#[derive(Default)]
pub struct News {
    pub strikes: Vec<Strike>,
    pub wins: Vec<(String, i64, i64)>,
    pub thuds: u32,
}

pub fn news(map: &[u8]) -> News {
    let map = String::from_utf8_lossy(map).into_owned();
    with(|peers| {
        let (me, mut news) = (peers.mine.who, News { strikes: std::mem::take(&mut peers.own), ..News::default() });
        for peer in peers.others.values() {
            let state = &peer.state;
            let last = (state.strikes.last().map_or(0, |one| one.0), state.wins.last().map_or(0, |one| one.0), state.thuds);
            // What happened before anybody met is not told.
            let taken = peers.taken.entry(state.who).or_insert(last);
            if state.map == map {
                news.strikes.extend(state.strikes.iter().filter(|one| one.0 > taken.0 && one.1 == me).map(|one| one.2));
                news.wins.extend(state.wins.iter().filter(|one| one.0 > taken.1).map(|one| (one.1.clone(), one.2, one.3)));
                news.thuds += state.thuds.saturating_sub(taken.2).min(3);
            }
            *taken = (taken.0.max(last.0), taken.1.max(last.1), last.2);
        }
        peers.taken.retain(|who, _| peers.others.contains_key(who));
        news
    }).unwrap_or_default()
}

/// The people of all the others on this hero's map, in its world; and what each hero did to whose.
fn mingle(store: &Store, now: f64) {
    let Some((mine, others)) = with(|peers| peers.whole.as_ref().map(|_| (peers.mine.clone(), peers.others.values().filter(|peer| peer.state.map == peers.mine.map).map(|peer| peer.state.clone()).collect::<Vec<_>>()))).flatten() else { return };
    crate::ram::others(others.iter().filter_map(|other| Some((other.who, other.rams?))));
    // Hits on this server's people count here.
    let mut counted: BTreeMap<u8, u32> = mine.counted.iter().copied().collect();
    for other in &others {
        let last = counted.get(&other.who).copied().unwrap_or(0);
        for hit in other.hits.iter().filter(|hit| hit.0 > last && crate::arena::owner(hit.1) == mine.who) {
            if mine.plays == Some(hit.1) {
                crate::bosses::forms::is_hit(hit.2);
            } else if crate::bosses::forms::is_players(hit.1) {
                // Only a boss can hurt a friend.
                if other.plays.is_some() {
                    crate::bosses::forms::is_punched(store, other, hit.2, now);
                } else if other.spars && crate::spar::on() {
                    if let Some(strike) = crate::spar::is_hit(store, other, mine.at, hit.2, now) {
                        with(|peers| peers.own.push(strike));
                    }
                }
            } else {
                crate::arena::hurt(store, hit.1, hit.2);
            }
        }
        if let Some(hit) = other.hits.last() {
            // A server that began anew counts from one again.
            counted.insert(other.who, if hit.0 < last { 0 } else { hit.0 });
        }
    }
    let waits = |ordinal: i64| {
        let heard = others.iter().find(|other| other.who == crate::arena::owner(ordinal)).and_then(|other| other.counted.iter().find(|one| one.0 == mine.who)).map_or(0, |one| one.1);
        mine.hits.iter().filter(|hit| hit.1 == ordinal && hit.0 > heard).map(|hit| hit.2).sum::<i64>()
    };
    // For a boss the other players are enemies as well.
    let against: Vec<Folk> = if crate::bosses::forms::villain().is_some() { others.iter().filter(|other| other.alive && other.plays.is_none()).map(crate::arena::against).collect() } else { Vec::new() };
    let theirs: Vec<&Folk> = others.iter().flat_map(|other| other.folk.iter().filter(|one| crate::arena::owner(one.ordinal) == other.who)).chain(&against).collect();
    let mut abroad = with(|peers| std::mem::take(&mut peers.abroad)).unwrap_or_default();
    let hits = abroad.sync(store, now, &theirs, waits);
    let mut folk = crate::arena::folk(store, mine.who);
    let played = crate::bosses::forms::villain();
    let pool = store.vitals();
    if let Some(played) = &played {
        folk.push(crate::arena::played(mine.who, played, mine.at, (if played.alive { pool.current } else { 0 }, pool.maximum)));
    }
    let alive = pool.current > 0;
    with(|peers| {
        peers.abroad = abroad;
        for (ordinal, amount) in hits {
            let number = peers.number();
            peers.mine.hits.push((number, ordinal, amount));
        }
        (peers.mine.folk, peers.mine.alive, peers.mine.counted) = (folk, alive, counted.into_iter().collect());
        let plays = played.map(|_| crate::bosses::forms::ordinal(mine.who));
        if std::mem::replace(&mut peers.mine.plays, plays) != plays {
            // It has another body now. The others make it anew from what they hear right after this.
            (peers.mine.body, peers.told) = (peers.mine.body + 1, 0.);
        }
        (peers.mine.pool, peers.mine.rams) = ((pool.current, pool.maximum), crate::ram::told());
        while peers.since.front().is_some_and(|one| now - one.1 > AGAIN) {
            peers.since.pop_front();
        }
        let old = peers.since.front().map_or(peers.numbers + 1, |one| one.0);
        peers.mine.hits.retain(|one| one.0 >= old);
        peers.mine.strikes.retain(|one| one.0 >= old);
        peers.mine.wins.retain(|one| one.0 >= old);
        peers.mine.gifts.retain(|one| one.0 >= old);
    });
}

/// What this hero does with its friends right now.
pub fn is_social(holds: Option<(u8, u8)>, refuses: Option<u8>, words: Vec<crate::social::Word>) {
    with(|peers| (peers.mine.holds, peers.mine.refuses, peers.mine.words) = (holds, refuses, words));
}

/// This hero hands that much cash to another.
pub fn gives(whom: u8, cash: i64) {
    with(|peers| {
        let number = peers.number();
        peers.mine.gifts.push((number, whom, cash));
    });
}

/// What the others gave this hero since this was last asked: from whom, and how much.
pub fn gifts() -> Vec<(String, i64)> {
    with(|peers| {
        let (me, mut out) = (peers.mine.who, Vec::new());
        for peer in peers.others.values() {
            let state = &peer.state;
            let last = state.gifts.last().map_or(0, |one| one.0);
            // What was given before anybody met is not told.
            let given = peers.given.entry(state.who).or_insert(last);
            out.extend(state.gifts.iter().filter(|one| one.0 > *given && one.1 == me).map(|one| (state.name.clone(), one.2)));
            *given = (*given).max(last);
        }
        peers.given.retain(|who, _| peers.others.contains_key(who));
        out
    }).unwrap_or_default()
}

/// This server's own hero, as the others hear of it.
pub fn mine() -> Option<State> {
    with(|peers| peers.mine.clone())
}

/// The others, for whoever wants to know about them.
pub fn others() -> Vec<State> {
    with(|peers| peers.others.values().map(|peer| peer.state.clone()).collect()).unwrap_or_default()
}

/// A number of somebody in the world as the parts of a body write it.
fn halves(key: u64) -> Vec<u8> {
    use crate::codec::Write;
    let mut out = Vec::new();
    out.signed((key >> 32) as i32).signed(key as i32);
    out
}

fn replaced(data: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let (mut out, mut at) = (Vec::with_capacity(data.len()), 0);
    while at < data.len() {
        if data[at..].starts_with(old) {
            out.extend_from_slice(new);
            at += old.len();
        } else {
            out.push(data[at]);
            at += 1;
        }
    }
    out
}

/// The number another player's hero has in this game. Its own could be that of the hero here.
pub fn key_of(who: u8) -> u64 {
    NUMBERS | u64::from(who)
}

/// Bytes with one hero's number in the place of another's, however it is written.
fn renamed(data: &[u8], old: u64, new: u64) -> Vec<u8> {
    replaced(&replaced(data, &halves(old), &halves(new)), &old.to_be_bytes(), &new.to_be_bytes())
}

/// What a frame says once its hero has another number. A frame carries how long it is, so it is taken apart for that.
fn retold(said: &[u8], old: u64, new: u64) -> Option<Vec<u8>> {
    let mut read = Read::new(said);
    if read.raw(4)? != crate::interest::FRAME {
        return Some(renamed(said, old, new));
    }
    let commands = read.blob()?;
    Some(crate::interest::frame(&renamed(commands, old, new)))
}

/// How the sets and trees of this server's own begin (`avatar::has_ours`). A computer without them has never heard of them.
const OURS: &[u8] = b"DCHRANIMREB";

/// Who another hero is, for a game that only has what DCUO itself has: DCUO's own trees in the place of ours, and none of our sets.
fn plain(part: i32, data: &[u8]) -> Vec<u8> {
    use crate::codec::Write;
    let ours = |bytes: &[u8]| bytes.windows(OURS.len()).position(|window| window == OURS);
    let Some(read) = Part::read(part, data).filter(|_| part == 5 && ours(data).is_some()) else { return data.to_vec() };
    let texts: Vec<(u8, Vec<u8>)> = read.0.iter().filter_map(|&(field, value)| {
        let Some(_) = ours(value) else { return Some((field, value.to_vec())) };
        let said = Read::new(value).text()?;
        let size = said.windows(7).position(|window| window == b"REBIRTH").map(|at| &said[at + 7..]).unwrap_or_default();
        let other: Vec<u8> = match field {
            34 => [&b"DCANIMTREE.ANIMTREEDEF_PLAYER"[..], if size.is_empty() { b"STRIKERMEDIUM" } else { size }].concat(),
            49 => b"DCANIMTREE.ANIMTREE_FLIGHT".to_vec(),
            // Nothing is a set too: the body then moves as its own does.
            _ => Vec::new(),
        };
        let mut out = Vec::new();
        out.text(&other);
        Some((field, out))
    }).collect();
    Part(texts.iter().map(|(field, value)| (*field, &value[..])).collect()).write()
}

/// In who somebody is: whose side it is on.
pub const SIDE: u8 = 8;
/// The heroes' side.
pub const HEROES: u32 = 0x91a;
/// What in who somebody is says whom it fights: its side, and what kind of person it is.
pub const WHAT: [u8; 5] = [SIDE, 9, 64, 65, 66];

/// Bytes of part 5 with only some of its fields.
pub fn only(part: &[u8], fields: &[u8]) -> Option<Vec<u8>> {
    Some(Part(Part::read(5, part)?.0.into_iter().filter(|field| fields.contains(&field.0)).collect()).write())
}

/// Nobody's: the city's own people.
pub const NEUTRAL: u32 = u32::MAX;

/// Another player's hero as this game is told of it: on the side of the hero here, whatever theirs is. Nobody here is anybody's
/// enemy, and the game would write its name in red.
fn person(hero: &Appear, key: u64, state: &State, side: u32, frame: i64) -> Option<Appear> {
    let mut made = arena::anybody()?;
    // Unless it is a boss now, or the hero here is one: then it is what the one is whom it is made from, an enemy of everybody. The game
    // aims at nobody else and locks on to nobody else; a villain's side is not enough.
    let foe = if crate::bosses::forms::foe(state).is_some() { made.part(5).and_then(|part| only(part, &WHAT)) } else { None };
    let old = made.key;
    for part in &mut made.parts {
        part.1 = renamed(&part.1, old, key);
        if let Some(theirs) = hero.part(part.0) {
            let theirs = if avatar::has_ours() { theirs.to_vec() } else { plain(part.0, theirs) };
            part.1 = merged(part.0, &part.1, &renamed(&theirs, state.key, key))?;
        }
        if part.0 == 5 {
            part.1 = merged(5, &part.1, &foe.clone().unwrap_or_else(|| Fields::new().u32(SIDE, side).done()))?;
        }
        if part.0 == MOVES {
            part.1 = merged(MOVES, &part.1, &moved(key, state, frame).data)?;
        }
    }
    (made.key, made.since) = (key, frame.max(0) as u32);
    Some(made)
}

/// A frame with nothing of ours in it. Changes of a hero name our sets, and a move of ours is left out: whoever has none would
/// stand there stiff instead.
fn plainly(frame: Vec<u8>) -> Option<Vec<u8>> {
    if moves_like_ours(&frame) {
        return None;
    }
    let changed = || {
        let mut read = Read::new(&frame);
        read.raw(4)?;
        let mut commands = Read::new(read.blob()?);
        commands.raw(4)?;
        let change = Change::read(&mut commands).filter(|_| commands.rest.is_empty())?;
        Some(entity::changes(&[Change { data: plain(change.part, &change.data), ..change }]))
    };
    Some(changed().unwrap_or(frame))
}

/// Whether somebody makes a move in this frame that only this server's own files have.
fn moves_like_ours(frame: &[u8]) -> bool {
    let Some(at) = frame.windows(4).position(|window| window == [0x10, 0x0e, 0, 0x10]) else { return false };
    let mut read = Read::new(&frame[at + 4..]);
    let ability = read.signed().and_then(|_| read.signed()).and_then(|_| read.u32());
    ability.is_some_and(crate::spells::is_ours)
}

/// What one game has been told of another player.
#[derive(Clone, Default)]
struct Told {
    run: u32,
    body: u32,
    did: u32,
    at: [f64; 3],
    input: Vec<i64>,
    facing: [f64; 3],
    plays: Option<i64>,
}

/// The number a player's hero has here: that of a hero, or of the boss it is.
fn number_of(who: u8, plays: Option<i64>) -> u64 {
    plays.map_or_else(|| key_of(who), arena::key_of)
}

#[derive(Default)]
pub struct Shown(HashMap<u8, Told>);

/// Places in what the game says of its hero (`zone::Input`): its speed, whether it stands, falls or flies, and two more of
/// the kind. In what others are told of somebody they are the first three.
const SPEED: usize = 1;
const HOW: [usize; 3] = [4, 6, 7];

impl State {
    /// The name of the boss it is.
    pub fn folk_name(&self) -> Option<&str> {
        self.folk.iter().find(|one| Some(one.ordinal) == self.plays)?.called()
    }

    fn stands(&mut self) {
        self.speed = [0.; 3];
        self.input.iter_mut().skip(SPEED).take(3).for_each(|part| *part = 0);
    }
}

/// How fast a hero goes. The game says it, unless something of ours carries its hero.
pub fn speed(state: &State) -> [f64; 3] {
    let long = |v: [f64; 3]| v.iter().map(|part| part * part).sum::<f64>().sqrt();
    let said = state.input.get(SPEED..SPEED + 3).map_or([0.; 3], |said| std::array::from_fn(|n| f64::from(f32::from_bits(said[n] as u32))));
    if long(said) * 3. < long(state.speed) && long(state.speed) > 8. || said.iter().any(|part| !part.is_finite()) { state.speed } else { said }
}

/// Where another hero is, how fast it goes and where it looks.
fn moved(key: u64, state: &State, frame: i64) -> Change {
    let mut change = entity::moved(key, state.at, speed(state), frame);
    let looks = facing::to_half(state.facing.map(|value| (value as f32).to_bits()));
    let how = HOW.iter().enumerate().fold(Fields::new(), |fields, (field, place)| fields.u8(field as u8, state.input.get(*place).map_or(0, |value| *value as u8)));
    if let Some(data) = merged(MOVES, &change.data, &how.halves(13, looks).done()) {
        change.data = data;
    }
    change
}

/// What the game connected here has to hear about the others, on the map its hero is on.
pub fn show(conn: &Conn, shown: &mut Shown, map: &[u8], side: u32) -> Vec<Vec<u8>> {
    if !asked(conn) {
        return Vec::new();
    }
    let (frame, map) = (tick_of(conn), String::from_utf8_lossy(map).into_owned());
    let me = with(|peers| (key_of(peers.mine.who), peers.mine.key)).unwrap_or_default();
    let mut peers: Vec<Peer> = with(|peers| peers.others.values().filter(|peer| peer.state.map == map && peer.whole.is_some()).cloned().collect()).unwrap_or_default();
    // Whoever is held is where the other has it.
    let (mine, all) = (mine().unwrap_or_default(), peers.iter().map(|peer| peer.state.clone()).collect::<Vec<_>>());
    peers.iter_mut().for_each(|peer| crate::social::put_in_place(&mut peer.state, &mine, &all));
    let follows = with(|peers| if clock::now() - peers.follows.1 < 1. { peers.follows.0.clone() } else { Vec::new() }).unwrap_or_default();
    let mut out = Vec::new();
    let gone: Vec<u8> = shown.0.iter().filter(|(who, told)| !peers.iter().any(|peer| peer.state.who == **who && peer.state.run == told.run && crate::bosses::forms::foe(&peer.state) == told.plays && peer.whole.as_ref().is_some_and(|whole| whole.0 == told.body))).map(|one| *one.0).collect();
    for who in gone {
        let plays = shown.0.remove(&who).and_then(|told| told.plays);
        out.push(entity::frame(&[entity::gone(number_of(who, plays), frame)]));
    }
    for Peer { state, whole, .. } in &peers {
        let (key, Some((body, whole))) = (number_of(state.who, crate::bosses::forms::foe(state)), whole) else { continue };
        let last = state.did.last().map_or(0, |did| did.0);
        let Some(told) = shown.0.get_mut(&state.who) else {
            match person(whole, key, state, side, frame) {
                Some(body) => out.push(entity::frame(&[entity::command(|out| body.write(out))])),
                None => eprintln!("    others: {} can't be shown", state.name),
            }
            shown.0.insert(state.who, Told { run: state.run, body: *body, did: last, at: state.at, input: state.input.clone(), facing: state.facing, plays: crate::bosses::forms::foe(state) });
            eprintln!("    others: {} is here", state.name);
            continue;
        };
        if !follows.contains(&state.who) && (told.at != state.at || told.facing != state.facing || told.input != state.input) {
            (told.at, told.input, told.facing) = (state.at, state.input.clone(), state.facing);
            out.push(entity::changes(&[moved(key, state, frame)]));
        }
        for (_, did) in state.did.iter().filter(|did| did.0 > told.did) {
            let did = data::hex(did);
            let Some(did) = (if avatar::has_ours() { Some(did) } else { plainly(did) }) else { continue };
            out.extend(retold(&did, state.key, key).and_then(|did| retold(&did, me.0, me.1)));
        }
        told.did = told.did.max(last);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hero_gets_another_number_everywhere() {
        let (old, new) = (0x0000_0011_0000_2222, key_of(2));
        let change = Change { key: old, part: 8, data: vec![1, 3, 0, 0, 0, 0, 0, 0, 0, 9] };
        let said = entity::frame(&[entity::effect_on(old, b"DCFX.SOMETHING"), entity::change(&change)]);
        let told = retold(&said, old, new).unwrap();
        assert_eq!(told, entity::frame(&[entity::effect_on(new, b"DCFX.SOMETHING"), entity::change(&Change { key: new, ..change })]));
        // The other way brings the same bytes back: nothing else was touched.
        assert_eq!(retold(&told, new, old).unwrap(), said);
        assert_ne!(key_of(1), key_of(2));
    }

    #[test]
    fn an_enemys_side_is_one_that_everybody_fights() {
        let somebody = arena::anybody().unwrap();
        let what = only(somebody.part(5).unwrap(), &WHAT).unwrap();
        assert!(Part::read(5, &what).unwrap().0.iter().any(|field| field.0 == SIDE && field.1 == 0x1b85u32.to_be_bytes()));
        // Its own hero has another side, and that one is covered.
        let hero = Fields::new().u32(SIDE, HEROES).u32(12, 7).done();
        let made = merged(5, &hero, &what).unwrap();
        let read = Part::read(5, &made).unwrap();
        assert_eq!(read.0.iter().filter(|field| field.0 == SIDE).count(), 1);
        assert!(read.0.iter().any(|field| field.0 == SIDE && field.1 != HEROES.to_be_bytes()) && read.0.iter().any(|field| field.0 == 12));
    }

    #[test]
    fn what_changes_about_a_hero_replaces_what_was() {
        let old = Fields::new().signed(0, 1).u64(3, 50).u64(4, 100).done();
        let new = merged(8, &old, &Fields::new().u64(3, 20).done()).unwrap();
        assert_eq!(new, Fields::new().signed(0, 1).u64(3, 20).u64(4, 100).done());
    }

    #[test]
    fn the_colour_of_a_power_goes_to_the_others() {
        let state = State { who: 2, dye: Some(Dye { color: [255, 0, 10], rainbow: false, white: 0.45 }), power: "Light".into(), idle: 0.5, ..State::default() };
        let Said::State(heard) = serde_json::from_slice(&serde_json::to_vec(&Said::State(state.clone())).unwrap()).unwrap() else { panic!("a state") };
        assert_eq!((heard.dye, heard.power.as_str(), heard.idle), (state.dye, state.power.as_str(), 0.5));
        let worn = State { aura: Some(Dye { color: [0, 200, 90], rainbow: true, white: 0.7 }), ..heard };
        let Said::State(seen) = serde_json::from_slice(&serde_json::to_vec(&Said::State(worn.clone())).unwrap()).unwrap() else { panic!("a state") };
        assert_eq!(seen.aura, worn.aura);
        // An older build says nothing of it, and a newer one is still understood.
        let Said::State(heard) = serde_json::from_str(r#"{"who": 3, "run": 1, "name": "Old", "map": "X", "newer": [1]}"#).unwrap() else { panic!("a state") };
        assert_eq!((heard.who, heard.dye), (3, None));
        // As the layer says it.
        assert_eq!(serde_json::from_value::<Dye>(serde_json::json!({"color": [1, 2, 3], "rainbow": true, "white": 0.4})).unwrap(), Dye { color: [1, 2, 3], rainbow: true, white: 0.4 });
        assert!(serde_json::from_value::<Dye>(Json::Null).is_err(), "nobody picked anything");
    }

    #[test]
    fn whoever_stops_stands_still() {
        let bits = |value: f32| i64::from(value.to_bits());
        let mut state = State { speed: [11., 0., 0.], input: vec![0, 0, 0, 0, 3, 0, 1, 16], ..State::default() };
        // A lunge: the game says nothing of it, but the hero goes.
        assert_eq!(speed(&state), [11., 0., 0.]);
        state.input[1] = bits(4.);
        state.speed = [5., 0., 0.];
        assert_eq!(speed(&state), [4., 0., 0.]);
        state.stands();
        assert_eq!((speed(&state), state.input.clone()), ([0.; 3], vec![0, 0, 0, 0, 3, 0, 1, 16]));
    }

    #[test]
    fn a_game_without_our_moves_hears_of_none() {
        let old = Fields::new().u32(12, 7).text(26, b"DCHRANIMREB02.CHRANIMREB02_ANIMSET").text(30, b"DCHRANIMBO110.CHRANIMBO110_ANIMSET").text(34, b"DCHRANIMREB02.ANIMTREEDEF_REBIRTHSTRIKERLARGE").text(49, b"DCHRANIMREB01.ANIMTREE_FLIGHTREBIRTH").done();
        let new = Fields::new().u32(12, 7).text(26, b"").text(30, b"DCHRANIMBO110.CHRANIMBO110_ANIMSET").text(34, b"DCANIMTREE.ANIMTREEDEF_PLAYERSTRIKERLARGE").text(49, b"DCANIMTREE.ANIMTREE_FLIGHT").done();
        assert_eq!(plain(5, &old), new);
        assert_eq!(plain(5, &new), new);
        let frame = |data: &Vec<u8>| entity::changes(&[Change { key: 9, part: 5, data: data.clone() }]);
        assert_eq!(plainly(frame(&old)), Some(frame(&new)));
        let other = entity::frame(&[entity::effect_on(9, b"DCFX.SOMETHING")]);
        assert_eq!(plainly(other.clone()), Some(other));
    }

    #[test]
    fn what_is_said_can_be_read_again() {
        // With something in every one of its lists: an empty one can always be read.
        let state = State {
            who: 2, run: 7, name: "Hero".into(), map: "GOTHAM".into(), at: [1., 2., 3.], did: vec![(4, "00ff".into())], input: vec![1, 2], blows: vec![(1, [1.; 3], 5., true)], alive: true, folk: vec![Folk::default()],
            hits: vec![(3, 300_001, 50)], counted: vec![(1, 6), (3, 9)], strikes: vec![(5, 1, Strike { share: 0.2, thrown: Some(1.5), ..Strike::default() })], boss: serde_json::json!({"danger": [1, null]}), thuds: 3, wins: vec![(6, "Jinx".into(), 100, 20)], doors: vec![(7, [1.; 3], true)],
            shots: vec![(9, 1, [1.; 3], [2.; 3], [1., 0.5, 0.25], 0.4, 0.25, 2, 1)], gone: vec![(10, 2, 9., vec!["FX".into()])], cars: vec![vec![8, 101, 100, 200, 300, 1571, 0, 1150, 0, 100]], looks: vec![(72, 1.571, serde_json::json!(["begins", "nova", [1.6], null, 1.6]))], holds: Some((1, 2)), refuses: Some(3), words: vec![(11, 1, "waves".into())], gifts: vec![(12, 1, 100)], plays: Some(5), pool: (3, 4), rams: Some((300_007, [1.; 3], [2.; 3])), web: Some((13, 1, [4.; 3], true, false)), took: vec![(1, 5)], rides: Some(("car-bat".into(), 2, [0.5, 900., 0., 0.])), wrecks: vec![crate::wrecks::Wreck { which: 3, cracked: vec![1], gone: vec![2], last: 5., fell: Some((6., 1.)) }], ..State::default()
        };
        let line = serde_json::to_vec(&Said::State(state.clone())).unwrap();
        let Ok(Said::State(read)) = serde_json::from_slice(&line) else { panic!("it can't be read") };
        assert_eq!(serde_json::to_value(&read).unwrap(), serde_json::to_value(&state).unwrap());
        assert!(serde_json::to_value(&state).unwrap().as_object().unwrap().iter().all(|(name, value)| !value.as_array().is_some_and(Vec::is_empty) || name == "none"), "a list is empty here");
        let line = serde_json::to_vec(&Said::Body(Body { who: 2, run: 7, body: 1, whole: "aa".into() })).unwrap();
        assert!(matches!(serde_json::from_slice(&line), Ok(Said::Body(Body { body: 1, .. }))));
    }
}
