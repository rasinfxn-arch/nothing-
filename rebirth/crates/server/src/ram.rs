//! Ramming: a hero that flies into an enemy at more than a hundred miles an hour gets hold of it, flies on with it as it likes, and
//! throws it or smashes it into a wall or the ground. The game's layer sees when that happens, and where both are (`ram.rs` there).
//! Here is who can be rammed, where the one who is carried is for everybody (`world_push` asks), what everybody plays, and what it does
//! to them.
//!
//! None of this is DCUO's own, and neither are the numbers.
use crate::heights::City;
use crate::hits::{Blow, Everybody};
use crate::scene::Actor;
use crate::store::Store;
use crate::{arena, avatar, bodies, cast, clock, control, entity_report, patrol, peers, spells};
use rusqlite::params;
use serde_json::{json, Value as Json};
use std::sync::Mutex;

/// Meters a second from which on the layer is told who is near, and how far away those may be. The layer itself waits for a hundred miles
/// an hour (45 meters a second).
const FAST: f64 = 28.;
const NEAR: f64 = 170.;
const MOST: usize = 14;
/// Whoever has that much health is no ordinary enemy: it is on its feet again sooner.
const HEAVY: i64 = 3000;
/// The layer says where the one that is carried is all the time. If it stops saying so, that one is free again.
const SILENT: f64 = 0.7;
/// The layer has the map of the city so far around that one, and gets it anew once it is so far from the middle of it; and it is made
/// for where that one is so many seconds later.
const LAY: (f64, f64, f64) = (240., 70., 0.8);
/// Said again after so many seconds: another layer may have begun to listen.
const LAYS_AGAIN: f64 = 20.;
/// It is told so much ahead of where it was, in seconds: that is how long it takes until the game shows it.
const AHEAD: f64 = 0.06;
/// What a ram at a hundred miles an hour takes, and how that grows; at least this share of all its health; and what the others
/// around get of it.
const HURTS: f64 = 420.;
const AT: f64 = 44.7;
const AT_LEAST: f64 = 0.045;
const AROUND: f64 = 0.4;
/// Seconds the one that was rammed lies there, and the others are out of the fight.
const LIES: f64 = 3.;
const STAGGERS: f64 = 1.3;
const XP: i64 = 250;

/// What it takes to be dragged through the street, each time that is told, and to be bumped into on the way: a share of the whole.
const DRAGS: f64 = 0.16;
const BUMPS: f64 = 0.25;

const GRABS: &str = "FLYRANGEDLUNGE01";
const THROWS: &str = "LIFTSTANDTHROW01";
/// In somebody's hands, and through the air; and how often the first begins again, in seconds.
const HELD: &str = "REACTTERRIFIED01";
const HELD_AGAIN: f64 = 1.9;
pub const TUMBLES: &str = "TUMBLE01";
const FLIES_BACK: &str = "REACTKNOCKBACK01";
pub const FLATTENED: &str = "REACTKNOCKOUT01";
/// The ground comes up around it.
const PILLARS: &str = "DCFXPOWEAR_GENERIC_01.EARTH_ROCK_PILLARS_AOE";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Carried {
    ordinal: i64,
    at: [f64; 3],
    speed: [f64; 3],
    told: f64,
    /// When it last began to struggle.
    played: f64,
    /// It was smashed into a wall so hard that it doesn't get up any more. It has to come down first: up there it would stay.
    done: bool,
}

static CARRIED: Mutex<Option<Carried>> = Mutex::new(None);

/// Whom the heroes of the other servers carry, and which player each of them is.
static THEIRS: Mutex<Vec<(u8, Carried)>> = Mutex::new(Vec::new());

/// The middle of the map the layer has. None: nobody is carried, so it has none.
static LAID: Mutex<Option<(usize, [f64; 2], f64)>> = Mutex::new(None);

/// How fast the hero of this server is, in meters a second: whoever flies that fast has to be shown the people of the city earlier.
static SPEED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn goes(speed: f64) {
    SPEED.store((speed.clamp(0., 400.) * 10.) as u32, std::sync::atomic::Ordering::Relaxed);
}

/// Meters by which people are shown earlier.
pub fn sooner() -> f64 {
    let speed = f64::from(SPEED.load(std::sync::atomic::Ordering::Relaxed)) / 10.;
    ((speed - FAST) * 0.8).clamp(0., 70.)
}

/// Where somebody is now who is carried, and how fast it goes there.
pub fn carries(ordinal: i64) -> Option<([f64; 3], [f64; 3])> {
    let now = clock::now();
    let own = (*CARRIED.lock().ok()?).filter(|one| one.ordinal == ordinal && now - one.told < SILENT);
    let Some(one) = own.or_else(|| theirs(ordinal)) else { return bodies::flies(ordinal) };
    Some((std::array::from_fn(|n| one.at[n] + one.speed[n] * (now - one.told + AHEAD).min(0.2)), one.speed))
}

fn theirs(ordinal: i64) -> Option<Carried> {
    let now = clock::now();
    THEIRS.lock().ok()?.iter().map(|one| one.1).find(|one| one.ordinal == ordinal && now - one.told < SILENT)
}

/// What the other servers say of whom their heroes carry, all of them at once. The people of the streets are everybody's own.
pub fn others(all: impl Iterator<Item = (u8, (i64, [f64; 3], [f64; 3]))>) {
    let now = clock::now();
    let some = all.filter(|(_, (ordinal, at, speed))| can_go(*ordinal) && *ordinal >= arena::FIRST && at.iter().chain(speed).all(|part| part.is_finite()));
    if let Ok(mut theirs) = THEIRS.lock() {
        // The same as the last time is no news: that server doesn't answer any more.
        *theirs = some.map(|(who, (ordinal, at, speed))| {
            let before = theirs.iter().find(|one| one.0 == who && one.1.ordinal == ordinal).map(|one| one.1).filter(|one| one.at == at && one.speed == speed && speed != [0.; 3]);
            (who, before.unwrap_or(Carried { ordinal, at, speed, told: now, played: now, done: false }))
        }).collect();
    }
}

/// Whom this server's hero carries, for the others.
pub fn told() -> Option<(i64, [f64; 3], [f64; 3])> {
    let one = (*CARRIED.lock().ok()?)?;
    (one.ordinal >= arena::FIRST && clock::now() - one.told < SILENT).then_some((one.ordinal, one.at, one.speed))
}

/// The hero carries somebody, or that one is still in the air.
pub fn is_busy() -> bool {
    CARRIED.lock().is_ok_and(|one| one.is_some_and(|one| clock::now() - one.told < SILENT))
}

/// The city around whoever is carried, or around a hero at `swings` on a web, if the layer doesn't have that yet.
pub fn lay(city: Option<&City>, swings: Option<[f64; 3]>) -> Option<Json> {
    let carried = (*CARRIED.lock().ok()?).filter(|one| clock::now() - one.told < SILENT);
    let goal: [f64; 2] = match carried {
        Some(one) => std::array::from_fn(|n| one.at[n] + (one.speed[n] * LAY.2).clamp(-150., 150.)),
        None => swings.map(|at| [at[0], at[1]])?,
    };
    let (city, mut laid) = (city?, LAID.lock().ok()?);
    let which = std::ptr::from_ref(city) as usize;
    if laid.is_some_and(|laid| laid.0 == which && (laid.1[0] - goal[0]).hypot(laid.1[1] - goal[1]) < LAY.1 && clock::now() - laid.2 < LAYS_AGAIN) {
        return None;
    }
    *laid = Some((which, goal, clock::now()));
    Some(city.squares(goal, LAY.0))
}

/// Another player is only hit: who is carried of them is `social`'s.
fn can_go(ordinal: i64) -> bool {
    !crate::bosses::forms::is_players(ordinal)
}

fn is_mine(ordinal: i64) -> bool {
    ordinal < arena::FIRST || arena::owner(ordinal) == peers::who()
}

/// Everybody who could be rammed, the nearest first: number, where, 0 for somebody who can be taken along, 2 for another player, or whom another hero has already; whether it is known to stand on the ground there; and how many times as large as anybody it is.
pub fn near(store: &Store, at: [f64; 3], speed: f64, foes: &[Actor], large: impl Fn(i64) -> f64, city: Option<&City>) -> Json {
    if speed < FAST {
        return Json::Null;
    }
    let far = |actor: &Actor| (0..3).map(|n| (actor.position[n] - at[n]).powi(2)).sum::<f64>().sqrt();
    let mut all: Vec<(f64, &Actor)> = foes.iter().map(|actor| (far(actor), actor)).filter(|one| one.0 < NEAR).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Whoever still comes down from the sky isn't there yet.
    json!(all.iter().filter(|(_, actor)| actor.ordinal < arena::FIRST || !arena::falls(store, actor.ordinal)).take(MOST).map(|(_, actor)| {
        let kind = if can_go(actor.ordinal) && theirs(actor.ordinal).is_none() { 0 } else { 2 };
        let large = large(actor.ordinal);
        // A giant is listed where its body begins; here it matters where it stands.
        let place = Some(large).filter(|large| *large > 1.).and_then(|_| patrol::place(store, actor.ordinal)).unwrap_or(actor.position);
        let stands = city.is_some_and(|city| city.ground(place, 0.8).is_some());
        (actor.ordinal, place.map(|part| (part * 100.).round() / 100.), kind, stands, large)
    }).collect::<Vec<_>>())
}

fn hero_plays(store: &Store, name: &str) {
    if let Some(ability) = spells::plays(name) {
        store.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,-1,0,0,0,?,?)", params![store.slot(), clock::now(), ability, Vec::<u8>::new(), Vec::<u8>::new()]);
    }
}

/// The same for anybody, by its number in the game: what the game has to be told.
pub fn shown(store: &Store, key: u64, name: &str) -> Option<Vec<u8>> {
    cast::number(name).and_then(|animation| entity_report::plays(key, avatar::key(&store.character(2)), animation))
}

fn plays(store: &Store, who: &Actor, name: &str) {
    shown(store, who.key, name).into_iter().for_each(arena::shows);
}

fn find(foes: &[Actor], ordinal: i64) -> Option<&Actor> {
    foes.iter().find(|actor| actor.ordinal == ordinal)
}

/// Whom the hero has with it.
pub fn holds(store: &Store) -> Option<i64> {
    let one = (*CARRIED.lock().ok()?)?;
    let gone = store.rows::<(i64,)>("SELECT current FROM tutorial_actor WHERE slot=? AND actor=?", params![store.slot(), one.ordinal]).first().is_some_and(|left| left.0 <= 0);
    (clock::now() - one.told < SILENT && !gone).then_some(one.ordinal)
}

/// The hero has got hold of somebody.
pub fn grabs(store: &Store, foes: &[Actor], ordinal: i64, at: [f64; 3], speed: [f64; 3]) {
    let Some(who) = find(foes, ordinal) else { return };
    // The layer forgets the city with everybody it lets go.
    LAID.lock().iter_mut().for_each(|laid| **laid = None);
    if can_go(ordinal) && theirs(ordinal).is_none() {
        carry(ordinal, at, speed);
        plays(store, who, HELD);
    }
    hero_plays(store, GRABS);
}

/// Somebody is there now, and goes on so fast.
pub fn carry(ordinal: i64, at: [f64; 3], speed: [f64; 3]) {
    if !at.iter().chain(&speed).all(|part| part.is_finite()) || !can_go(ordinal) {
        return;
    }
    if let Ok(mut carried) = CARRIED.lock() {
        let now = clock::now();
        let before = carried.filter(|one| one.ordinal == ordinal && now - one.told < SILENT);
        *carried = Some(Carried { ordinal, at, speed, told: now, played: before.map_or(now, |one| one.played), done: before.is_some_and(|one| one.done) });
    }
}

/// The hero has it in its hands, and it doesn't like that. `foes` are only looked for when they are needed.
pub fn goes_on(store: &Store, foes: impl FnOnce() -> Vec<Actor>, ordinal: i64, at: [f64; 3], speed: [f64; 3]) {
    carry(ordinal, at, speed);
    let due = CARRIED.lock().ok().is_some_and(|mut carried| carried.as_mut().filter(|one| one.ordinal == ordinal && one.told - one.played > HELD_AGAIN).map(|one| one.played = one.told).is_some());
    if due {
        if let Some(who) = find(&foes(), ordinal) {
            plays(store, who, HELD);
        }
    }
}

/// The hero throws it.
pub fn throws(store: &Store, foes: &[Actor], ordinal: i64, at: [f64; 3], speed: [f64; 3]) {
    carry(ordinal, at, speed);
    find(foes, ordinal).filter(|_| can_go(ordinal)).into_iter().for_each(|who| plays(store, who, TUMBLES));
    hero_plays(store, THROWS);
}

/// It is dragged through the street there: that hurts, but nobody is beaten by it. Whoever is in the way is bumped aside.
pub fn drags(store: &Store, foes: &[Actor], ordinal: i64, at: [f64; 3], speed: [f64; 3], fast: f64) {
    let now = clock::now();
    carry(ordinal, at, speed);
    let left = |who: &Actor| store.actor_health(who.ordinal, who.maximum).current;
    let main = find(foes, ordinal).map(|who| (ordinal, ((hurts(fast, who.maximum) as f64 * DRAGS) as i64).min(left(who) - 1))).filter(|hit| hit.1 > 0);
    let around: Vec<&Actor> = near_to(foes, ordinal, at, 5.).filter(|who| left(who) > 0).collect();
    let hits: Vec<(i64, i64)> = main.into_iter().chain(around.iter().map(|who| (who.ordinal, ((hurts(fast, who.maximum) as f64 * BUMPS) as i64).max(1)))).collect();
    if hits.is_empty() {
        return;
    }
    let everybody: Everybody = foes.iter().map(|actor| (actor.ordinal, actor.maximum)).collect();
    // The dice may make a hit harder than that: it still is only dragged.
    let before = main.and_then(|_| find(foes, ordinal)).map(|who| (who, left(who)));
    store.hits(&Blow::plain(&hits, &everybody, XP, now));
    if let Some((who, _)) = before.filter(|(who, before)| *before > 0 && left(who) <= 0) {
        store.set_actor_health(ordinal, 1, who.maximum);
    }
    staggers(store, &around, now, |who| bodies::away(at, who.position, 3.));
}

/// Everybody but `ordinal` who is at most so many meters from there.
fn near_to(foes: &[Actor], ordinal: i64, at: [f64; 3], reach: f64) -> impl Iterator<Item = &Actor> {
    foes.iter().filter(move |actor| actor.ordinal != ordinal && (actor.position[0] - at[0]).hypot(actor.position[1] - at[1]) < reach && (actor.position[2] - at[2]).abs() < 6.)
}

/// The others are knocked away, if they are no giants: that fast, where they can fly.
fn staggers(store: &Store, around: &[&Actor], now: f64, speed: impl Fn(&Actor) -> [f64; 3]) {
    let some: Vec<&&Actor> = around.iter().filter(|who| is_mine(who.ordinal) && who.maximum < HEAVY && store.actor_health(who.ordinal, who.maximum).current > 0).collect();
    let _ = store.all(|| {
        some.iter().for_each(|who| control::knock(store, store.slot(), who.ordinal, now, STAGGERS, spells::IMPACT));
        Ok(())
    });
    some.iter().for_each(|who| plays(store, who, if bodies::sends(who.ordinal, who.position, speed(who)) { TUMBLES } else { FLIES_BACK }));
    // Who was struck down by it flies too (`world_push` shows that).
    around.iter().filter(|who| is_mine(who.ordinal) && who.maximum < HEAVY && store.actor_health(who.ordinal, who.maximum).current <= 0).for_each(|who| {
        bodies::sends(who.ordinal, who.position, speed(who));
    });
}

/// What it takes from somebody with that much health. `fast`: meters a second.
fn hurts(fast: f64, maximum: i64) -> i64 {
    let much = HURTS * (fast / AT).clamp(1., 6.).powf(1.2);
    (much.max(maximum as f64 * AT_LEAST) as i64).clamp(1, maximum.max(1))
}

/// It is smashed into the ground there, or into a wall and has yet to come down: `reach` meters around everybody feels it.
pub fn slams(store: &Store, foes: &[Actor], ordinal: i64, at: [f64; 3], fast: f64, reach: f64, wall: bool) {
    let now = clock::now();
    // It is where it was smashed into something, from right now on (`world_push`).
    carry(ordinal, at, [0.; 3]);
    let alive = |actor: &&Actor| store.actor_health(actor.ordinal, actor.maximum).current > 0;
    let main = find(foes, ordinal).filter(alive);
    let around: Vec<&Actor> = near_to(foes, ordinal, at, reach).filter(alive).collect();
    let hits: Vec<(i64, i64)> = main.iter().map(|who| (who.ordinal, hurts(fast, who.maximum)))
        .chain(around.iter().map(|who| (who.ordinal, ((hurts(fast, who.maximum) as f64 * AROUND) as i64).max(1)))).collect();
    let everybody: Everybody = foes.iter().map(|actor| (actor.ordinal, actor.maximum)).collect();
    if !hits.is_empty() {
        store.hits(&Blow::plain(&hits, &everybody, XP, now));
    }
    if let Some(who) = main {
        if wall && can_go(ordinal) && !alive(&who) {
            store.set_actor_health(ordinal, 1, who.maximum);
            if let Some(one) = CARRIED.lock().ok().as_deref_mut().and_then(Option::as_mut) {
                one.done = true;
            }
        }
        if alive(&who) {
            plays(store, who, if wall { TUMBLES } else { FLATTENED });
        }
        if !wall {
            store.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,?,0,0,0,?,?)", params![store.slot(), now, spells::IMPACT, who.ordinal, PILLARS.as_bytes(), Vec::<u8>::new()]);
        }
        lies(store, who, now);
    }
    staggers(store, &around, now, |who| bodies::away(at, who.position, reach));
    eprintln!("    ram: {} at {:.0} mph into {}, {} around it", main.map_or("nobody".into(), |who| format!("{} of {} health", hits.first().map_or(0, |hit| hit.1), who.maximum)), fast * 2.237, if wall { "a wall" } else { "the ground" }, around.len());
}

/// It takes a while until that one is on its feet again.
fn lies(store: &Store, who: &Actor, now: f64) {
    if is_mine(who.ordinal) && store.actor_health(who.ordinal, who.maximum).current > 0 {
        let _ = store.all(|| {
            control::hold(store, store.slot(), who.ordinal, now, if who.maximum >= HEAVY { STAGGERS } else { LIES }, spells::IMPACT);
            Ok(())
        });
    }
}

/// It came down after a wall, or the hero lost it.
pub fn lands(store: &Store, foes: &[Actor], ordinal: i64, at: [f64; 3]) {
    let now = clock::now();
    carry(ordinal, at, [0.; 3]);
    let Some(who) = find(foes, ordinal).filter(|_| can_go(ordinal)) else { return };
    let done = CARRIED.lock().ok().and_then(|carried| *carried).is_some_and(|one| one.ordinal == ordinal && one.done);
    if done {
        let everybody: Everybody = foes.iter().map(|actor| (actor.ordinal, actor.maximum)).collect();
        store.hits(&Blow::plain(&[(ordinal, 10)], &everybody, XP, now));
    } else if store.actor_health(ordinal, who.maximum).current > 0 {
        plays(store, who, FLATTENED);
        lies(store, who, now);
    }
}

/// Something fast went from there to there since the last look, so many meters wide and so many meters a second fast: a hero, or a car
/// that was hit (`traffic`).
pub struct Goes {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub wide: f64,
    pub fast: f64,
}

impl Goes {
    /// Whether it met somebody there who is so many times as large as anybody.
    pub fn meets(&self, who: [f64; 3], size: f64) -> bool {
        let way: [f64; 3] = std::array::from_fn(|n| self.to[n] - self.from[n]);
        let long = way.iter().map(|part| part * part).sum::<f64>();
        let share = if long < 0.01 { 1. } else { ((0..3).map(|n| (who[n] - self.from[n]) * way[n]).sum::<f64>() / long).clamp(0., 1.) };
        let at: [f64; 3] = std::array::from_fn(|n| self.from[n] + way[n] * share - who[n]);
        at[0].hypot(at[1]) < self.wide + 0.5 * size && (-2.2..2.2 * size).contains(&at[2])
    }

    /// How fast somebody goes off it who was there: most of the way it goes itself, and a little aside.
    pub fn sends(&self, who: [f64; 3]) -> [f64; 3] {
        let way = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let long = way[0].hypot(way[1]).max(0.01);
        let way = way.map(|part| part / long);
        let side = ((who[1] - self.to[1]) * way[0] - (who[0] - self.to[0]) * way[1]).clamp(-1., 1.) * 0.35;
        let fast = self.fast * 0.62;
        [(way[0] - way[1] * side) * fast, (way[1] + way[0] * side) * fast, (3. + self.fast * 0.16).min(10.)]
    }
}

/// A hero bumps into people from here on; from the second on it is a ram. And seconds until the same one can be bumped into again.
pub const BUMPING: (f64, f64) = (13., 44.7);
const BUMPED_AGAIN: f64 = 1.6;

static BUMPED: Mutex<Vec<(i64, f64)>> = Mutex::new(Vec::new());

/// Who is on that way now.
fn on_the_way<'a, 'b>(foes: &'a [Actor], all: &'b [Goes], large: impl Fn(i64) -> f64) -> Vec<(&'a Actor, &'b Goes)> {
    foes.iter().filter_map(|who| {
        let size = large(who.ordinal).clamp(1., 6.);
        all.iter().find(|one| one.meets(who.position, size)).map(|one| (who, one))
    }).collect()
}

/// Whoever is in the way of that is knocked aside, and it hurts a little. The answer is where somebody was.
pub fn bumps(store: &Store, foes: &[Actor], all: &[Goes], large: impl Fn(i64) -> f64) -> Option<[f64; 3]> {
    let now = clock::now();
    bodies::went(all, all.iter().map(|one| one.sends(one.to)));
    let met: Vec<(&Actor, &Goes)> = {
        let mut bumped = BUMPED.lock().ok()?;
        bumped.retain(|one| now - one.1 < BUMPED_AGAIN);
        on_the_way(foes, all, large).into_iter().filter(|(who, _)| {
            let counts = can_go(who.ordinal) && carries(who.ordinal).is_none() && !bumped.iter().any(|one| one.0 == who.ordinal) && store.actor_health(who.ordinal, who.maximum).current > 0
                && (who.ordinal < arena::FIRST || !arena::falls(store, who.ordinal));
            if counts {
                bumped.push((who.ordinal, now));
            }
            counts
        }).collect()
    };
    let first = met.first()?.0.position;
    let hits: Vec<(i64, i64)> = met.iter().map(|(who, one)| (who.ordinal, ((HURTS * 0.5 * (one.fast / AT).min(1.5)).max(who.maximum as f64 * 0.01) as i64).clamp(1, who.maximum.max(1)))).collect();
    let everybody: Everybody = foes.iter().map(|actor| (actor.ordinal, actor.maximum)).collect();
    store.hits(&Blow::plain(&hits, &everybody, XP, now));
    staggers(store, &met.iter().map(|one| one.0).collect::<Vec<_>>(), now, |who| met.iter().find(|one| one.0.ordinal == who.ordinal).map_or([0.; 3], |one| one.1.sends(who.position)));
    Some(first)
}

/// Something great struck there, so many meters around: whoever stands there is blown away by it. That alone hurts nobody.
pub fn bursts(store: &Store, foes: &[Actor], at: [f64; 3], reach: f64) {
    let around: Vec<&Actor> = near_to(foes, i64::MIN, at, reach).filter(|who| can_go(who.ordinal) && carries(who.ordinal).is_none() && (who.ordinal < arena::FIRST || !arena::falls(store, who.ordinal))).collect();
    staggers(store, &around, clock::now(), |who| bodies::away(at, who.position, reach));
}

/// Ten times a second: whoever flies flies on, falls on its back, and gets up after a while.
pub fn flies_on(store: &Store, foes: impl FnOnce() -> Vec<Actor>, city: Option<&City>) {
    let (down, lie) = bodies::tick(city);
    if down.is_empty() && lie.is_empty() {
        return;
    }
    let foes = foes();
    let alive = |ordinal: i64| find(&foes, ordinal).filter(|who| store.actor_health(ordinal, who.maximum).current > 0);
    down.iter().filter_map(|one| alive(one.0)).for_each(|who| plays(store, who, FLATTENED));
    let now = clock::now();
    let _ = store.all(|| {
        lie.iter().filter_map(|ordinal| alive(*ordinal)).filter(|who| is_mine(who.ordinal)).for_each(|who| control::hold(store, store.slot(), who.ordinal, now, STAGGERS, spells::IMPACT));
        Ok(())
    });
}

/// Only one test at a time carries somebody.
#[cfg(test)]
pub static TESTS: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub fn lets_go() {
    *CARRIED.lock().unwrap() = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(ordinal: i64, x: f64, maximum: i64) -> Actor {
        Actor { ordinal, maximum, position: [x, 0., 0.], key: ordinal as u64 }
    }

    #[test]
    fn faster_hurts_more_and_nobody_loses_more_than_it_has() {
        assert!(hurts(45., 9000) < hurts(90., 9000) && hurts(90., 9000) < hurts(200., 9000));
        assert_eq!(hurts(90., 411), 411);
        assert!(hurts(45., 70_000) > 3000);
    }

    #[test]
    fn only_whoever_is_fast_hears_who_is_near() {
        let path = std::env::temp_dir().join(format!("ram-near-{}.sqlite3", std::process::id()));
        let store = Store::open(&path).unwrap();
        let foes = [one(7, 90., 400), one(8, 20., 42_000), one(9, 900., 400), one(10, 30., 5000)];
        let large = |ordinal| if ordinal == 8 { 4. } else { 1. };
        assert!(near(&store, [0.; 3], 10., &foes, large, None).is_null());
        assert_eq!(near(&store, [0.; 3], 60., &foes, large, None), json!([[8, [20., 0., 0.], 0, false, 4.], [10, [30., 0., 0.], 0, false, 1.], [7, [90., 0., 0.], 0, false, 1.]]));
        drop(store);
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }

    #[test]
    fn whoever_is_in_the_way_is_bumped_into() {
        let foes = [one(7, 5., 400), one(8, 20., 42_000), Actor { ordinal: 9, maximum: 400, position: [5., 4., 0.], key: 9 }];
        let goes = |from: f64, to: f64, up: f64| [Goes { from: [from, 0.5, up], to: [to, 0.5, up], wide: 1.3, fast: 25. }];
        let met = |all: &[Goes]| on_the_way(&foes, all, |ordinal| if ordinal == 8 { 4. } else { 1. }).iter().map(|one| one.0.ordinal).collect::<Vec<_>>();
        assert_eq!((met(&goes(3., 6., 0.)), met(&goes(7., 9., 0.)), met(&goes(3., 6., 4.))), (vec![7], vec![], vec![]));
        // A giant is wider and higher, and nobody is passed between two looks.
        assert_eq!((met(&goes(0., 40., 0.)), met(&goes(17., 18., 5.))), (vec![7, 8], vec![8]));
    }

    #[test]
    fn the_others_hear_who_is_carried_where() {
        let _alone = TESTS.lock().unwrap_or_else(|held| held.into_inner());
        lets_go();
        let (boss, player) = (arena::FIRST + 5, crate::bosses::forms::ordinal(2));
        others([(2, (boss, [1., 2., 3.], [0.; 3])), (3, (player, [1.; 3], [0.; 3])), (4, (7, [1.; 3], [0.; 3]))].into_iter());
        assert!(carries(boss) == Some(([1., 2., 3.], [0.; 3])) && carries(player).is_none() && carries(7).is_none() && !is_busy());
        // Whoever carries one itself goes by that; and the people of its streets are nobody else's business.
        carry(boss, [9.; 3], [0.; 3]);
        assert!(carries(boss) == Some(([9.; 3], [0.; 3])) && told() == Some((boss, [9.; 3], [0.; 3])) && is_busy());
        carry(7, [9.; 3], [0.; 3]);
        assert!(told().is_none() && carries(7).is_some());
        lets_go();
        others(std::iter::empty());
        assert!(carries(boss).is_none());
    }

    #[test]
    fn a_ram_carries_hurts_and_lets_go() {
        let _alone = TESTS.lock().unwrap_or_else(|held| held.into_inner());
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/spells.json").is_file() {
            return;
        }
        crate::data::set_folder(world);
        for name in [GRABS, THROWS] {
            assert!(spells::plays(name).is_some(), "{name}");
        }
        for name in [FLIES_BACK, FLATTENED, HELD, TUMBLES] {
            assert!(cast::number(name).is_some(), "{name}");
        }
        let path = std::env::temp_dir().join(format!("ram-check-{}.sqlite3", std::process::id()));
        let store = Store::open(&path).unwrap();
        store.character(2);
        let foes = [one(5, 3., 9000), one(6, 7., 411), one(7, 60., 411)];
        grabs(&store, &foes, 5, [3., 0., 0.], [40., 0., 0.]);
        let (at, speed) = carries(5).unwrap();
        assert!(at[0] >= 3. && at[0] < 12. && speed == [40., 0., 0.] && carries(6).is_none() && holds(&store) == Some(5));
        // The city around it is told once, and again when it is somewhere else.
        let city = crate::heights::of("METROPOLIS/MMET101/MMET101");
        assert!(is_busy() && lay(city, None).is_some_and(|lay| lay[3].as_array().is_some_and(|all| all.len() == 161 * 161)) && lay(city, None).is_none());
        carry(5, [90., 0., 0.], [40., 0., 0.]);
        assert!(lay(city, None).is_some() && lay(city, None).is_none());
        carry(5, [3., 0., 0.], [40., 0., 0.]);
        let left = |ordinal: i64, whole: i64| store.actor_health(ordinal, whole).current;
        // Dragged it is hurt but never beaten, and whoever is in the way is hurt too.
        let whole = left(5, 9000);
        for _ in 0..60 {
            drags(&store, &foes, 5, [4., 0., 0.], [60., 0., 0.], 60.);
        }
        assert!(whole > 100 && left(5, 9000) >= 1 && left(6, 411) < 411 && holds(&store) == Some(5));
        store.set_actor_health(5, 9000, 9000);
        store.set_actor_health(6, 411, 411);
        slams(&store, &foes, 5, [5., 0., 0.], 60., 9., false);
        assert!(carries(5) == Some(([5., 0., 0.], [0.; 3])));
        assert!(left(5, 9000) < 9000 && left(6, 411) < 411 && left(7, 411) == 411);
        assert_eq!(control::held(&store, clock::now()).get(&5), Some(&control::Held::Down));
        // Thrown into a wall that is too much for it: it is beaten once it lies on the ground.
        // Not all of its health: the dice take a little off some hits.
        store.set_actor_health(7, 300, 411);
        throws(&store, &foes, 7, [60., 0., 8.], [50., 0., 0.]);
        assert!(carries(7).is_some() && carries(5).is_none());
        slams(&store, &foes, 7, [66., 0., 8.], 120., 9., true);
        assert!(left(7, 411) == 1 && holds(&store) == Some(7));
        goes_on(&store, Vec::new, 7, [65., 0., 3.], [0., 0., -9.]);
        lands(&store, &foes, 7, [65., 0., 0.]);
        assert!(left(7, 411) == 0 && holds(&store).is_none());
        // Once nobody says where it is any more it is free again.
        CARRIED.lock().unwrap().as_mut().unwrap().told -= 1.;
        assert!(carries(7).is_none());
        // Nobody of that number: nothing breaks.
        slams(&store, &foes, 99, [500., 0., 0.], 60., 9., false);
        lands(&store, &foes, 98, [500., 0., 0.]);
        drop(store);
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }
}
