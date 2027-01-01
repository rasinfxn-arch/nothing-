//! Ramming: whoever flies into an enemy at more than a hundred miles an hour has got hold of it. From then on the hero flies as it likes
//! and has the enemy with it. Low over the street it is dragged through that, and the street breaks open behind it; dived into the
//! ground, or flown into a building, it is smashed into that, and the hero lets go; and a key throws it to where one looks.
//!
//! The server says who is near and can be rammed (`ram` there, with the pace), and moves the enemy for everybody: it is told where that is
//! all the time. In between, the enemy's own body is put there in every picture, so that it doesn't lag behind. Where the walls and the
//! ground are it says too (`city`). The hero itself is never out of the game's hands.
use crate::city::{City, Met};
use crate::inside::{self, put, read, CAMERA, CONTROLLER, FORWARD, LOOKS_NOW, PLACE, SPEED};
use crate::{graphics, rush, sound, speedo, sprites, things, ways};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;

type Vector = [f32; 3];

/// The key that throws whoever is held.
pub const THROWS: u8 = b'C';
/// Miles an hour it takes, on the player's own speedometer.
const MPH: f32 = 100.;
/// How far aside of its way, and above or below, somebody may be, in the game's units.
const ASIDE_OF_IT: f32 = 400.;
/// How much taller and wider somebody is who is twice as large as anybody.
const TALL: f32 = 200.;
const WIDE: f32 = 150.;
/// Milliseconds until the next one, how long the server's word is good for, and how long after a blow the hero hangs there.
const AGAIN: u64 = 900;
const GOOD: u64 = 700;
const HANGS: u64 = 450;
/// So fast the hero has to be for a wall or the ground to be a blow, or for the street to break open.
pub const HITS: f32 = 2400.;
/// Under so much air the enemy is dragged over the ground.
const LOW: f32 = 190.;
/// How often the server is told where the enemy is, and that it is dragged.
const TELLS: f32 = 0.05;
const DRAGS: f32 = 0.5;
/// A furrow every so many units.
const FURROW: f32 = 210.;
/// How fast somebody is thrown, and how it falls. Longer than that nobody flies.
const THROWN: f32 = 6500.;
const FALLS: f32 = 1500.;
const LASTS: f32 = 16.;
/// Nobody falls deeper than that below where it was: it goes back there.
const DEEP: f32 = 20_000.;

#[derive(Debug, Clone, Copy)]
struct Foe {
    ordinal: i64,
    at: Vector,
    /// 0: it can be taken along; 2: another player, or somebody has it already, so it stays where it is.
    kind: u8,
    /// It stands on the ground, as the server knows from its map of the city.
    stands: bool,
    /// How many times as large as anybody it is.
    large: f32,
}

impl Foe {
    /// By how much it is larger than anybody.
    fn more(&self) -> f32 {
        (self.large - 1.).clamp(0., 4.)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    /// The hero has it.
    Held,
    /// It flies by itself, so fast; and whether it was smashed into something already.
    Flies { speed: Vector, hit: bool },
}

struct Ram {
    body: usize,
    foe: Foe,
    /// Its own body in this game, and its number in the list of everything; and what was taken from it so that nobody bumps into it.
    pawn: Option<(usize, usize)>,
    took: u32,
    part: Part,
    time: f32,
    /// Which way the hero looks, one long; and how fast it was a moment ago.
    way: Vector,
    fast: f32,
    /// Where the enemy is.
    at: Vector,
    told: f32,
    /// How far it was dragged since the last furrow, and for how long since the server heard of it.
    gone: f32,
    drags: f32,
}

struct State {
    near: Vec<Foe>,
    /// Whom the hero holds, as far as the server knows.
    holds: Option<i64>,
    heard: u64,
    /// What the city is like around whoever is carried. None: the server has no map of this place, or hasn't said yet.
    city: Option<City>,
    ram: Option<Ram>,
    last: u64,
    before: Option<Vector>,
    out: Vec<Value>,
}

static STATE: Mutex<State> = Mutex::new(State { near: Vec::new(), holds: None, heard: 0, city: None, ram: None, last: 0, before: None, out: Vec::new() });
static HOLDS: AtomicBool = AtomicBool::new(false);
static THROW: AtomicBool = AtomicBool::new(false);
/// Until when the hero hangs there after a blow; and what stopped it suddenly: 1 a wall, 2 the ground.
static UNTIL: AtomicU64 = AtomicU64::new(0);
static STRUCK: AtomicU8 = AtomicU8::new(0);

fn long(v: Vector) -> f32 {
    v.iter().map(|part| part * part).sum::<f32>().sqrt()
}

fn less(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|n| a[n] - b[n])
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

/// The server says who is near, with every answer about the pace, nothing for whoever is slow; whom the hero holds; and now and
/// then what the city is like around that one.
pub fn told(near: &Value, holds: &Value, city: &Value) {
    let near: Vec<Foe> = serde_json::from_value::<Vec<(i64, Vector, u8, bool, f32)>>(near.clone()).unwrap_or_default().into_iter().map(|(ordinal, at, kind, stands, large)| Foe { ordinal, at: at.map(|part| part * 100.), kind, stands, large }).collect();
    let city = City::read(city);
    if let Ok(mut state) = STATE.lock() {
        (state.near, state.holds, state.heard) = (near, holds.as_i64(), inside::now());
        state.city = city.or(state.city.take());
    }
}

/// What the server is to be told, in order.
pub fn says() -> Vec<Value> {
    STATE.lock().map(|mut state| std::mem::take(&mut state.out)).unwrap_or_default()
}

/// The hero has got hold of somebody.
pub fn holds() -> bool {
    HOLDS.load(Relaxed) && ways::body().is_some()
}

/// The key, or its button. True: there is somebody to throw, and it means nothing else.
pub fn throws() -> bool {
    let holds = holds();
    if holds {
        THROW.store(true, Relaxed);
    }
    holds
}

/// The hero just smashed somebody into something: it hangs there for a moment, and didn't fly into anything itself.
pub fn hangs() -> bool {
    inside::now() < UNTIL.load(Relaxed)
}

/// The hero was stopped suddenly (`ways`). True: it had somebody before it, and that is what happens instead.
pub fn strikes(ground: bool) -> bool {
    let holds = holds();
    if holds {
        STRUCK.store(if ground { 2 } else { 1 }, Relaxed);
    }
    holds
}

/// Who is on the way of somebody at `at` that goes that way (one long) so fast, and is reached next.
fn meets(near: &[Foe], at: Vector, way: Vector, fast: f32) -> Option<Foe> {
    let look = (fast * 0.10).max(350.);
    near.iter().filter_map(|foe| {
        let mut to = less(foe.at, at);
        // A giant is met at its head as well as at its feet, and its body begins sooner.
        to[2] += (-to[2]).clamp(0., TALL * foe.more());
        let wide = WIDE * foe.more();
        let along: f32 = (0..3).map(|n| to[n] * way[n]).sum();
        // One that was passed since the last picture counts as well.
        (along > -0.02 * fast && along < look + wide && long(plus(to, way, -along)) < ASIDE_OF_IT + 0.6 * wide).then_some((along, *foe))
    }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|one| one.1)
}

/// The enemy's own body: whatever the game calls a character, nearest to where the server says it is.
pub unsafe fn find(body: usize, at: Vector, within: f32) -> Option<(usize, usize)> {
    let mut classes: std::collections::HashMap<usize, bool> = Default::default();
    let mut best: Option<(f32, usize, usize)> = None;
    let mut seen = Vec::new();
    for (number, object) in things::numbered() {
        let class = things::class(object);
        let counts = class != 0 && *classes.entry(class).or_insert_with(|| {
            let name = things::text(class).to_uppercase();
            let yes = name.starts_with("DCCHARACTER") || name.contains("PAWN");
            if yes && seen.len() < 12 {
                seen.push(name);
            }
            yes
        });
        if !counts || object == body || things::text(object).starts_with("Default__") {
            continue;
        }
        let far = long(less(read(object, PLACE), at));
        if far < within && best.is_none_or(|best| far < best.0) {
            best = Some((far, number, object));
        }
    }
    if best.is_none() {
        graphics::note(&format!("ram: no body found near {at:.0?}, characters are {seen:?}"));
    }
    best.map(|best| (best.1, best.2))
}

impl State {
    fn say(&mut self, what: &str, ordinal: i64, at: Vector, speed: Vector) {
        self.out.push(json!({"do": what, "who": ordinal, "at": at.map(|part| part / 100.), "speed": speed.map(|part| part / 100.)}));
        // Nobody listens: no server.
        let many = self.out.len();
        self.out.drain(..many.saturating_sub(40));
    }

    /// It is over: the enemy is where it is, and others bump into it again.
    unsafe fn ends(&mut self, ram: &Ram) {
        if let Some(pawn) = ram.pawn.filter(|pawn| things::is_there(*pawn)) {
            things::place_at(pawn.1, ram.at);
            things::tight(pawn.1, ram.took);
        }
        HOLDS.store(false, Relaxed);
        self.city = None;
        self.last = inside::now();
    }
}

/// Smashed into a wall there, or into the ground.
fn blow(state: &mut State, foe: &Foe, at: Vector, speed: Vector, wall: bool) {
    let fast = long(speed).max(1.);
    // The larger it is, the more breaks.
    let more = 1. + 0.2 * foe.more();
    let way = speed.map(|part| part / fast);
    if wall {
        sprites::breaks(at, way.map(|part| -part), (380. + fast * 0.035).min(800.) * more);
    } else {
        sprites::slams(at, (800. + fast * 0.055).min(1700.) * more, fast > 8900.);
    }
    rush::crash(fast.max(5000.) / 70.);
    sound::boom();
    state.say(if wall { "ram-walls" } else { "ram-slams" }, foe.ordinal, at, speed);
    graphics::note(&format!("ram: smashed into {} at {at:.0?}, {:.0} mph", if wall { "a wall" } else { "the ground" }, fast * 0.022_369));
}

/// Once a picture, on the game's own time, for the player's own hero. `flies`: with flight, not on foot.
pub unsafe fn tick(way_now: usize, body: usize, flies: bool, seconds: f32) {
    let seconds = seconds.clamp(0., 0.05);
    let Ok(mut guard) = STATE.lock() else { return };
    let state = &mut *guard;
    let place: Vector = read(body, PLACE);
    let before = state.before.replace(place);
    let struck = STRUCK.swap(0, Relaxed);
    if hangs() {
        put(body, SPEED, [0f32; 3]);
    }
    if seconds <= 0. {
        return;
    }
    let went = before.map_or([0.; 3], |before| less(place, before));
    let fast = long(went) / seconds;
    // Faster than anybody flies: it was put somewhere else.
    let jumped = fast > 60_000.;
    // Another map, another body: there is nothing left to go on with.
    if state.ram.as_ref().is_some_and(|ram| ram.body != body || jumped && ram.part == Part::Held) {
        state.ram = None;
        HOLDS.store(false, Relaxed);
    }
    let Some(mut ram) = state.ram.take() else {
        if !jumped && flies && fast > 2500. && !crate::carried::goes_on() && crate::social::holds().is_none() {
            grabs(state, way_now, body, place, went.map(|part| part / long(went)), fast);
        }
        return;
    };
    ram.time += seconds;
    match ram.part {
        Part::Held => {
            let speed: Vector = read(body, SPEED);
            // Hovering it looks where its body does, and flying to where it goes.
            let looks: Vector = read(way_now, LOOKS_NOW);
            let to = if fast > 600. { went.map(|part| part / long(went)) } else if (0.5..1.5).contains(&long(looks)) { [looks[0], looks[1], 0.] } else { ram.way };
            let turned = plus(ram.way, less(to, ram.way), (12. * seconds).min(1.));
            ram.way = turned.map(|part| part / long(turned).max(0.01));
            let level = ram.way[0].hypot(ram.way[1]).max(0.05);
            let share = (fast / 3000.).min(1.);
            // A little to the right, or the hero's own back hides it.
            // A giant is held at its middle, further off and further aside: the player has to see where it goes.
            let more = ram.foe.more();
            let (far, up, aside) = (80. + 40. * share + 50. * more, 30. - 10. * share, 45. + 60. * more);
            // The game shows both only after it moved the hero on.
            let next = plus(place, speed, seconds);
            let side = [-ram.way[1] / level * aside, ram.way[0] / level * aside];
            ram.at = [next[0] + ram.way[0] / level * far + side[0], next[1] + ram.way[1] / level * far + side[1], next[2] + up + ram.way[2] * far * 0.6];
            if let Some(low) = state.city.as_ref().filter(|_| more > 0.).and_then(|city| city.under([ram.at[0], ram.at[1], ram.at[2]])) {
                // But its feet don't go through the street.
                ram.at[2] = (ram.at[2] - 0.4 * TALL * more).max(low.min(ram.at[2]));
            }
            ram.fast = fast.max(ram.fast * (1. - 5. * seconds));
            // Right after it got hold of it the hero is slowed down by that one's own body, and by whoever hits it: no wall, no blow.
            let blown = match struck {
                _ if ram.time < 0.3 => None,
                1 => state.city.as_ref().is_none_or(|city| city.stops(place, ram.way)).then_some(true),
                2 => Some(false),
                _ => None,
            };
            let thrown = THROW.swap(false, Relaxed);
            // The server doesn't know of it any more: it died, or the hero did. Or a friend picked the hero up.
            let lost = crate::carried::goes_on() || ram.time > 1.5 && inside::now() < state.heard + GOOD && state.holds != Some(ram.foe.ordinal);
            if let Some(wall) = blown {
                graphics::note(&format!("ram: held for {:.1} s, then stopped at {place:.0?}", ram.time));
                let blown = ram.way.map(|part| part * ram.fast.max(HITS));
                if wall {
                    // Between the hero and the wall.
                    ram.at = [place[0] + ram.way[0] * 50., place[1] + ram.way[1] * 50., place[2] + 20.];
                    ram.part = Part::Flies { speed: [-ram.way[0] * 260. * (1. + more), -ram.way[1] * 260. * (1. + more), 120.], hit: true };
                } else {
                    ram.at[2] = state.city.as_ref().and_then(|city| city.under(ram.at)).filter(|low| (low - place[2]).abs() < 250.).unwrap_or(place[2]);
                }
                blow(state, &ram.foe, ram.at, blown, wall);
                UNTIL.store(inside::now() + HANGS, Relaxed);
                put(body, SPEED, [0f32; 3]);
                HOLDS.store(false, Relaxed);
                if !wall {
                    if flies {
                        ways::stands();
                    }
                    return state.ends(&ram);
                }
                ram.time = 0.;
            } else if thrown || lost {
                let seen: Vector = read(read(read(way_now, CONTROLLER), CAMERA), FORWARD);
                let seen = if (0.5..1.5).contains(&long(seen)) { seen } else { ram.way };
                let speed = if lost { [0.; 3] } else { plus(seen.map(|part| part * THROWN), went.map(|part| part / seconds), 1.) };
                (ram.part, ram.time) = (Part::Flies { speed, hit: lost }, 0.);
                HOLDS.store(false, Relaxed);
                if thrown {
                    sprites::grabs(ram.at, seen, false);
                    rush::crash(40.);
                    state.say("ram-throws", ram.foe.ordinal, ram.at, speed);
                }
                graphics::note(&format!("ram: {} at {:.0?}, {:.0} mph", if lost { "lost" } else { "thrown" }, ram.at, long(speed) * 0.022_369));
            } else if let Some(low) = state.city.as_ref().and_then(|city| city.under(ram.at)).filter(|low| fast > HITS && (0. ..LOW).contains(&(ram.at[2] - low))) {
                // Through the street with it.
                ram.at[2] = low;
                ram.gone += long(went);
                ram.drags += seconds;
                if ram.gone >= FURROW {
                    ram.gone = 0.;
                    let level = [ram.way[0] / level, ram.way[1] / level, 0.];
                    sprites::plows(ram.at, level, fast.min(7000.));
                }
                if ram.drags >= DRAGS {
                    ram.drags = 0.;
                    rush::crash(fast / 160.);
                    state.say("ram-drags", ram.foe.ordinal, ram.at, ram.way.map(|part| part * fast));
                }
            }
        }
        Part::Flies { mut speed, mut hit } => {
            speed[2] -= FALLS * seconds;
            let step = speed.map(|part| part * seconds);
            let mut lies = None;
            match state.city.as_ref().and_then(|city| city.meets(ram.at, plus(ram.at, step, 1.))) {
                Some(Met::Wall(there)) => {
                    let way = speed.map(|part| part / long(speed).max(1.));
                    ram.at = there;
                    if !hit {
                        blow(state, &ram.foe, ram.at, speed, true);
                    }
                    (hit, speed) = (true, [-way[0] * 220., -way[1] * 220., speed[2].min(0.)]);
                }
                Some(Met::Ground(there)) => lies = Some(there),
                None => ram.at = plus(ram.at, step, 1.),
            }
            // Where there is no map the ground is as deep as where it stood; and there is always some.
            if lies.is_none() && ram.at[2] < ram.foe.at[2] && state.city.as_ref().is_none_or(|city| city.within(ram.at)) {
                lies = Some([ram.at[0], ram.at[1], ram.foe.at[2]]);
            } else if lies.is_none() && (ram.at[2] < ram.foe.at[2] - DEEP || ram.time > LASTS) {
                (lies, hit, speed) = (Some(ram.foe.at), true, [0.; 3]);
            }
            if let Some(there) = lies {
                ram.at = there;
                if hit {
                    // It was smashed into a wall before that, or only fell.
                    if speed[2] < -500. {
                        sprites::hits(there, 330.);
                    }
                    state.say("ram-lands", ram.foe.ordinal, there, [0.; 3]);
                } else {
                    blow(state, &ram.foe, there, speed, false);
                }
                return state.ends(&ram);
            }
            ram.part = Part::Flies { speed, hit };
        }
    }
    if let Some(pawn) = ram.pawn {
        if things::is_there(pawn) {
            things::place_at(pawn.1, ram.at);
            if ram.part == Part::Held {
                things::faces(pawn.1, [-ram.way[0], -ram.way[1]]);
            }
        } else {
            ram.pawn = None;
        }
    }
    ram.told += seconds;
    if ram.told >= TELLS {
        ram.told = 0.;
        let (what, goes) = match ram.part {
            Part::Held => ("ram-goes", went.map(|part| part / seconds)),
            Part::Flies { speed, .. } => ("ram-flies", speed),
        };
        state.say(what, ram.foe.ordinal, ram.at, goes);
    }
    state.ram = Some(ram);
}

/// The hero flies that way, so fast: whether somebody is there to get hold of.
unsafe fn grabs(state: &mut State, way_now: usize, body: usize, place: Vector, way: Vector, fast: f32) {
    let now = inside::now();
    if speedo::current_mph() < MPH || state.near.is_empty() || now > state.heard + GOOD || now < state.last + AGAIN || hangs() || crate::toss::goes_on() || crate::smash::goes_on() || crate::hooks::OPEN.load(Relaxed) {
        return;
    }
    let Some(foe) = meets(&state.near, place, way, fast) else { return };
    let pawn = if foe.kind == 0 { find(body, foe.at, 450. + WIDE * foe.more()) } else { None };
    graphics::note(&format!("ram: {:.0} mph into {} (kind {}, {:.1} times as large, on the ground {}) at {:.0?}, its body {}", speedo::current_mph(), foe.ordinal, foe.kind, foe.large, foe.stands, foe.at, if pawn.is_some() { "found" } else { "not found" }));
    state.say("ram-grabs", foe.ordinal, foe.at, way.map(|part| part * fast));
    sprites::grabs(foe.at, way, fast > 8900.);
    rush::crash(fast / 100.);
    sound::boom();
    THROW.store(false, Relaxed);
    if foe.kind != 0 {
        // Nobody carries that one away: it takes the blow where it stands.
        blow(state, &foe, foe.at, way.map(|part| part * fast), false);
        UNTIL.store(now + HANGS, Relaxed);
        put(body, SPEED, [0f32; 3]);
        state.last = now;
        return;
    }
    let took = pawn.map_or(0, |pawn| things::loose(pawn.1));
    HOLDS.store(true, Relaxed);
    let looks: Vector = read(way_now, LOOKS_NOW);
    // Straight down on somebody: on the way it looks.
    let way = if way[0].hypot(way[1]) > 0.15 { way } else { [looks[0], looks[1], way[2]] };
    state.ram = Some(Ram { body, foe, pawn, took, part: Part::Held, time: 0., way, fast, at: foe.at, told: 0., gone: 0., drags: 0. });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_the_next_one_on_its_way() {
        let foe = |ordinal: i64, at: Vector| Foe { ordinal, at, kind: 0, stands: false, large: if ordinal == 9 { 4. } else { 1. } };
        let near = [foe(1, [900., 0., 0.]), foe(2, [500., 200., -100.]), foe(3, [300., 900., 0.]), foe(4, [-600., 0., 0.])];
        assert_eq!(meets(&near, [0.; 3], [1., 0., 0.], 9000.).map(|foe| foe.ordinal), Some(2));
        // Slower it looks less far; the other way there is another one, and up there nobody.
        assert!(meets(&near, [0.; 3], [1., 0., 0.], 4500.).is_none());
        assert_eq!(meets(&near, [0.; 3], [-1., 0., 0.], 9000.).map(|foe| foe.ordinal), Some(4));
        assert!(meets(&near, [0., 0., 2000.], [1., 0., 0.], 9000.).is_none());
        // A giant's head is as good as its feet; over it there is nobody.
        let giant = [foe(9, [700., 0., 0.])];
        assert!(meets(&giant, [0., 0., 600.], [1., 0., 0.], 4500.).is_some() && meets(&giant, [0., 0., 1500.], [1., 0., 0.], 4500.).is_none());
    }

    #[test]
    fn it_reads_who_is_near_and_tells_in_order() {
        told(&json!([[7, [1., 2., 3.], 0, true, 4.0]]), &json!(7), &json!([0, 0, 2, [0, 0, 0, 0]]));
        let mut state = STATE.lock().unwrap();
        assert!(state.near.len() == 1 && state.near[0].at == [100., 200., 300.] && state.near[0].large == 4. && state.near[0].stands && state.holds == Some(7) && state.city.is_some());
        state.say("ram-goes", 7, [100., 0., 0.], [4500., 0., 0.]);
        drop(state);
        assert_eq!(says(), [json!({"do": "ram-goes", "who": 7, "at": [1., 0., 0.], "speed": [45., 0., 0.]})]);
        told(&Value::Null, &Value::Null, &Value::Null);
        assert!(STATE.lock().unwrap().near.is_empty() && STATE.lock().unwrap().city.take().is_some() && says().is_empty());
    }
}
