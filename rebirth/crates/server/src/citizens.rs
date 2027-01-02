//! People who live in the two cities: around every hero some of them walk along the sidewalks and by the water (`streets`), stop for a
//! look, go round the corner, and run when one of the great villains is near (`bosses`). They are nobody's enemy. Who is
//! flown or driven into goes through the air (`bodies`), lies there, gets up and runs; the recorded passers-by who only stand do that too, and stand again. Nobody comes up on a roof, in a yard or in the middle of the road, and nobody appears right before the hero's eyes.
use crate::arena::{self, Sort};
use crate::conn::Conn;
use crate::patrol::{self, far, state};
use crate::store::Store;
use crate::streets::{self, Streets};
use crate::ram::{self, Goes};
use crate::{bodies, city, clock, peers, styles};
use rusqlite::params;
use std::rc::Rc;

/// Bodies of ordinary people: DCUO's own citizens of Metropolis and Gotham, and nobody who is a captive, a soldier or half a monster.
pub const PEOPLE: [usize; 17] = [27, 53, 56, 57, 71, 136, 138, 139, 140, 152, 155, 156, 262, 265, 266, 275, 335];
/// How many there are around one hero, how far from it they come, and how far off they go again.
const MANY: usize = 36;
const COMES: (f64, f64) = (42., 85.);
const GOES: f64 = 110.;
/// A street that was empty when the hero came fills up at once, from so near.
const AT_FIRST: (f64, f64) = (14., 8.);
/// Meters a second: down the street, and away from a fight that is nearer than that.
const WALKS: f64 = 1.45;
const RUNS: f64 = 5.8;
const SCARED: f64 = 75.;
/// Meters somebody looks ahead: for the next step, and for which way to go on.
const AHEAD: (f64, f64) = (3., 15.);
/// Seconds after which whoever finds no way back to a sidewalk goes.
const LOST: f64 = 25.;
/// Seconds somebody lies after a flight, and runs away from there then; and how near others are who run as well.
const LIES: f64 = 3.;
const FLEES: f64 = 7.;
const SHOCKED: f64 = 14.;
/// How high above the street a hero can be and still see anybody down there.
const SEES: f64 = 90.;

const WANTS: (&str, &str) = ("street_people", "(slot INTEGER PRIMARY KEY, off INTEGER NOT NULL DEFAULT 0)");

struct Walker {
    ordinal: i64,
    at: [f64; 3],
    way: f64,
    /// It stands until then, and goes on until then.
    stands: f64,
    goes: f64,
    /// How fast it goes now, and when the game was told last.
    speed: f64,
    told: f64,
    /// Since when it is off the sidewalk.
    lost: Option<f64>,
    /// How it is after it was hit, and what it runs from until when.
    hit: Option<Hit>,
    flees: Option<([f64; 3], f64)>,
}

/// Somebody who was hit flies, and lies from then on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Flies { down: bool },
    Lies(f64),
}

/// A recorded passer-by who was hit, and is wherever that took it.
struct Stander {
    key: u64,
    at: [f64; 3],
    hit: Option<Hit>,
}

/// The number somebody of the map itself has for `bodies`, where nobody else has one below zero.
fn number(key: u64) -> i64 {
    key as i64 | i64::MIN
}

pub struct Citizens {
    store: Rc<Store>,
    map: Vec<u8>,
    here: Vec<Walker>,
    looked: f64,
    next: f64,
    /// When the hero came to this city.
    came: f64,
    standers: Vec<Stander>,
    /// Where the other heroes were, and when.
    others: Vec<(u8, [f64; 3], f64)>,
}

/// Which way one goes on along a sidewalk: as far and as straight as it leads, and back only where it ends.
fn onward(streets: &Streets, at: [f64; 3], way: f64) -> Option<f64> {
    const WAYS: i32 = 16;
    let part = std::f64::consts::TAU / f64::from(WAYS);
    // The streets lie along the map.
    let begin = (way / part).round() * part;
    (-WAYS / 2..WAYS / 2).map(|n| (f64::from(n) * part, streets.free(at[0], at[1], begin + f64::from(n) * part, AHEAD.1))).filter(|(_, far)| *far >= AHEAD.0)
        .map(|(turn, far)| (begin + turn, far - 3. * turn.abs() - if turn.abs() > 2.4 { 12. } else { 0. })).max_by(|a, b| a.1.total_cmp(&b.1)).map(|best| best.0)
}

/// What becomes of somebody who was hit: how it is now, where it is and how fast it goes if that changed, and whether it came down just now.
fn goes_on(number: i64, hit: Option<Hit>, now: f64) -> (Option<Hit>, Option<([f64; 3], [f64; 3])>, bool) {
    match hit {
        Some(Hit::Flies { down }) => match (bodies::flies(number), bodies::is_down(number)) {
            (Some((at, speed)), Some(is)) => {
                // Slower than this the game would have it walk.
                let speed = if speed[0].hypot(speed[1]) < 0.4 { [0., 0., speed[2]] } else { speed };
                (Some(Hit::Flies { down: is }), Some((at, speed)), is && !down)
            }
            _ => (Some(Hit::Lies(now + LIES)), None, false),
        },
        Some(Hit::Lies(until)) if now < until => (hit, None, false),
        _ => (None, None, false),
    }
}

impl Citizens {
    pub fn new(store: Rc<Store>) -> Self {
        store.tables(&[WANTS]);
        Self { store, map: Vec::new(), here: Vec::new(), looked: 0., next: 0., came: 0., standers: Vec::new(), others: Vec::new() }
    }

    /// Whether the player wants any. They are there unless somebody said no.
    pub fn wanted(&self) -> bool {
        self.store.one::<(i64,)>("SELECT off FROM street_people WHERE slot=?", [self.store.slot()]).is_none_or(|row| row.0 == 0)
    }

    pub fn on(&mut self, yes: bool) {
        self.store.run("INSERT OR REPLACE INTO street_people VALUES (?,?)", params![self.store.slot(), i64::from(!yes)]);
        if !yes {
            self.leave();
        }
    }

    /// Where those are who are not on a sidewalk now: cars stop for them.
    pub fn on_the_road(&self) -> Vec<[f64; 3]> {
        self.here.iter().filter(|one| one.lost.is_some()).map(|one| one.at).collect()
    }

    /// What goes along the street now that fast: whoever is in its way flies off. The other heroes count as well, as every server moves its own people.
    pub fn hit(&mut self, mut all: Vec<Goes>) {
        let now = clock::now();
        let heroes = peers::heroes(&self.map);
        for (who, at) in &heroes {
            let Some(was) = self.others.iter_mut().find(|other| other.0 == *who) else {
                self.others.push((*who, *at, now));
                continue;
            };
            let long = far(was.1, *at);
            if long < 0.01 && now - was.2 < 0.5 {
                continue;
            }
            let fast = long / (now - was.2).max(0.05);
            if long < 60. && fast > ram::BUMPING.0 {
                all.push(Goes { from: was.1, to: *at, wide: 1.5, fast });
            }
            (was.1, was.2) = (*at, now);
        }
        self.others.retain(|other| heroes.iter().any(|hero| hero.0 == other.0));
        if !all.is_empty() {
            self.send_off(now, |at| all.iter().find(|by| by.meets(at, 1.)).map(|by| (by.sends(at), by.from)));
        }
    }

    /// Something great struck there, so many meters around.
    pub fn blown(&mut self, from: [f64; 3], reach: f64) {
        self.send_off(clock::now(), |at| (far(from, at) < reach).then(|| (bodies::away(from, at, reach), from)));
    }

    /// `how`: how fast somebody flies off who is there, and from where it came.
    fn send_off(&mut self, now: f64, how: impl Fn([f64; 3]) -> Option<([f64; 3], [f64; 3])>) {
        let mut met = Vec::new();
        for one in self.here.iter_mut().filter(|one| !matches!(one.hit, Some(Hit::Flies { .. }))) {
            let Some((speed, from)) = how(one.at) else { continue };
            if bodies::sends(one.ordinal, one.at, speed) {
                one.hit = Some(Hit::Flies { down: false });
                one.flees = Some((from, 0.));
                met.push(one.at);
                ram::shown(&self.store, arena::key_of(one.ordinal), ram::TUMBLES).into_iter().for_each(arena::shows);
            }
        }
        for (key, home) in city::standing() {
            let had = self.standers.iter().position(|one| one.key == key);
            let at = had.map_or(home, |n| self.standers[n].at);
            if had.is_some_and(|n| matches!(self.standers[n].hit, Some(Hit::Flies { .. }))) {
                continue;
            }
            let Some((speed, _)) = how(at) else { continue };
            if bodies::sends(number(key), at, speed) {
                let one = Stander { key, at, hit: Some(Hit::Flies { down: false }) };
                match had {
                    Some(n) => self.standers[n] = one,
                    None => self.standers.push(one),
                }
                met.push(at);
                ram::shown(&self.store, key, ram::TUMBLES).into_iter().for_each(arena::shows_here);
            }
        }
        let Some(first) = met.first() else { return };
        peers::blow(Some(*first), 2.2, false);
        for one in self.here.iter_mut().filter(|one| one.hit.is_none()) {
            if let Some(at) = met.iter().find(|at| far(**at, one.at) < SHOCKED) {
                one.flees = Some((*at, now + FLEES));
            }
        }
    }

    /// The recorded ones who were hit: in the air, on the ground, and on their feet again.
    fn stand_up(&mut self, now: f64) {
        if self.standers.is_empty() {
            return;
        }
        let there = city::standing();
        self.standers.retain(|one| there.iter().any(|who| who.0 == one.key));
        for one in &mut self.standers {
            let (next, moved, down) = goes_on(number(one.key), one.hit, now);
            one.hit = next;
            if let Some((at, speed)) = moved {
                one.at = at;
                arena::moves_key(one.key, at, speed);
            }
            if down {
                ram::shown(&self.store, one.key, ram::FLATTENED).into_iter().for_each(arena::shows_here);
            }
        }
    }

    fn leave(&mut self) {
        self.standers.clear();
        std::mem::take(&mut self.here).iter().for_each(|one| patrol::remove(&self.store, one.ordinal));
    }

    /// Ten times a second. `fight`: where one of the great villains fights now.
    pub fn tick(&mut self, conn: &Conn, fight: Option<[f64; 3]>) {
        let now = clock::now();
        if now - self.looked < 0.09 {
            return;
        }
        let passed = (now - std::mem::replace(&mut self.looked, now)).clamp(0., 0.5);
        let Some(location) = conn.location.as_ref().filter(|_| conn.hero_sent) else { return };
        if self.map != location.map {
            self.leave();
            self.map = location.map.clone();
            (self.next, self.came) = (now + 3., now);
        }
        let Some(streets) = streets::of(&String::from_utf8_lossy(&self.map).to_uppercase()) else { return };
        let hero = location.at.map(|bits| f64::from(f32::from_bits(bits)));
        // Whoever was sent away with everybody else is forgotten; whoever is far off goes.
        let gone: Vec<Walker> = self.here.extract_if(.., |one| far(one.at, hero) > GOES || one.lost.is_some_and(|since| now - since > LOST) || state(&self.store, one.ordinal).is_none()).collect();
        gone.iter().for_each(|one| patrol::remove(&self.store, one.ordinal));
        self.stand_up(now);
        for one in &mut self.here {
            if one.hit.is_some() {
                let (next, moved, down) = goes_on(one.ordinal, one.hit, now);
                one.hit = next;
                if let Some((at, speed)) = moved {
                    one.at = at;
                    self.store.run("UPDATE arena_npc SET x=?, y=?, z=? WHERE npc=?", params![at[0], at[1], at[2], one.ordinal]);
                    arena::moves(one.ordinal, at, speed);
                }
                if down {
                    ram::shown(&self.store, arena::key_of(one.ordinal), ram::FLATTENED).into_iter().for_each(arena::shows);
                }
                if one.hit.is_none() {
                    // On its feet again it gets away from there.
                    (one.speed, one.lost, one.flees) = (0., None, one.flees.map(|from| (from.0, now + FLEES)));
                }
                continue;
            }
            let from = one.at;
            let there = |way: f64, long: f64| (from[0] + long * way.cos(), from[1] + long * way.sin());
            // Running one goes over the road and through yards too.
            let open = |way: f64| [1.5, 3.].into_iter().all(|long| { let at = there(way, long); streets.open(at.0, at.1).is_some_and(|z| (z - from[2]).abs() < 1.) });
            let walks = streets.walk(from[0], from[1]).is_some();
            one.lost = if walks { None } else { one.lost.or(Some(now)) };
            let scared = fight.filter(|fight| far(*fight, from) < SCARED).or(one.flees.filter(|flees| now < flees.1).map(|flees| flees.0));
            let was = (one.way, one.speed);
            if let Some(fight) = scared {
                if one.speed != RUNS {
                    one.way = (from[1] - fight[1]).atan2(from[0] - fight[0]) + (clock::roll() - 0.5) * 0.8;
                }
                one.speed = RUNS;
            } else if now < one.stands {
                one.speed = 0.;
            } else if one.speed == 0. || one.speed == RUNS {
                (one.speed, one.goes) = (WALKS, now + 9. + 16. * clock::roll());
            } else if now >= one.goes {
                (one.speed, one.stands) = (0., now + 2. + 6. * clock::roll());
                // Back again afterwards, now and then.
                if clock::roll() < 0.15 {
                    one.way += std::f64::consts::PI;
                }
            }
            if one.speed == RUNS {
                if !open(one.way) {
                    match [0.5, -0.5, 1., -1., 1.57, -1.57, 2.2, -2.2].into_iter().find(|turn| open(one.way + turn)) {
                        Some(turn) => one.way += turn,
                        None => one.speed = 0.,
                    }
                }
            } else if one.speed > 0. && !walks {
                // Off the road again, the shortest way.
                match streets.nearest(from[0], from[1], 45.).map(|at| (at[1] - from[1]).atan2(at[0] - from[0])).filter(|way| open(*way)) {
                    Some(way) => one.way = way,
                    None => (one.speed, one.stands) = (0., now + 4.),
                }
            } else if one.speed > 0. && streets.free(from[0], from[1], one.way, AHEAD.0) < AHEAD.0 {
                match onward(streets, from, one.way) {
                    Some(way) => one.way = way,
                    None => (one.speed, one.stands) = (0., now + 4.),
                }
            }
            let speed = [one.speed * one.way.cos(), one.speed * one.way.sin(), 0.];
            one.at = [from[0] + speed[0] * passed, from[1] + speed[1] * passed, from[2]];
            // Their feet are on the ground there, whatever stands or hangs over it.
            if let Some(ground) = streets.open(one.at[0], one.at[1]).filter(|ground| (ground - from[2]).abs() < 1.) {
                one.at[2] = ground;
            }
            // The game walks them on by itself in between.
            if (one.way, one.speed) != was || now - one.told > if one.speed > 0. { 0.7 } else { 4. } {
                one.told = now;
                self.store.run("UPDATE arena_npc SET x=?, y=?, z=? WHERE npc=?", params![one.at[0], one.at[1], one.at[2], one.ordinal]);
                if one.speed > 0. { arena::moves(one.ordinal, one.at, speed) } else { arena::faces(one.ordinal, one.at, one.way) }
            }
        }
        // Another player nearby brings some of their own.
        let share = peers::heroes(&self.map).iter().filter(|other| far(other.1, hero) < GOES).count() + 1;
        if now < self.next || self.here.len() >= MANY / share.min(2) + 1 || fight.is_some_and(|fight| far(fight, hero) < SCARED) || !self.wanted() {
            return;
        }
        let first = now - self.came < AT_FIRST.1;
        self.next = now + if first { 0.1 } else { 0.35 };
        let turn = clock::roll() * std::f64::consts::TAU;
        let near = if first { AT_FIRST.0 } else { COMES.0 };
        let long = near + (COMES.1 - near) * clock::roll();
        let (x, y) = (hero[0] + long * turn.cos(), hero[1] + long * turn.sin());
        let Some([x, y]) = streets.nearest(x, y, 12.).filter(|at| far([at[0], at[1], hero[2]], hero) > near) else { return };
        let Some(z) = streets.walk(x, y).filter(|z| (-30. ..SEES).contains(&(hero[2] - z))) else { return };
        // Nobody stands in somebody else.
        if self.here.iter().any(|one| far(one.at, [x, y, z]) < 2.5) {
            return;
        }
        let Some(way) = onward(streets, [x, y, z], clock::roll() * std::f64::consts::TAU) else { return };
        if let Ok(ordinal) = arena::place(&self.store, (*clock::pick(&PEOPLE), 0), Sort::Dummy, 1, [x, y, z], way, " ") {
            arena::flees(&self.store, ordinal);
            // With the moves come those for standing, walking and running: these bodies have none of their own.
            arena::learns(&self.store, ordinal, &styles::hits(&[styles::MARTIAL]));
            self.here.push(Walker { ordinal, at: [x, y, z], way, stands: 0., goes: now + 8. + 14. * clock::roll(), speed: 0., told: 0., lost: None, hit: None, flees: None });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Location;

    #[test]
    fn people_walk_down_the_street_and_run_from_a_fight() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        if !world.join("baked/cast.json.gz").is_file() {
            return;
        }
        assert!(PEOPLE.iter().all(|body| crate::cast::guise(*body, 0, Some(true)).is_some_and(|guise| guise.is_person())));
        let path = std::env::temp_dir().join(format!("citizens-check-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        let mut conn = Conn::new(20904, 1, 0.);
        let hero = [1120.5f64, -769.5, -2.1];
        conn.location = Some(Location { map: b"METROPOLIS/MMET101/MMET101".to_vec(), at: hero.map(|part| (part as f32).to_bits()), facing: [1f32.to_bits(), 0, 0] });
        conn.hero_sent = true;
        let mut some = Citizens::new(store.clone());
        for _ in 0..400 {
            (some.looked, some.next) = (0., 0.);
            some.tick(&conn, None);
        }
        // Some have walked out of sight by then.
        assert!((MANY / 2..=MANY + 1).contains(&some.here.len()), "{}", some.here.len());
        // Down on a sidewalk, and on their feet: a step ahead, and never a jump.
        let streets = streets::of("METROPOLIS/MMET101/MMET101").unwrap();
        let wrong: Vec<_> = some.here.iter().filter(|one| !(streets.walk(one.at[0], one.at[1]).is_some_and(|z| (z - one.at[2]).abs() < 0.3) && [0., WALKS].contains(&one.speed))).map(|one| (one.at, one.speed, streets.walk(one.at[0], one.at[1]))).collect();
        assert!(wrong.is_empty(), "{wrong:?}");
        let before: std::collections::HashMap<i64, [f64; 3]> = some.here.iter().map(|one| (one.ordinal, one.at)).collect();
        some.next = f64::MAX;
        for _ in 0..20 {
            some.looked = clock::now() - 0.1;
            some.tick(&conn, None);
        }
        let went: Vec<f64> = some.here.iter().filter_map(|one| Some(far(one.at, *before.get(&one.ordinal)?))).collect();
        assert!(went.len() > MANY / 3 && went.iter().all(|far| *far < 4.5) && went.iter().filter(|far| **far > 1.).count() > went.len() / 3, "{went:?}");
        some.on(false);
        assert!(some.here.is_empty() && !some.wanted());
        some.on(true);
        for _ in 0..60 {
            (some.looked, some.next) = (0., 0.);
            some.tick(&conn, None);
        }
        // One of the villains comes: off they go.
        for _ in 0..10 {
            some.looked = clock::now() - 0.1;
            some.tick(&conn, Some(hero));
        }
        // Who is farther off goes on walking.
        let near: Vec<f64> = some.here.iter().filter(|one| far(one.at, hero) < SCARED - 1.).map(|one| one.speed).collect();
        assert!(!near.is_empty() && near.iter().all(|speed| *speed == RUNS || *speed == 0.) && near.iter().filter(|speed| **speed == RUNS).count() > near.len() / 2, "{near:?}");
        // A hero flies through one of them: off it goes, lies there, and runs when it is up again. Who stands near runs at once.
        let _one = ram::TESTS.lock().unwrap_or_else(|test| test.into_inner());
        let city = crate::heights::of("METROPOLIS/MMET101/MMET101");
        bodies::tick(city);
        // All of them at once: one may stand right at a wall, or fly to where there is no sidewalk, but never all.
        let was: std::collections::HashMap<i64, [f64; 3]> = some.here.iter().map(|one| (one.ordinal, one.at)).collect();
        some.hit(was.values().map(|at| Goes { from: [at[0] - 9., at[1], at[2] + 1.], to: [at[0] + 9., at[1], at[2] + 1.], wide: 1.5, fast: 90. }).collect());
        assert!(some.here.iter().filter(|one| one.hit == Some(Hit::Flies { down: false })).count() > was.len() / 2);
        let (mut high, mut lay, mut ran) = (0f64, false, false);
        for _ in 0..140 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            bodies::tick(city);
            some.looked = clock::now() - 0.1;
            some.tick(&conn, None);
            for (one, at) in some.here.iter().filter_map(|one| Some((one, was.get(&one.ordinal)?))) {
                high = high.max(one.at[2] - at[2]);
                lay |= matches!(one.hit, Some(Hit::Lies(_)));
                ran |= lay && one.hit.is_none() && one.speed == RUNS && far(one.at, *at) > 5.;
            }
            if ran {
                break;
            }
        }
        assert!(high > 1. && lay && ran, "{high} {lay} {ran}");
        arena::clear(&store);
        some.looked = 0.;
        some.next = f64::MAX;
        some.tick(&conn, None);
        assert!(some.here.is_empty());
        drop((some, store));
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }
}
