//! Somebody to fight, or to have along, on any map: most maps of the download are empty. The developer menu puts them
//! around the hero (`spawn`). Each is made from somebody of the city, who brings what the game has to know about a person
//! and how it fights, and can look like anybody one can play as (`cast`), with that character's own attacks.
//!
//! Who there is stands in the player file, where both servers find it: the game server knows whom the hero hits, the
//! area's server shows and moves them. They are gone when the hero leaves the map.
use crate::cast::{self, Guise};
use crate::codec::Write;
use crate::conn::Conn;
use crate::fields::Fields;
use crate::part::Part;
use crate::store::{Pool, Store};
use crate::world_push::{Push, Seen};
use crate::world_script::{Person, Script, ALIVE, REMOVED};
use crate::{avatar, city, clock, entity, styles, villains, world_script};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// Their first number in the player file.
pub const FIRST: i64 = 300_000;
/// Every player's people have numbers of their own, so that nobody's are taken for another's (`peers`).
pub const EACH: i64 = 20_000;

/// Where the numbers of a player's people begin.
pub fn begins(who: u8) -> i64 {
    FIRST + (i64::from(who.max(1)) - 1) * EACH
}

/// Whose people have this number.
pub fn owner(ordinal: i64) -> u8 {
    ((ordinal - FIRST).max(0) / EACH + 1) as u8
}

/// More than these at once and the game gets slow.
pub const MOST: usize = 150;
const PREFIX: &str = "arena";
const CITY: &str = "city";
/// The upper half of their numbers in the world, and where the lower ones begin: nobody recorded has these.
const NUMBERS: u64 = 0x0004_7e57_0000_0000;
const WHO: (&str, &str) = ("arena_who", "(ordinal INTEGER PRIMARY KEY, slot INTEGER NOT NULL, street INTEGER, model INTEGER, look INTEGER NOT NULL, sort INTEGER NOT NULL, strength INTEGER NOT NULL, x REAL, y REAL, z REAL)");
/// The last number that was given to somebody.
const MORE: (&str, &str) = ("arena_more", "(ordinal INTEGER PRIMARY KEY, angle REAL NOT NULL, called TEXT, tough INTEGER, lands REAL, busy INTEGER, moves TEXT, size TEXT, wide REAL)");
/// Whoever is on the hero's side stays where it is, and gets around on its feet though it could do better.
const ALLY: (&str, &str) = ("arena_ally", "(ordinal INTEGER PRIMARY KEY, stays INTEGER NOT NULL, walks INTEGER NOT NULL)");
/// The styles it wears instead of its own suit (`wardrobe::suit_on`).
const SUIT: (&str, &str) = ("arena_suit", "(ordinal INTEGER PRIMARY KEY, suit TEXT NOT NULL)");
const LAST: (&str, &str) = ("arena_last", "(k INTEGER PRIMARY KEY CHECK(k=1), id INTEGER NOT NULL)");
/// Metres from the hero at which they come.
const AHEAD: f64 = 7.;
/// The ones of the city everybody else is made from: an enemy of all heroes and villains, and how it fights.
const ENEMY: u32 = 394_658;
/// And one of the people who live there: nobody's enemy, no red dot and no name in red.
const CITIZEN: u32 = 130_328;
pub const HEALTH: i64 = 411;

/// What somebody is here for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Enemy,
    /// Stands there and takes it.
    Dummy,
    /// Walks along and fights nobody.
    Friend,
}

const SORTS: [(&str, Sort); 3] = [("enemy", Sort::Enemy), ("dummy", Sort::Dummy), ("friend", Sort::Friend)];

impl Sort {
    pub fn named(name: &str) -> Option<Sort> {
        SORTS.iter().find(|sort| sort.0 == name).map(|sort| sort.1)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Who {
    ordinal: i64,
    /// One of the city's, by its kind.
    street: Option<u32>,
    /// Or somebody of the cast.
    model: Option<i64>,
    look: i64,
    sort: Sort,
    /// Times as much health, and how much harder it hits.
    strength: i64,
    at: [f64; 3],
    /// Which way it looks, and what it is called unless that is its body's name.
    angle: f64,
    called: Option<String>,
    /// Times the health of anybody, for one that stays where it belongs until the hero is near.
    tough: Option<i64>,
    /// It is still up in the air, or in the middle of something else: it neither walks nor hits.
    busy: bool,
    /// One of the city's people, who runs for its life and is nobody's enemy.
    flees: bool,
    /// Another player, who is a boss now: `peers` shows it.
    played: bool,
    /// What it does besides the moves of its body (`styles`).
    moves: Vec<u32>,
    /// How large it is made, by the game's own name for that, and how far its body reaches then.
    size: Option<String>,
    wide: f64,
    suit: Option<String>,
    stays: bool,
    walks: bool,
}

/// One of each kind the city has, that fights somebody.
static STREET: LazyLock<HashMap<u32, Person>> = LazyLock::new(|| {
    let mut all = HashMap::new();
    for port in world_script::ports() {
        let area = world_script::area(port);
        if area.kind != CITY {
            continue;
        }
        for person in area.script.into_iter().flat_map(|script| script.people) {
            if let Some(kind) = person.kind.filter(|kind| *kind == CITIZEN || !person.prop && person.moves && person.fights(false) && person.maximum < 30_000) {
                all.entry(kind).or_insert(person);
            }
        }
    }
    all
});

/// The people of the city to pick from: (kind, name, health). Their names are those of the bodies they have.
pub fn street() -> Vec<(u32, String, i64)> {
    let mut all: Vec<(u32, String, i64)> = STREET.iter().filter(|one| *one.0 != CITIZEN).map(|(kind, person)| (*kind, body_of(person).and_then(cast::name_of).unwrap_or("Somebody").to_owned(), person.maximum)).collect();
    all.sort_by(|a, b| (&a.1, a.2, a.0).cmp(&(&b.1, b.2, b.0)));
    // Two that look the same differ in how strong they are.
    all.dedup_by(|a, b| a.1 == b.1 && a.2 == b.2);
    all
}

fn body_of(person: &Person) -> Option<u32> {
    Part::read(5, &person.body.parts.iter().find(|part| part.0 == 5)?.1)?.get(12)?.u32()
}

pub fn key_of(ordinal: i64) -> u64 {
    NUMBERS + ordinal as u64
}

/// Whoever of ours has this number.
pub fn target(ordinal: i64) -> Option<u64> {
    (ordinal >= FIRST).then(|| key_of(ordinal))
}

pub fn ensure(store: &Store) {
    store.tables(&[WHO, LAST, MORE, ALLY, SUIT]);
    empty_script().ensure(store);
}

/// Meters a second for somebody who comes down from the sky, and what the ground does then.
pub const DROPS: f64 = 42.;
pub const CRACKS: &str = "DCFXPOWEAR_GENERIC_01.EARTH_SLAM";
/// The game's layer shows what hits the ground itself, and better: then the game doesn't (`sprites` there).
pub static SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What the ground does at a blow, if the game is to show it.
pub fn cracks() -> Option<&'static str> {
    (!SHOWN.load(std::sync::atomic::Ordering::Relaxed)).then_some(CRACKS)
}

/// Seconds somebody lies there who was beaten: long enough to be arrested (`patrol`).
const LIES: f64 = 30.;

fn empty_script() -> Script {
    Script::of(PREFIX, Vec::new())
}

/// How many there are now.
pub fn count(store: &Store) -> usize {
    ensure(store);
    table(store).len()
}

/// Everybody goes at once: the hero left the map, or wants them gone.
pub fn clear(store: &Store) {
    ensure(store);
    let _ = store.all(|| {
        store.run("DELETE FROM arena_who", ());
        store.run("DELETE FROM arena_more", ());
        store.run("DELETE FROM arena_ally", ());
        store.run("DELETE FROM arena_suit", ());
        store.run("DELETE FROM arena_npc", ());
        store.run("DELETE FROM tutorial_actor WHERE actor>=?", [FIRST]);
        Ok(())
    });
}

/// Whoever this player brought goes. Nobody else's do: the others' servers would not send them again (`Abroad`).
pub fn sends_away(store: &Store) {
    if let Some(Ok(())) = serde_json::json!({"gone": true}).as_object().map(|command| edits(store, None, command)) {
        store.run("DELETE FROM arena_ally WHERE ordinal NOT IN (SELECT ordinal FROM arena_who)", ());
    }
}

/// Whether this player's allies fight along.
static DEFENDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn defend(yes: bool) {
    DEFENDS.store(yes, std::sync::atomic::Ordering::Relaxed);
}

pub fn defends() -> bool {
    DEFENDS.load(std::sync::atomic::Ordering::Relaxed)
}

/// An enemy an ally can go for: its number in the world, and where it is.
pub type Foe = (u64, [f64; 3]);
/// Those of the map itself, as its own server sees them (`area`).
static FOES: std::sync::Mutex<Vec<Foe>> = std::sync::Mutex::new(Vec::new());

pub fn foes(there: Vec<Foe>) {
    if let Ok(mut foes) = FOES.lock() {
        *foes = there;
    }
}

/// How far from the hero allies fight, in meters, and how near they stand to whom they hit.
const GUARDS: f64 = 32.;
const BESIDE: f64 = 1.9;

/// Whom an ally goes for, and where it goes now and how fast. No way: it stands there and can hit. None: nobody is near.
pub fn fights_along(ordinal: i64, at: [f64; 3], hero: [f64; 3], foes: &[Foe], passed: f64, goes: bool, ground: impl Fn([f64; 3]) -> Option<f64>) -> Option<(Foe, Option<([f64; 3], [f64; 3])>)> {
    let flies = ALONG.lock().ok().and_then(|along| along.get(&ordinal).copied()) == Some(Gets::Flies);
    let mut near: Vec<(f64, &Foe)> = foes.iter().map(|foe| (apart(foe.1, hero), foe)).filter(|(far, foe)| *far < GUARDS && (flies || (foe.1[2] - at[2]).abs() < 6.)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.0.cmp(&b.1.0)));
    // They share them out, so not everybody stands around one.
    let foe = *near.get(ordinal as usize % near.len().clamp(1, 6))?.1;
    let angle = ordinal as f64 * 2.399_963;
    let goal = [foe.1[0] + BESIDE * angle.cos(), foe.1[1] + BESIDE * angle.sin(), foe.1[2]];
    Some((foe, heads(ordinal, at, goal, passed, goes, ground)))
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f64>().sqrt()
}

/// One step of an ally on its way to a place, in the way it gets around. None: it is there.
pub fn heads(ordinal: i64, at: [f64; 3], goal: [f64; 3], passed: f64, goes: bool, ground: impl Fn([f64; 3]) -> Option<f64>) -> Option<([f64; 3], [f64; 3])> {
    let gets = ALONG.lock().ok().and_then(|along| along.get(&ordinal).copied()).unwrap_or(Gets::Walks);
    let by_air = gets == Gets::Flies;
    let way: [f64; 3] = std::array::from_fn(|k| if k == 2 && !by_air { 0. } else { goal[k] - at[k] });
    let long = apart(way, [0.; 3]);
    if long < if goes { 0.3 } else { 0.9 } {
        return None;
    }
    let speed = (long * 2.4).clamp(3., gets.fast());
    let step = (speed * passed).min(long);
    let mut there: [f64; 3] = std::array::from_fn(|k| at[k] + way[k] / long * step);
    if !by_air {
        there[2] = ground(there).filter(|floor| (floor - goal[2]).abs() < 12.).unwrap_or(at[2] + (goal[2] - at[2]) * (step / long).min(1.));
    }
    Some((there, way.map(|part| part / long * speed)))
}

/// Enemies who can fly, by their number: how often the hero hit each in a row, and when the last time and the last time it was sent off were.
static RISES: LazyLock<std::sync::Mutex<HashMap<i64, (u32, f64, f64)>>> = LazyLock::new(Default::default);

/// What one of them does now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Air {
    /// Nothing up there: it goes on as on the ground.
    No,
    Goes([f64; 3], [f64; 3]),
    /// It is beside the hero and can hit.
    There,
}

/// From so high over the ground on a hero is fought in the air, in meters; who is further away than that is left alone; how fast they come, and
/// how near.
const HIGH: f64 = 3.;
const RISES_TO: f64 = 70.;
const CHASES: f64 = 36.;
const ARM: f64 = 1.9;
/// Seconds one of them stays at it before it swings away and comes again, and how long and how far that is.
const ROUND: f64 = 7.5;
const AWAY: (f64, f64) = (1.5, 9.);
/// So many blows in a row send it off, for so many seconds, that fast.
const BLOWS: u32 = 4;
const SENT: (f64, f64) = (0.55, 26.);

/// The hero hit somebody.
pub fn struck(ordinal: i64, now: f64) {
    if let Some(one) = RISES.lock().ok().as_mut().and_then(|all| all.get_mut(&ordinal)) {
        one.0 = if now - one.1 < 3. { one.0 + 1 } else { 1 };
        one.1 = now;
        if one.0 >= BLOWS {
            (one.0, one.2) = (0, now);
        }
    }
}

/// One step of an enemy who can fly and is after a hero in the air: it comes up, goes around the hero, swings away and comes again, and flies off
/// a bit when it is hit hard. It comes down again with the hero.
pub fn by_air(ordinal: i64, at: [f64; 3], hero: [f64; 3], wide: f64, passed: f64, goes: bool, now: f64, ground: impl Fn([f64; 3]) -> Option<f64>) -> Air {
    let Some(sent) = RISES.lock().ok().and_then(|all| all.get(&ordinal).map(|one| one.2)) else { return Air::No };
    let high = ground(hero).is_none_or(|floor| hero[2] - floor > HIGH);
    let to: [f64; 3] = std::array::from_fn(|k| hero[k] - at[k]);
    let far = apart(to, [0.; 3]);
    if far > RISES_TO || !high && to[2].abs() < 1.5 {
        return Air::No;
    }
    // Never into the street.
    let over = |mut there: [f64; 3]| {
        if let Some(floor) = ground(there) {
            there[2] = there[2].max(floor + 0.1);
        }
        there
    };
    if now - sent < SENT.0 {
        let fast = SENT.1 * (1. - 0.7 * (now - sent) / SENT.0);
        let way = to.map(|part| -part / far.max(0.1) * fast);
        return Air::Goes(over(std::array::from_fn(|k| at[k] + way[k] * passed)), way);
    }
    let n = ordinal as f64;
    let round = (now + n * 1.7).rem_euclid(ROUND);
    let out = if high && round > ROUND - AWAY.0 { AWAY.1 } else { 0. };
    // Each has its side of the hero, and drifts around it slowly.
    let angle = n * 2.399_963 + 0.55 * (now * 0.6 + n).sin() + if out > 0. { 0.8 } else { 0. };
    let rise = if high { 0.5 * (now * 0.9 + n * 2.).sin() + 0.35 * out } else { 0. };
    let beside = ARM + wide + out;
    let goal = [hero[0] + beside * angle.cos(), hero[1] + beside * angle.sin(), hero[2] + rise];
    let way: [f64; 3] = std::array::from_fn(|k| goal[k] - at[k]);
    let long = apart(way, [0.; 3]);
    if out == 0. && long < if goes { 0.4 } else { 1.1 } {
        return Air::There;
    }
    let fast = (long * 3.).clamp(3., CHASES);
    let step = (fast * passed).min(long);
    Air::Goes(over(std::array::from_fn(|k| at[k] + way[k] / long.max(0.01) * step)), way.map(|part| part / long.max(0.01) * fast))
}

/// Somebody of the cast on one spot, looking that way (radians), and what it is called.
pub fn place(store: &Store, (model, look): (usize, usize), sort: Sort, strength: i64, at: [f64; 3], angle: f64, called: &str) -> Result<i64, String> {
    // It is put so many meters ahead of whoever asks.
    let from = [at[0] - AHEAD, at[1], at[2]];
    spawn(store, None, Some((model, look)), sort, strength, 1, from, [1., 0., 0.])?;
    // What is kept there is the first number that is free.
    let ordinal = store.one::<(i64,)>("SELECT MAX(id) FROM arena_last", ()).ok_or("nobody came")?.0 - 1;
    store.run("INSERT OR REPLACE INTO arena_more VALUES (?,?,?,NULL,NULL,NULL,NULL,NULL,NULL)", params![ordinal, angle, called]);
    Ok(ordinal)
}

/// Somebody of the cast has so many times the health of others, and stays where it belongs until the hero is near.
pub fn toughen(store: &Store, ordinal: i64, tough: i64) {
    store.run("UPDATE arena_more SET tough=? WHERE ordinal=?", params![tough, ordinal]);
}

/// It comes down from the sky, from so many meters up.
pub fn drop_from(store: &Store, ordinal: i64, high: f64) {
    store.run("UPDATE arena_more SET lands=(SELECT z FROM arena_npc WHERE npc=?1) WHERE ordinal=?1", [ordinal]);
    store.run("UPDATE arena_npc SET z=z+? WHERE npc=?", params![high, ordinal]);
}

/// It is in the middle of something (`bosses`), or done with it.
pub fn busy(store: &Store, ordinal: i64, yes: bool) {
    store.run("UPDATE arena_more SET busy=? WHERE ordinal=?", params![i64::from(yes), ordinal]);
}

/// It is one of the city's people, who runs for its life: whoever put it there moves it.
pub fn flees(store: &Store, ordinal: i64) {
    store.run("UPDATE arena_more SET busy=2 WHERE ordinal=?", [ordinal]);
}

/// It fights with these moves of DCUO too, by their numbers.
pub fn learns(store: &Store, ordinal: i64, moves: &[u32]) {
    let moves: Vec<String> = moves.iter().map(u32::to_string).collect();
    store.run("UPDATE arena_more SET moves=? WHERE ordinal=?", params![moves.join(","), ordinal]);
}

/// Whom each of them is after (`bosses`): a player, or this server's own hero. Whoever is not in here goes for the nearest.
static HUNTS: LazyLock<std::sync::Mutex<HashMap<i64, Option<u8>>>> = LazyLock::new(Default::default);

pub fn hunts(ordinal: i64, whom: Option<Option<u8>>) {
    if let Ok(mut hunts) = HUNTS.lock() {
        match whom {
            Some(whom) => drop(hunts.insert(ordinal, whom)),
            None => drop(hunts.remove(&ordinal)),
        }
    }
}

pub fn hunted_by(ordinal: i64) -> Option<Option<u8>> {
    HUNTS.lock().ok()?.get(&ordinal).copied()
}

/// What the game is told about somebody besides what `Push` works out. It has to come from the server of the area, which also
/// brought them, and with that one's clock; whoever plays a part with them (`bosses`) is on the game's own connection.
enum Said {
    Moved(u64, [f64; 3], [f64; 3]),
    /// It stands there and looks that way.
    Turned(u64, [f64; 3], f64),
    Shown(Vec<u8>),
}

static SAYS: std::sync::Mutex<Vec<Said>> = std::sync::Mutex::new(Vec::new());

/// Somebody is there, and goes on so fast.
pub fn moves(ordinal: i64, at: [f64; 3], velocity: [f64; 3]) {
    moves_key(key_of(ordinal), at, velocity);
}

/// The same for somebody of the map itself, by its number in the game.
pub fn moves_key(key: u64, at: [f64; 3], velocity: [f64; 3]) {
    if let Ok(mut says) = SAYS.lock() {
        says.push(Said::Moved(key, at, velocity));
    }
}

/// Somebody stands there and looks that way.
pub fn faces(ordinal: i64, at: [f64; 3], way: f64) {
    if let Ok(mut says) = SAYS.lock() {
        says.push(Said::Turned(key_of(ordinal), at, way));
    }
}

/// A move somebody makes, or an effect that begins or ends on it: one command of `entity`.
pub fn shows(command: Vec<u8>) {
    crate::peers::cast(&[entity::frame(&[command.clone()])]);
    if let Ok(mut says) = SAYS.lock() {
        says.push(Said::Shown(command));
    }
}

/// The same, only for this server's own player.
pub fn shows_here(command: Vec<u8>) {
    if let Ok(mut says) = SAYS.lock() {
        says.push(Said::Shown(command));
    }
}

fn says(frame: i64) -> Vec<Vec<u8>> {
    let says = SAYS.lock().map(|mut says| std::mem::take(&mut *says)).unwrap_or_default();
    let (mut moved, mut out) = (Vec::new(), Vec::new());
    for one in says {
        match one {
            Said::Moved(key, at, velocity) => moved.push(entity::moved(key, at, velocity, frame)),
            Said::Turned(key, at, way) => moved.push(entity::turned(key, at, way, frame)),
            Said::Shown(command) => out.push(entity::frame(&[command])),
        }
    }
    out.extend(moved.chunks(8).map(entity::changes));
    out
}

/// Somebody a player's server put into the world, as it tells the others.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
pub struct Folk {
    pub ordinal: i64,
    street: Option<u32>,
    model: Option<i64>,
    look: i64,
    sort: i64,
    strength: i64,
    angle: f64,
    called: Option<String>,
    tough: Option<i64>,
    moves: Option<String>,
    size: Option<String>,
    wide: Option<f64>,
    flees: bool,
    pub at: [f64; 3],
    alive: bool,
    /// What it has left and all of it, once somebody has hurt it.
    left: Option<(i64, i64)>,
    /// A player is it (`bosses::forms`): where it is and what it does is shown as that of a hero (`peers::show`), and only what it takes to aim
    /// at it and to hurt it is here.
    played: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    suit: Option<String>,
}

impl Folk {
    pub fn called(&self) -> Option<&str> {
        self.called.as_deref()
    }
}

/// The player of this server, who is one of the bosses now, for the others.
pub fn played(who: u8, played: &crate::bosses::forms::Played, at: [f64; 3], left: (i64, i64)) -> Folk {
    Folk { ordinal: crate::bosses::forms::ordinal(who), model: Some(played.model as i64), strength: 1, called: Some(played.name.into()), tough: Some(played.tough), size: Some(played.size.into()), wide: Some(played.wide), at, alive: played.alive, left: Some(left), played: true, ..Folk::default() }
}

/// Another player's hero, for the player who is a boss here. Its strength is all the health it can have.
pub fn against(state: &crate::peers::State) -> Folk {
    let whole = state.pool.1.max(1);
    Folk { ordinal: crate::bosses::forms::ordinal(state.who), strength: whole, at: state.at, alive: true, left: Some((state.pool.0.clamp(1, whole), whole)), played: true, ..Folk::default() }
}

fn hurt_row(store: &Store, ordinal: i64) -> Option<(i64, i64)> {
    store.one::<(i64, i64)>("SELECT current,maximum FROM tutorial_actor WHERE slot=? AND actor=?", params![store.slot(), ordinal])
}

/// This player's own people, for the others.
pub fn folk(store: &Store, who: u8) -> Vec<Folk> {
    ensure(store);
    let begins = begins(who);
    let rows = store.rows::<(i64, Option<u32>, Option<i64>, i64, i64, i64, Option<f64>, Option<String>, Option<i64>, Option<String>, Option<String>, Option<f64>, bool, f64, f64, String)>(
        "SELECT w.ordinal,street,model,look,sort,strength,angle,called,tough,moves,size,wide,IFNULL(busy,0)=2,n.x,n.y,n.z||'|'||n.state FROM arena_who w JOIN arena_npc n ON n.npc=w.ordinal LEFT JOIN arena_more m ON m.ordinal=w.ordinal WHERE w.slot=? AND w.ordinal>=? AND w.ordinal<? ORDER BY w.ordinal",
        params![store.slot(), begins, begins + EACH]);
    let suits = suits(store);
    rows.into_iter().filter_map(|row| {
        let (z, state) = row.15.split_once('|')?;
        Some(Folk { ordinal: row.0, street: row.1, model: row.2, look: row.3, sort: row.4, strength: row.5, angle: row.6.unwrap_or(0.), called: row.7, tough: row.8, moves: row.9, size: row.10, wide: row.11, flees: row.12, at: [row.13, row.14, z.parse().ok()?], alive: state.parse::<i64>().ok()? == ALIVE, left: hurt_row(store, row.0), played: false, suit: suits.get(&row.0).cloned() })
    }).collect()
}

/// What those wear who were given something.
fn suits(store: &Store) -> HashMap<i64, String> {
    store.rows::<(i64, String)>("SELECT ordinal,suit FROM arena_suit", ()).into_iter().collect()
}

/// Styles for the last few who came, as `wardrobe::suit_on` reads them.
pub fn dresses(store: &Store, count: usize, suit: &str) {
    if let Some((last,)) = store.one::<(i64,)>("SELECT MAX(id) FROM arena_last", ()) {
        for ordinal in last - count as i64..last {
            store.run("INSERT OR REPLACE INTO arena_suit VALUES (?,?)", params![ordinal, suit]);
        }
    }
}

/// Another player's hero hurt somebody of this one's.
pub fn hurt(store: &Store, ordinal: i64, amount: i64) {
    let Some((left, whole)) = hurt_row(store, ordinal).or_else(|| person(table(store).iter().find(|who| who.ordinal == ordinal)?).map(|one| (one.maximum, one.maximum))) else { return };
    store.set_actor_health(ordinal, (left - amount.max(0)).max(0), whole);
}

/// The other players' people in this player's world. They stand in the same tables as its own, so the hero can aim at them and
/// hit them like anybody; but where they are and what they do, their own server says, and that one hears of every hit.
#[derive(Default)]
pub struct Abroad {
    /// What was left of each when both servers last agreed.
    told: HashMap<i64, i64>,
    /// Where each was last, when, and whether it was on its way.
    was: HashMap<i64, (f64, [f64; 3], bool)>,
    /// Who was beaten and taken away here already.
    gone: HashSet<i64>,
}

/// Nobody walks faster; whoever does was put somewhere else.
const A_LEAP: f64 = 90.;

impl Abroad {
    /// Catches up with what the others' servers say. `waits`: how much of what this hero did to somebody its server has not heard
    /// of yet. Answers with what the hero did to whom since the last time.
    pub fn sync(&mut self, store: &Store, now: f64, theirs: &[&Folk], waits: impl Fn(i64) -> i64) -> Vec<(i64, i64)> {
        ensure(store);
        let mine = begins(crate::peers::who());
        let here: HashSet<i64> = store.rows::<(i64,)>("SELECT ordinal FROM arena_who WHERE ordinal<? OR ordinal>=?", params![mine, mine + EACH]).into_iter().map(|row| row.0).collect();
        let known: HashSet<i64> = theirs.iter().map(|one| one.ordinal).collect();
        let mut hits = Vec::new();
        let _ = store.all(|| {
            for ordinal in here.iter().filter(|ordinal| !known.contains(ordinal)) {
                for table in ["DELETE FROM arena_who WHERE ordinal=?", "DELETE FROM arena_more WHERE ordinal=?", "DELETE FROM arena_suit WHERE ordinal=?", "DELETE FROM arena_npc WHERE npc=?", "DELETE FROM tutorial_actor WHERE actor=?"] {
                    store.run(table, [ordinal]);
                }
            }
            for one in theirs {
                let [x, y, z] = one.at;
                if !here.contains(&one.ordinal) {
                    // Whoever lies here was beaten before this hero came, or was taken away already. Another player gets up again, and is
                    // still there when this hero went somewhere else and came back.
                    let had = self.was.remove(&one.ordinal).is_some();
                    if one.played {
                        self.told.remove(&one.ordinal);
                        if !one.alive {
                            continue;
                        }
                    } else if !one.alive || self.gone.contains(&one.ordinal) || had {
                        self.gone.insert(one.ordinal);
                        continue;
                    }
                    store.run("INSERT INTO arena_who VALUES (?,?,?,?,?,?,?,?,?,?)", params![one.ordinal, store.slot(), one.street, one.model, one.look, one.sort, one.strength, x, y, z]);
                    store.run("INSERT OR REPLACE INTO arena_more VALUES (?,?,?,?,NULL,?,?,?,?)", params![one.ordinal, one.angle, one.called, one.tough, if one.played { 3 } else if one.flees { 2 } else { 1 }, one.moves, one.size, one.wide]);
                    if let Some(suit) = &one.suit {
                        store.run("INSERT OR REPLACE INTO arena_suit VALUES (?,?)", params![one.ordinal, suit]);
                    }
                    store.run("INSERT INTO arena_npc(slot,npc,x,y,z,state) VALUES (?,?,?,?,?,?)", params![store.slot(), one.ordinal, x, y, z, ALIVE]);
                    self.was.insert(one.ordinal, (now, one.at, false));
                }
                // What the hero did to it goes to its server; what is left of it comes from there.
                let left = hurt_row(store, one.ordinal);
                if let Some((left, whole)) = left {
                    let hurt = self.told.get(&one.ordinal).copied().unwrap_or(whole) - left;
                    if hurt > 0 {
                        hits.push((one.ordinal, hurt));
                    }
                    self.told.insert(one.ordinal, left);
                }
                if let Some((theirs, whole)) = one.left.or((!one.alive).then_some((0, 1))) {
                    let now_left = (theirs - waits(one.ordinal) - hits.iter().filter(|hit| hit.0 == one.ordinal).map(|hit| hit.1).sum::<i64>()).max(0);
                    if left.map(|left| left.0) != Some(now_left) {
                        store.set_actor_health(one.ordinal, now_left, whole);
                    }
                    self.told.insert(one.ordinal, now_left);
                }
                let (when, from, moving) = self.was.get(&one.ordinal).copied().unwrap_or((now, one.at, false));
                let passed = (now - when).max(0.05);
                let speed: [f64; 3] = std::array::from_fn(|n| (one.at[n] - from[n]) / passed);
                let fast = speed.iter().map(|part| part * part).sum::<f64>().sqrt();
                // Who is carried is where the one who carries it says (`ram`): that is newer.
                if one.alive && (fast > 0.05 || moving) && crate::ram::carries(one.ordinal).is_none() {
                    store.run("UPDATE arena_npc SET x=?, y=?, z=? WHERE npc=? AND state=?", params![x, y, z, one.ordinal, ALIVE]);
                    if !one.played {
                        moves(one.ordinal, one.at, if fast < A_LEAP { speed } else { [0.; 3] });
                    }
                }
                self.was.insert(one.ordinal, (now, one.at, fast > 0.05));
            }
            Ok(())
        });
        self.told.retain(|ordinal, _| known.contains(ordinal));
        self.was.retain(|ordinal, _| known.contains(ordinal));
        self.gone.retain(|ordinal| known.contains(ordinal));
        hits
    }
}

/// It is made that large: one of the sizes the game has bodies in (`DCANIMTREE.ANIMTREEDEF_SCALE200` is twice as large as anybody).
pub fn grows(store: &Store, ordinal: i64, size: &str, wide: f64) {
    store.run("UPDATE arena_more SET size=?, wide=? WHERE ordinal=?", params![size, wide, ordinal]);
}

/// Whether it is still coming down.
pub fn falls(store: &Store, ordinal: i64) -> bool {
    store.one::<(Option<f64>,)>("SELECT lands FROM arena_more WHERE ordinal=?", [ordinal]).is_some_and(|row| row.0.is_some())
}

/// Everybody in the air a bit further down, and what the game is told. On the ground it cracks.
fn come_down(store: &Store, seen: &Seen, passed: f64, frame: i64) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for (ordinal, x, y, z, lands) in store.rows::<(i64, f64, f64, f64, f64)>("SELECT npc,x,y,z,lands FROM arena_npc JOIN arena_more ON ordinal=npc WHERE lands IS NOT NULL", ()) {
        if !seen.sent.contains(&ordinal) {
            continue;
        }
        let down = (z - DROPS * passed).max(lands);
        store.run("UPDATE arena_npc SET z=? WHERE npc=?", params![down, ordinal]);
        let speed = if down > lands { -DROPS } else { 0. };
        out.push(entity::changes(&[entity::moved(key_of(ordinal), [x, y, down], [0., 0., speed], frame)]));
        if down <= lands {
            store.run("UPDATE arena_more SET lands=NULL WHERE ordinal=?", [ordinal]);
            if let Some(cracks) = cracks() {
                store.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,?,0,0,0,?,?)", params![store.slot(), clock::now(), crate::spells::IMPACT, ordinal, cracks.as_bytes(), Vec::<u8>::new()]);
            }
        }
    }
    out
}

/// What it has left, and all of it.
pub fn health_of(store: &Store, ordinal: i64) -> Option<(i64, i64)> {
    let (strength, tough, hero) = store.one::<(i64, Option<i64>, bool)>("SELECT strength,tough,model IS NULL AND IFNULL(busy,0)=3 FROM arena_who w LEFT JOIN arena_more m ON m.ordinal=w.ordinal WHERE w.ordinal=?", [ordinal])?;
    let whole = if hero { 1 } else { HEALTH } * tough.unwrap_or(strength).max(1);
    Some((store.one::<(i64,)>("SELECT current FROM tutorial_actor WHERE slot=? AND actor=?", params![store.slot(), ordinal]).map_or(whole, |row| row.0), whole))
}

pub fn share(store: &Store, ordinal: i64) -> Option<f64> {
    health_of(store, ordinal).map(|(left, whole)| (left as f64 / whole as f64 * 100.).round() / 100.)
}

/// Puts `count` of somebody in front of the hero, who stands at `at` and looks along `facing`. Answers with how many came.
pub fn spawn(store: &Store, street: Option<u32>, model: Option<(usize, usize)>, sort: Sort, strength: i64, count: usize, at: [f64; 3], facing: [f64; 3]) -> Result<usize, String> {
    if street.is_none_or(|kind| !STREET.contains_key(&kind)) && model.is_none_or(|(model, look)| cast::guise(model, look, Some(true)).is_none()) {
        return Err("there is nobody like that".into());
    }
    ensure(store);
    let there = store.rows::<(i64,)>("SELECT ordinal FROM arena_who", ()).into_iter().map(|row| row.0).collect::<Vec<_>>();
    let count = count.min(MOST.saturating_sub(there.len()));
    if count == 0 {
        return Err(format!("{MOST} at a time is all the game takes"));
    }
    // Numbers are not used twice while the hero is on a map: the game would take a new one for the one that fell.
    let begins = begins(crate::peers::who());
    let first = store.one::<(Option<i64>,)>("SELECT MAX(id) FROM arena_last", ()).and_then(|row| row.0).filter(|last| owner(*last) == owner(begins)).unwrap_or(begins).max(begins) + 1;
    let ahead = facing[1].atan2(facing[0]);
    let _ = store.all(|| {
        store.run("INSERT OR REPLACE INTO arena_last VALUES (1,?)", [first + count as i64]);
        for n in 0..count {
            // In a fan before the hero, the second row behind the first.
            let (row, place) = (n / 5, n % 5);
            let angle = ahead + ((place as f64 - (count.min(5) - 1) as f64 / 2.) * 24.).to_radians();
            let far = AHEAD + 3. * row as f64;
            let [x, y, z] = [at[0] + far * angle.cos(), at[1] + far * angle.sin(), at[2]];
            let sort = SORTS.iter().position(|one| one.1 == sort).unwrap_or(0) as i64;
            let (model, look) = model.map_or((None, 0), |(model, look)| (Some(model as i64), look as i64));
            store.run("INSERT INTO arena_who VALUES (?,?,?,?,?,?,?,?,?,?)", params![first + n as i64, store.slot(), street, model, look, sort, strength, x, y, z]);
            // It looks at whoever wanted it.
            store.run("INSERT OR REPLACE INTO arena_more VALUES (?,?,NULL,NULL,NULL,NULL,NULL,NULL,NULL)", params![first + n as i64, angle + std::f64::consts::PI]);
            store.run("INSERT INTO arena_npc(slot,npc,x,y,z,state) VALUES (?,?,?,?,?,?)", params![store.slot(), first + n as i64, x, y, z, ALIVE]);
        }
        Ok(())
    });
    Ok(count)
}

/// What somebody holds and fights with, in who it is.
const WEAPONS: [u8; 4] = [13, 14, 21, 22];

/// Bytes of part 5 without some of its fields.
fn without(old: &[u8], fields: &[u8]) -> Option<Vec<u8>> {
    let old = Part::read(5, old)?;
    Some(Part(old.0.into_iter().filter(|field| !fields.contains(&field.0)).collect()).write())
}

/// Bytes of a part with every field of `new` in the place of its old one.
pub fn with(part: i32, old: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let (old, new) = (Part::read(part, old)?, Part::read(part, new)?);
    let mut all: Vec<(u8, &[u8])> = old.0.into_iter().filter(|field| new.0.iter().all(|one| one.0 != field.0)).chain(new.0.iter().copied()).collect();
    all.sort_by_key(|field| field.0);
    Some(Part(all).write())
}

fn replace(data: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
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

/// Where the part of who somebody is on the street keeps what it holds: a list of models, and before it how many bytes that takes.
const HOLDS: [u8; 7] = [0x11, 0, 1, 0, 0, 0, 0];
/// And what one sees when it comes: some of them dig themselves out of the ground.
const COMES: &[u8] = b"DCFXNPCGEN_BURROW01.HIVE_BURROWING_SPAWN";

/// That part with nothing in the hands but these models. (Everybody is made out of one soldier of the street, and he has a baton.)
fn holding(part: &[u8], models: &[String]) -> Vec<u8> {
    let Some(from) = part.windows(HOLDS.len()).position(|some| some == HOLDS) else { return part.to_vec() };
    let at = from + HOLDS.len();
    let Some(end) = part.get(at..at + 2).map(|long| at + 2 + usize::from(u16::from_be_bytes([long[0], long[1]]))) else { return part.to_vec() };
    if end > part.len() {
        return part.to_vec();
    }
    let list = if models.is_empty() {
        vec![0, 1, 5]
    } else {
        let mut some = vec![1, 0, models.len() as u8];
        for model in models {
            some.extend([0, 0x0b, 2, model.len() as u8]);
            some.extend(model.as_bytes());
        }
        [&(some.len() as u16).to_be_bytes()[..], &some].concat()
    };
    let out = [&part[..at], &list, &part[end..]].concat();
    let comes = [&[2, COMES.len() as u8], COMES].concat();
    replace(&out, &comes, &[0x10])
}

/// A number of somebody in the world as the parts of a body write it.
fn halves(key: u64) -> Vec<u8> {
    let mut out = Vec::new();
    out.signed((key >> 32) as i32).signed(key as i32);
    out
}

/// The body of somebody of the city, to make another player's hero from.
pub fn anybody() -> Option<crate::interest::Appear> {
    Some(STREET.get(&ENEMY).or_else(|| STREET.values().next())?.body.clone())
}

/// The person for a line of the table. None: the download has nobody to make it from.
fn person(who: &Who) -> Option<Person> {
    let mut made = STREET.get(&who.street.unwrap_or(if who.flees { CITIZEN } else { ENEMY })).or_else(|| STREET.values().next())?.clone();
    let guise = who.model.and_then(|model| cast::guise(model as usize, who.look as usize, Some(true)));
    // One of DCUO's villains out in the open has moves and weapons of its own.
    let kit = who.called.as_deref().filter(|_| who.tough.is_some()).and_then(villains::kit);
    let (old, key) = (made.key, key_of(who.ordinal));
    made.maximum = if guise.is_some() { HEALTH } else if who.played { 1 } else { made.maximum } * who.tough.unwrap_or(who.strength).max(1);
    let health = avatar::health(Pool { current: made.maximum, maximum: made.maximum });
    for part in &mut made.body.parts {
        part.1 = replace(&replace(&part.1, &halves(old), &halves(key)), &old.to_be_bytes(), &key.to_be_bytes());
        let new = match (part.0, &guise) {
            (2, Some(_)) => with(2, &part.1, &entity::standing(who.angle, true)),
            (2, None) => with(2, &part.1, &entity::standing(who.angle, false)),
            (58, Some(_)) => Some(holding(&part.1, &kit.map_or(Vec::new(), |kit| kit.holds.iter().map(|one| villains::weapon(one)).collect()))),
            // It is made out of somebody of the street, whose weapon is not for it.
            (5, Some(guise)) => with(5, &without(&part.1, &WEAPONS)?, &looks(guise, who.called.as_deref().unwrap_or(guise.name()), !who.moves.is_empty(), who.size.as_deref(), who.suit.as_deref())).and_then(|part| with(5, &part, &ways(guise, kit, who))),
            (8, _) => with(8, &part.1, &health),
            _ => continue,
        };
        part.1 = new?;
    }
    // Whoever comes along is what the city's own people are: nobody's enemy. Its side alone is not enough, the game would write its
    // name in red and aim at it.
    if let Some(part) = made.body.parts.iter_mut().find(|part| part.0 == 5 && (who.sort == Sort::Friend || who.flees)) {
        if let Some(citizen) = STREET.get(&CITIZEN).filter(|_| who.sort == Sort::Friend).and_then(|citizen| crate::peers::only(&citizen.body.parts.iter().find(|part| part.0 == 5)?.1, &crate::peers::WHAT)) {
            part.1 = with(5, &without(&part.1, &crate::peers::WHAT)?, &citizen)?;
        }
        part.1 = with(5, &part.1, &Fields::new().u32(crate::peers::SIDE, crate::peers::NEUTRAL).done())?;
    }
    (made.ordinal, made.key, made.body.key, made.spawn) = (who.ordinal, key, key, who.at);
    // A wave of a story comes at the hero from wherever it is.
    (made.step, made.squad, made.fighter) = (if who.tough.is_some() { -1 } else { 0 }, who.ordinal as u64, true);
    made.wide = who.wide;
    made.friendly = who.sort == Sort::Friend || who.flees;
    made.played = who.played;
    made.helps = who.sort == Sort::Friend && !who.flees && !who.busy;
    (made.still, made.follows, made.strength) = (who.sort == Sort::Dummy || who.busy || who.stays, who.sort == Sort::Friend && !who.stays, who.strength.max(1));
    if let Some(guise) = &guise {
        let (near, far) = guise.attacks();
        made.attacks = if kit.is_some() { who.moves.clone() } else { near.into_iter().chain(far).chain(who.moves.iter().copied()).collect() };
    }
    Some(made)
}

/// How somebody gets around, over what the soldier of the street says who everybody is made from, and he flies: on its feet, unless
/// it can do better. And for a villain with moves of its own the sets they are in, and how it stands.
fn ways(guise: &Guise, kit: Option<&villains::Kit>, who: &Who) -> Vec<u8> {
    const HOVERS: u8 = 26;
    let along = (who.sort == Sort::Friend && !who.walks && !who.stays).then(|| gets(guise));
    let walks = !kit.map_or_else(|| guise.flies() && !who.walks && along.is_none_or(|gets| gets == Gets::Flies), |kit| kit.flies);
    let mut sets: Vec<(u8, String)> = Vec::new();
    if walks {
        sets.push((HOVERS, String::new()));
    }
    if let Some(kit) = kit {
        // The later one wins, and all of these come after what every body has.
        sets.extend([28u8, 29, 30].into_iter().zip(kit.sets).map(|(field, number)| (field, villains::set(number))));
        sets.push((38, kit.idle.to_owned()));
    }
    sets.push((49, if along == Some(Gets::Speeds) { "DCANIMTREE.ANIMTREE_SUPERSPEED" } else if along == Some(Gets::Leaps) { "DCANIMTREE.ANIMTREE_ACROBATICS" } else if walks { "DCANIMTREE.ANIMTREE_NOSUPERMOVE" } else { "DCANIMTREE.ANIMTREE_FLIGHT" }.to_owned()));
    sets.into_iter().fold(Fields::new(), |fields, (field, text)| fields.text(field, text.as_bytes())).done()
}

/// Who somebody is, for its body: the fields of part 5 a hero gets who plays as it.
fn looks(guise: &Guise, called: &str, learned: bool, size: Option<&str>, suit: Option<&str>) -> Vec<u8> {
    // The set with the moves it learned goes where its body has none, and gives way to all of its own.
    static FIRST: LazyLock<[String; 1]> = LazyLock::new(|| [styles::SET.to_owned()]);
    static SECOND: LazyLock<[String; 2]> = LazyLock::new(|| [String::new(), styles::SET.to_owned()]);
    let power: &'static [String] = if !learned { &[] } else if guise.has_set(24) { &*SECOND } else { &*FIRST };
    let ways = avatar::Ways { power, ..avatar::Ways::default() };
    let identity = Fields::new().signed(6, i32::from(guise.is_woman())).u32(12, guise.number());
    let identity = guise.moves(identity, called.as_bytes(), None, size.map(str::as_bytes).or(guise.size()).unwrap_or(b"DCANIMTREE.ANIMTREE_MASTER"), true, &ways);
    // The cover comes off again when the suit does: it says so either way.
    match suit.and_then(|suit| crate::wardrobe::suit_on(suit, guise.model, guise.colours())) {
        Some(pieces) => guise.wears(identity, pieces).text(avatar::COVER, crate::wardrobe::skin_of(guise.model).as_bytes()).done(),
        None => guise.dress(identity, &[]).done(),
    }
}

fn table(store: &Store) -> Vec<Who> {
    let suits = suits(store);
    let rows = store.rows::<(i64, Option<u32>, Option<i64>, i64, i64, i64, f64, f64, f64, Option<f64>, Option<String>, Option<i64>, bool, String, Option<String>, Option<String>)>("SELECT w.ordinal,street,model,look,sort,strength,x,y,z,angle,called,tough,(lands IS NOT NULL OR IFNULL(busy,0)>0),IFNULL(busy,0)||'|'||(IFNULL(stays,0)+2*IFNULL(walks,0)),moves,size||'|'||wide FROM arena_who w LEFT JOIN arena_more m ON m.ordinal=w.ordinal LEFT JOIN arena_ally a ON a.ordinal=w.ordinal WHERE slot=? ORDER BY w.ordinal", [store.slot()]);
    rows.into_iter().map(|row| Who { ordinal: row.0, street: row.1, model: row.2, look: row.3, sort: SORTS.get(row.4 as usize).map_or(Sort::Enemy, |sort| sort.1), strength: row.5, at: [row.6, row.7, row.8], angle: row.9.unwrap_or(0.), called: row.10, tough: row.11, busy: row.12, flees: row.13.starts_with("2|"), played: row.13.starts_with("3|"), moves: row.14.iter().flat_map(|moves| moves.split(',')).filter_map(|one| one.parse().ok()).collect(), size: row.15.as_ref().and_then(|size| Some(size.split_once('|')?.0.to_owned())), wide: row.15.as_ref().and_then(|size| size.split_once('|')?.1.parse().ok()).unwrap_or(0.), stays: row.13.ends_with("|1") || row.13.ends_with("|3"), walks: row.13.ends_with("|2") || row.13.ends_with("|3"), suit: suits.get(&row.0).cloned() }).collect()
}

/// How somebody gets around who comes along.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gets {
    Walks,
    Flies,
    /// Super speed.
    Speeds,
    /// Over everything in leaps, as acrobats do.
    Leaps,
}

impl Gets {
    /// Meters a second at the most.
    fn fast(self) -> f64 {
        match self { Gets::Walks => 11., Gets::Flies => 58., Gets::Speeds => 62., Gets::Leaps => 24. }
    }

    fn word(self) -> &'static str {
        match self { Gets::Walks => "On Foot", Gets::Flies => "Flight", Gets::Speeds => "Super Speed", Gets::Leaps => "Acrobatics" }
    }
}

const SPEEDS: &[&str] = &["FLASH", "ZOOM", "IMPULSE", "JESSE", "GARRICK", "QUICKSILVER", "SPEEDSTER", "SAVITAR", "BART ALLEN", "WALLY"];
const LEAPS: &[&str] = &["BATMAN", "ROBIN", "NIGHTWING", "BATGIRL", "BATWOMAN", "BATWING", "CATWOMAN", "JOKER", "HARLEY", "HUNTRESS", "DEATHSTROKE", "RED HOOD", "ARROW", "CHEETAH", "BEAST BOY", "NINJA", "TALON", "BRONZE TIGER", "BLACK CANARY", "SPIDER", "VIXEN", "GRUNDY", "BANE", "CROC"];

fn gets(guise: &Guise) -> Gets {
    let name = guise.name().to_uppercase();
    if SPEEDS.iter().any(|one| name.contains(one)) { Gets::Speeds } else if guise.flies() { Gets::Flies } else if LEAPS.iter().any(|one| name.contains(one)) { Gets::Leaps } else { Gets::Walks }
}

/// Whoever comes along, by its number: how it gets around.
static ALONG: LazyLock<std::sync::Mutex<HashMap<i64, Gets>>> = LazyLock::new(Default::default);

/// Whether this player brought it: not another one's, and nobody the city or a fight brought by itself.
fn brought(who: &Who) -> bool {
    !who.played && !who.flees && who.tough.is_none() && owner(who.ordinal) == crate::peers::who().max(1)
}

/// Everybody the player brought: (number, name, what it is here for, where, whether it stays there, how it gets around, whether it may, and which way it looks).
pub fn people(store: &Store) -> Vec<(i64, String, &'static str, [f64; 3], bool, &'static str, bool, f64)> {
    ensure(store);
    let places: HashMap<i64, [f64; 3]> = store.rows::<(i64, f64, f64, f64)>("SELECT npc,x,y,z FROM arena_npc WHERE slot=?", [store.slot()]).into_iter().map(|row| (row.0, [row.1, row.2, row.3])).collect();
    table(store).into_iter().filter(brought).map(|who| {
        let guise = who.model.and_then(|model| cast::guise(model as usize, who.look as usize, Some(true)));
        let name = who.called.clone().or_else(|| guise.as_ref().map(|guise| guise.name().to_owned())).unwrap_or_else(|| "Somebody".into());
        let sort = SORTS.iter().find(|sort| sort.1 == who.sort).map_or("enemy", |sort| sort.0);
        (who.ordinal, name, sort, places.get(&who.ordinal).copied().unwrap_or(who.at), who.stays || who.sort == Sort::Dummy, guise.as_ref().map_or(Gets::Walks, gets).word(), !who.walks, who.angle)
    }).collect()
}

/// Changes one of them, or all there are (no number): whether it follows, whether it uses its own way to move, where it stands and looks, what it
/// is here for; or it goes.
pub fn edits(store: &Store, ordinal: Option<i64>, command: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    use serde_json::Value as Json;
    ensure(store);
    let truth = |name: &str| command.get(name).and_then(Json::as_bool);
    let some: Vec<Who> = table(store).into_iter().filter(|who| brought(who) && ordinal.is_none_or(|ordinal| ordinal == who.ordinal)).collect();
    if some.is_empty() {
        return Err("it isn't here any more".into());
    }
    for who in some {
        if truth("gone") == Some(true) {
            for table in ["arena_who WHERE ordinal", "arena_more WHERE ordinal", "arena_ally WHERE ordinal", "arena_suit WHERE ordinal", "arena_npc WHERE npc", "tutorial_actor WHERE actor"] {
                store.run(&format!("DELETE FROM {table}=?"), [who.ordinal]);
            }
            continue;
        }
        if let Some(sort) = command.get("sort").and_then(Json::as_str).and_then(Sort::named) {
            store.run("UPDATE arena_who SET sort=? WHERE ordinal=?", params![SORTS.iter().position(|one| one.1 == sort).unwrap_or(0) as i64, who.ordinal]);
        }
        let (stays, walks) = (truth("follow").map_or(who.stays, |follow| !follow), truth("moves").map_or(who.walks, |moves| !moves));
        store.run("INSERT OR REPLACE INTO arena_ally VALUES (?,?,?)", params![who.ordinal, stays, walks]);
        // Nothing: its own suit again.
        let dressed = command.contains_key("suit") && who.model.is_some_and(|model| crate::wardrobe::fits(model as usize));
        if dressed {
            match command.get("suit").and_then(Json::as_str) {
                Some(suit) => store.run("INSERT OR REPLACE INTO arena_suit VALUES (?,?)", params![who.ordinal, suit]),
                None => store.run("DELETE FROM arena_suit WHERE ordinal=?", [who.ordinal]),
            };
        }
        // Its body has its way to move from when it came: it comes again, under the next number.
        if walks != who.walks || stays != who.stays || dressed || command.contains_key("sort") {
            let new = store.one::<(i64,)>("SELECT MAX(id) FROM arena_last", ()).map_or(who.ordinal, |row| row.0) + 1;
            store.run("INSERT OR REPLACE INTO arena_last VALUES (1,?)", [new]);
            for (table, number) in [("arena_who", "ordinal"), ("arena_more", "ordinal"), ("arena_ally", "ordinal"), ("arena_suit", "ordinal"), ("arena_npc", "npc"), ("tutorial_actor", "actor")] {
                store.run(&format!("UPDATE OR REPLACE {table} SET {number}=? WHERE {number}=?"), [new, who.ordinal]);
            }
        }
        if let Some(at) = command.get("at").and_then(|at| serde_json::from_value::<[f64; 3]>(at.clone()).ok()).filter(|at| at.iter().all(|part| part.is_finite())) {
            let angle = command.get("yaw").and_then(Json::as_f64).unwrap_or(who.angle);
            store.run("UPDATE arena_who SET x=?,y=?,z=? WHERE ordinal=?", params![at[0], at[1], at[2], who.ordinal]);
            store.run("UPDATE arena_more SET angle=? WHERE ordinal=?", params![angle, who.ordinal]);
            store.run("UPDATE arena_npc SET x=?,y=?,z=? WHERE npc=?", params![at[0], at[1], at[2], who.ordinal]);
            faces(who.ordinal, at, angle);
        }
    }
    Ok(())
}

/// Where somebody who comes along goes now, and how fast: to its own place around the hero. None: it is there. `ground`: how high that is under a place.
pub fn follows(ordinal: i64, at: [f64; 3], hero: [f64; 3], passed: f64, goes: bool, ground: impl Fn([f64; 3]) -> Option<f64>) -> Option<([f64; 3], [f64; 3])> {
    let gets = ALONG.lock().ok().and_then(|along| along.get(&ordinal).copied()).unwrap_or(Gets::Walks);
    let n = (ordinal % 40) as f64;
    let (angle, far) = (n * 2.399_963, 2.3 + 1.05 * n.sqrt());
    let mut goal = [hero[0] + far * angle.cos(), hero[1] + far * angle.sin(), hero[2]];
    let floor = ground(goal);
    // Whoever can't fly stays on the ground under a hero who does.
    let high = ground(hero).is_some_and(|floor| hero[2] - floor > 3.);
    if gets == Gets::Flies {
        goal[2] = if high { hero[2] + 0.35 * (n % 3. - 1.) } else { hero[2] };
    } else if high {
        goal[2] = floor.unwrap_or(at[2]);
    }
    let way: [f64; 3] = std::array::from_fn(|k| goal[k] - at[k]);
    let (flat, long) = (way[0].hypot(way[1]), way[0].hypot(way[1]).hypot(way[2]));
    if flat > if gets == Gets::Walks { 75. } else { 260. } {
        // Too far to catch up: it is simply there again.
        return Some((goal, [0.; 3]));
    }
    let by_air = gets == Gets::Flies;
    let long = if by_air { long } else { flat };
    if long < if goes { 0.35 } else { 1.6 } {
        return None;
    }
    let speed = (long * 1.7).clamp(2.2, gets.fast());
    let step = (speed * passed).min(long);
    let unit = way.map(|part| part / long.max(0.01));
    let mut there: [f64; 3] = std::array::from_fn(|k| at[k] + unit[k] * step);
    let mut velocity = unit.map(|part| part * speed);
    if !by_air {
        velocity[2] = 0.;
        there[2] = ground(there).filter(|floor| (floor - goal[2]).abs() < 12.).unwrap_or(at[2] + way[2] * (step / long).min(1.));
    }
    Some((there, velocity))
}

/// The people of the table as a server knows them.
pub struct Arena {
    pub script: Script,
    now: Vec<Who>,
    /// When somebody in the air came down a bit the last time.
    fell: f64,
}

impl Default for Arena {
    fn default() -> Self {
        Self { script: empty_script(), now: Vec::new(), fell: 0. }
    }
}

impl Arena {
    /// Catches up with the table. False: nobody is there.
    pub fn sync(&mut self, store: &Store) -> bool {
        let there = table(store);
        if there != self.now {
            self.script = Script::of(PREFIX, there.iter().filter_map(person).collect());
            if let Ok(mut along) = ALONG.lock() {
                *along = there.iter().filter(|who| who.sort == Sort::Friend && !who.walks).filter_map(|who| Some((who.ordinal, gets(&cast::guise(who.model? as usize, who.look as usize, Some(true))?)))).collect();
            }
            if let Ok(mut rises) = RISES.lock() {
                let flies = |who: &&Who| who.sort == Sort::Enemy && !who.walks && who.model.and_then(|model| cast::guise(model as usize, who.look as usize, Some(true))).is_some_and(|guise| who.called.as_deref().filter(|_| who.tough.is_some()).and_then(villains::kit).map_or_else(|| guise.flies(), |kit| kit.flies));
                *rises = there.iter().filter(flies).map(|who| (who.ordinal, rises.get(&who.ordinal).copied().unwrap_or_default())).collect();
            }
            self.script.lies = LIES;
            self.now = there;
        }
        !self.now.is_empty()
    }
}

/// Ten times a second on the map the hero is on: who came, who fell, who went.
pub fn tick(push: &mut Push, arena: &mut Arena, conn: &Conn, seen: &mut Seen) -> Vec<Vec<u8>> {
    let store = push.store.clone();
    if !arena.sync(&store) && seen.sent.is_empty() {
        return Vec::new();
    }
    std::mem::swap(&mut push.script, &mut arena.script);
    // Whoever lay long enough leaves the player file.
    for row in push.script.rows(&store).iter().filter(|row| row.state == REMOVED) {
        let _ = store.all(|| {
            store.run("DELETE FROM arena_who WHERE ordinal=?", [row.ordinal]);
            store.run("DELETE FROM arena_npc WHERE npc=?", [row.ordinal]);
            store.run("DELETE FROM tutorial_actor WHERE actor=?", [row.ordinal]);
            Ok(())
        });
        seen.sent.remove(&row.ordinal);
        city::forget(seen, row.ordinal);
    }
    let there: HashSet<i64> = push.script.people.iter().map(|person| person.ordinal).collect();
    let gone: Vec<i64> = seen.sent.iter().copied().filter(|ordinal| !there.contains(ordinal)).collect();
    let mut out = Vec::new();
    if !gone.is_empty() {
        // (Players are shown by `peers`, and taken away by it.)
        let folk: Vec<_> = gone.iter().filter(|ordinal| !crate::bosses::forms::is_players(**ordinal)).map(|ordinal| entity::gone(key_of(*ordinal), push.frame(conn))).collect();
        if !folk.is_empty() {
            out.push(entity::frame(&folk));
        }
        for ordinal in gone {
            seen.sent.remove(&ordinal);
            city::forget(seen, ordinal);
        }
    }
    out.extend(push.health(seen));
    push.heroes = store.location().map_or(Vec::new(), |location| crate::peers::heroes(&location.map));
    push.foes.clear();
    if defends() {
        push.foes = push.roster().into_iter().filter(|one| one.current > 0).map(|one| (one.key, one.at)).chain(FOES.lock().map(|foes| foes.clone()).unwrap_or_default()).collect();
    }
    let did = push.tick(conn, seen);
    crate::peers::cast(&did.iter().filter(|frame| only_moves(frame)).cloned().collect::<Vec<_>>());
    out.extend(did);
    out.extend(says(push.frame(conn)));
    let now = clock::now();
    out.extend(come_down(&store, seen, (now - std::mem::replace(&mut arena.fell, now)).min(0.2), push.frame(conn)));
    std::mem::swap(&mut push.script, &mut arena.script);
    out
}

/// Whether a frame says what somebody does and nothing else: that the others are shown as it is. Who is there, where and how
/// healthy, each server tells its own game.
fn only_moves(frame: &[u8]) -> bool {
    let has = |kind: [u8; 4]| frame.windows(4).any(|window| window == kind);
    has([0x10, 0x0e, 0, 0x10]) && ![[0x10, 3, 0, 2], [0x10, 3, 0, 3], [0x10, 3, 0, 5]].into_iter().any(has)
}

/// The list of who is in it stays with the push, which the arena lends its script for a tick.
pub fn push(store: &std::rc::Rc<Store>) -> Push {
    ensure(store);
    let mut push = Push::new(store.clone(), empty_script(), Vec::new(), false);
    push.falls = true;
    push
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::Read;
    use crate::interest::Appear;
    use crate::store::Location;
    use std::rc::Rc;

    #[test]
    fn enemies_come_fight_and_go_on_any_map() {
        // What is said of somebody goes through one list: never two such tests at once.
        let _one = crate::ram::TESTS.lock().unwrap_or_else(|test| test.into_inner());
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        if !world.join("baked/cast.json.gz").is_file() {
            return;
        }
        let path = std::env::temp_dir().join(format!("arena-check-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        store.set_level(30).unwrap();
        store.save_location(&Location { map: b"GOTHAM/ANYWHERE".to_vec(), at: [100f32.to_bits(), 0, 0], facing: [1f32.to_bits(), 0, 0] });
        let (mut push, mut arena, mut seen) = (push(&store), Arena::default(), Seen::default());
        let mut conn = Conn::new(20904, 1, 0.);
        conn.served.insert(crate::replay::WORLD_CLOCK, 1);
        conn.anchor = Some((0, crate::clock::now(), 1));
        let at = [100., 0., 0.];
        assert!(tick(&mut push, &mut arena, &conn, &mut seen).is_empty());

        let street = street();
        assert!(street.len() > 10, "{street:?}");
        println!("arena: {} sorts from the city: {}", street.len(), street.iter().map(|one| format!("{} {}", one.1, one.2)).collect::<Vec<_>>().join(", "));
        spawn(&store, Some(street[0].0), None, Sort::Enemy, 1, 3, at, [1., 0., 0.]).unwrap();
        let out = tick(&mut push, &mut arena, &conn, &mut seen).concat();
        assert_eq!(seen.sent.len(), 3);
        assert!(!out.is_empty());
        // They are the ones the hero can hit, a few metres ahead.
        let mut game = Arena::default();
        assert!(game.sync(&store));
        let actors = crate::roster::scripted(&store, &game.script, &[]);
        assert!(actors.len() == 3 && actors.iter().all(|actor| (5. ..9.).contains(&crate::combat::distance(actor.position, at)) && actor.position[0] > 104. && target(actor.ordinal) == Some(actor.key)));
        // They come to the hero and hit it.
        let health = store.vitals().current;
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(40));
            tick(&mut push, &mut arena, &conn, &mut seen);
        }
        assert!(crate::roster::scripted(&store, &game.script, &[]).iter().all(|actor| crate::combat::distance(actor.position, at) < 4.), "they stay away");
        assert!(store.vitals().current < health, "nobody hits");
        // One falls, lies there and is gone; then the rest is sent away.
        store.set_actor_health(actors[0].ordinal, 0, actors[0].maximum);
        tick(&mut push, &mut arena, &conn, &mut seen);
        store.run("UPDATE arena_npc SET died=died-1000 WHERE state=2", ());
        (0..3).for_each(|_| drop(tick(&mut push, &mut arena, &conn, &mut seen)));
        assert_eq!((seen.sent.len(), table(&store).len()), (2, 2));
        clear(&store);
        assert!(!tick(&mut push, &mut arena, &conn, &mut seen).is_empty() && seen.sent.is_empty());

        // Everybody one can play as can also be an enemy, a dummy or a friend, and their bodies can be read back.
        let mut made = 0;
        let models = cast::models();
        for (n, model) in models.iter().enumerate() {
            let who = Who { ordinal: FIRST + 5 + n as i64, street: None, model: Some(*model as i64), look: 0, sort: SORTS[n % 3].1, strength: 1 + n as i64 % 4, at, angle: 0., called: None, tough: None, busy: false, flees: false, played: false, moves: Vec::new(), size: None, wide: 0., suit: None, stays: false, walks: false };
            let person = person(&who).unwrap_or_else(|| panic!("model {model} can't be made"));
            let said = entity::appears(&person, at, 5);
            let body = Appear::read(&mut Read::new(&said[4..])).unwrap();
            let guise = cast::guise(*model, 0, Some(true)).unwrap();
            assert_eq!((body.key, body_of(&person)), (key_of(who.ordinal), Some(guise.number())));
            let identity = Part::read(5, &body.parts.iter().find(|part| part.0 == 5).unwrap().1).unwrap();
            assert!(identity.0.windows(2).all(|pair| pair[0].0 < pair[1].0));
            assert_eq!(cast::told(&identity, 40), guise.name());
            assert_eq!((person.hostile(), person.follows, person.still), (who.sort != Sort::Friend, who.sort == Sort::Friend, who.sort == Sort::Dummy));
            made += 1;
        }
        assert!(made > 2000, "{made}");
        // A dummy never moves, and there is a limit.
        spawn(&store, None, Some((models[0], 0)), Sort::Dummy, 100, 1, at, [0., 1., 0.]).unwrap();
        for _ in 0..5 {
            std::thread::sleep(std::time::Duration::from_millis(30));
            tick(&mut push, &mut arena, &conn, &mut seen);
        }
        game.sync(&store);
        let dummy = &crate::roster::scripted(&store, &game.script, &[])[0];
        assert!((dummy.position[1] - AHEAD).abs() < 0.01 && dummy.maximum == HEALTH * 100);
        assert_eq!(spawn(&store, None, Some((models[1], 0)), Sort::Friend, 1, 500, at, [0., 1., 0.]), Ok(MOST - 1));
        assert!(spawn(&store, None, Some((models[1], 0)), Sort::Friend, 1, 1, at, [0., 1., 0.]).is_err());
        assert!(spawn(&store, Some(5), None, Sort::Enemy, 1, 1, at, [0., 1., 0.]).is_err());
        println!("arena: {made} characters can be put anywhere");
        drop((push, store));
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }

    #[test]
    fn two_players_beat_one_villain_together() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        if !world.join("baked/cast.json.gz").is_file() {
            return;
        }
        let paths = ["a", "b"].map(|name| std::env::temp_dir().join(format!("abroad-{name}-{}.sqlite3", std::process::id())));
        let [host, friend] = [&paths[0], &paths[1]].map(|path| {
            let store = Rc::new(Store::open(path).unwrap());
            store.character(2);
            ensure(&store);
            store
        });
        let model = cast::models()[0];
        let villain = place(&host, (model, 0), Sort::Enemy, 2, [50., 0., 0.], 0., "Somebody").unwrap();
        // The friend is the second player: in this check the villain's numbers are moved, as if the host were the third.
        let told = |store: &Store| -> Vec<Folk> { folk(store, 1).into_iter().map(|one| Folk { ordinal: one.ordinal + 2 * EACH, ..one }).collect() };
        let abroad_ordinal = villain + 2 * EACH;
        assert_eq!((owner(villain), owner(abroad_ordinal), owner(begins(8))), (1, 3, 8));
        let (mut abroad, mut now) = (Abroad::default(), 100.);
        let mut sync = |theirs: Vec<Folk>, waits: i64| {
            now += 0.1;
            abroad.sync(&friend, now, &theirs.iter().collect::<Vec<_>>(), |_| waits)
        };
        assert!(sync(told(&host), 0).is_empty());
        // It is there for the friend's hero, who can aim at it; it neither walks nor hits on this side.
        let mut seen_there = Arena::default();
        assert!(seen_there.sync(&friend) && seen_there.script.people.len() == 1);
        let there = &seen_there.script.people[0];
        assert!(there.ordinal == abroad_ordinal && there.still && there.hostile() && there.maximum == 2 * HEALTH);
        // The friend hits it: the host's server hears how hard.
        friend.set_actor_health(abroad_ordinal, 2 * HEALTH - 100, 2 * HEALTH);
        assert_eq!(sync(told(&host), 0), [(abroad_ordinal, 100)]);
        // Until that has counted there it is not taken back here, and nothing counts twice.
        assert!(sync(told(&host), 100).is_empty());
        assert_eq!(hurt_row(&friend, abroad_ordinal), Some((2 * HEALTH - 100, 2 * HEALTH)));
        hurt(&host, villain, 100);
        // The host hits it as well: both know what is left.
        hurt(&host, villain, 50);
        assert!(sync(told(&host), 0).is_empty());
        assert_eq!((hurt_row(&friend, abroad_ordinal), hurt_row(&host, villain)), (Some((2 * HEALTH - 150, 2 * HEALTH)), Some((2 * HEALTH - 150, 2 * HEALTH))));
        // It goes where the host's server says.
        host.run("UPDATE arena_npc SET x=x+2 WHERE npc=?", [villain]);
        sync(told(&host), 0);
        let x = |store: &Store, ordinal: i64| store.one::<(f64,)>("SELECT x FROM arena_npc WHERE npc=?", [ordinal]).unwrap().0;
        assert_eq!(x(&friend, abroad_ordinal), x(&host, villain));
        // Beaten there is beaten here.
        hurt(&host, villain, 5000);
        sync(told(&host), 0);
        assert_eq!(hurt_row(&friend, abroad_ordinal).unwrap().0, 0);
        // Taken away here while it still lies there, it doesn't come back.
        clear(&friend);
        sync(told(&host), 0);
        assert_eq!(count(&friend), 0);
        // Gone there, gone here; and somebody new comes again.
        clear(&host);
        sync(told(&host), 0);
        place(&host, (model, 0), Sort::Friend, 1, [50., 0., 0.], 0., "Somebody").unwrap();
        sync(told(&host), 0);
        assert_eq!(count(&friend), 1);
        sync(Vec::new(), 0);
        assert_eq!(count(&friend), 0);
        SAYS.lock().unwrap().clear();
        drop((host, friend));
        paths.iter().for_each(|path| ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display())))));
    }

    /// Superman in somebody else's suit: on his bare body, in his colours or others, and the other player sees the same.
    #[test]
    fn anybody_wears_any_style() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        if !world.join("baked/cast.json.gz").is_file() {
            return;
        }
        let guise = cast::guise(622, 0, Some(true)).unwrap();
        assert!(crate::wardrobe::fits(622));
        let field = |part: &[u8], number: u8| Part::read(5, part).unwrap().0.iter().find(|field| field.0 == number).map(|field| field.1.to_vec()).unwrap_or_default();
        let (bare, suited) = (looks(&guise, "Superman", false, None, None), looks(&guise, "Superman", false, None, Some("45473,150504")));
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).to_uppercase();
        assert!(text(&field(&bare, 56)).contains("SUPERMAN") && !text(&field(&suited, 56)).contains("SUPERMAN"), "his cape comes off");
        assert!(text(&field(&suited, 56)).contains("SHIRTTSHIRT"), "{}", text(&field(&suited, 56)));
        assert!(field(&bare, avatar::COVER).is_empty() && !field(&suited, avatar::COVER).is_empty());
        // A woman of the cast gets the cut for her build.
        let woman = cast::guise(26, 0, Some(true)).unwrap();
        assert!(text(&field(&looks(&woman, "Batwoman", false, None, Some("45473")), 56)).contains("SHIRTTSHIRTFEMMON"));
        // What she gets from the hero's colours.
        let blue = crate::wardrobe::suit_on("45473|1,2,3,4,5,6,7,8,250", 622, guise.colours()).unwrap();
        assert!(blue[0].0 == 14 && blue[0].1.windows(12).any(|some| some == [0, 0, 0, 7, 0, 0, 0, 8, 0, 0, 0, 250]));
        assert!(crate::wardrobe::suit_on("45473", 99_999_999, guise.colours()).is_none());

        let paths = ["a", "b"].map(|name| std::env::temp_dir().join(format!("dressed-{name}-{}.sqlite3", std::process::id())));
        let [mine, theirs] = [&paths[0], &paths[1]].map(|path| {
            let store = Rc::new(Store::open(path).unwrap());
            store.character(2);
            ensure(&store);
            store
        });
        let at = [0.; 3];
        assert_eq!(spawn(&mine, None, Some((622, 0)), Sort::Friend, 1, 2, at, [0., 1., 0.]), Ok(2));
        dresses(&mine, 2, "45473");
        let told = folk(&mine, 1);
        assert!(told.len() == 2 && told.iter().all(|one| one.suit.as_deref() == Some("45473")));
        let heard: Vec<Folk> = serde_json::from_str(&serde_json::to_string(&told).unwrap()).unwrap();
        assert!(heard.iter().zip(&told).all(|(a, b)| a.suit == b.suit && a.ordinal == b.ordinal));
        Abroad::default().sync(&theirs, 1., &heard.iter().map(|one| Folk { ordinal: one.ordinal + EACH, ..one.clone() }).collect::<Vec<_>>().iter().collect::<Vec<_>>(), |_| 0);
        assert!(table(&theirs).iter().all(|who| who.suit.as_deref() == Some("45473")) && count(&theirs) == 2);
        // Off again: it comes under a new number, so that everybody sees it.
        edits(&mine, None, serde_json::json!({"suit": null}).as_object().unwrap()).unwrap();
        assert!(table(&mine).iter().all(|who| who.suit.is_none()) && folk(&mine, 1).iter().all(|one| told.iter().all(|was| was.ordinal != one.ordinal)));
        drop((mine, theirs));
        for path in paths {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Who can fly comes up to a hero in the air, stays near, is sent off by blows and comes back, and comes down again with the hero.
    #[test]
    fn who_can_fly_fights_in_the_air() {
        const WHO: i64 = 777_001;
        let street = |_: [f64; 3]| Some(0.);
        assert_eq!(by_air(WHO + 1, [0.; 3], [0., 0., 30.], 0., 0.1, false, 0., street), Air::No, "it can't fly");
        RISES.lock().unwrap().insert(WHO, (0, -99., -99.));
        let (mut at, mut goes, mut now) = ([25., 0., 0.], false, 0.);
        let mut step = |hero: [f64; 3], now: f64| {
            let does = by_air(WHO, at, hero, 0., 0.1, goes, now, street);
            goes = matches!(does, Air::Goes(..));
            if let Air::Goes(there, _) = does {
                assert!(apart(there, at) < 0.1 * CHASES + 0.01 && there[2] >= 0.);
                at = there;
            }
            (does, apart(at, hero))
        };
        let hero = [0., 0., 30.];
        let mut near = 0;
        for n in 0..300 {
            now = n as f64 * 0.1;
            let (does, far) = step(hero, now);
            near += (does == Air::There) as i32;
            assert!(n < 30 || far < AWAY.1 + 6., "{far} at {now}");
        }
        assert!(near > 90, "it can hit in {near} of 300");
        // Four blows in a row send it off, and it comes back.
        (0..4).for_each(|_| struck(WHO, now));
        let far = (1..=6).map(|n| step(hero, now + 0.1 * n as f64).1).fold(0., f64::max);
        assert!(far > 7., "{far}");
        assert!((8..60).any(|n| step(hero, now + 0.1 * n as f64).0 == Air::There));
        // The hero lands.
        let down = [0., 0., 0.];
        (60..120).for_each(|n| drop(step(down, now + 0.1 * n as f64)));
        assert_eq!(step(down, now + 12.).0, Air::No);
        RISES.lock().unwrap().remove(&WHO);
    }
}
