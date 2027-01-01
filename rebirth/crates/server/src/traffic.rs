//! Cars that drive through the two cities, on the lanes `streets` has worked out. DCUO has none but a few far away. They keep behind each
//! other, stop at the crossings in turn, brake for whoever stands in the road, and turn off where their road ends. The layer in the
//! game draws them (`cars.rs` there) from what is said here ten times a second; other players see them too (`peers`).
use crate::heights::{self, City};
use crate::streets::{self, Lane, Streets};
use crate::{clock, peers};
use serde_json::{json, Value as Json};

/// How many there are around one hero, from how far they come, and how far off they go again.
const MANY: usize = 44;
const COMES: (f64, f64) = (95., 195.);
const GOES: f64 = 225.;
/// A street the hero has just come to is not empty: from so near then, for so many seconds.
const AT_FIRST: (f64, f64) = (12., 5.);
/// How high above the street a hero can be and still see them.
const SEES: f64 = 260.;
/// Meters a second, and how fast they get there and stop.
const DRIVES: f64 = 11.5;
const PULLS: f64 = 2.8;
const BRAKES: f64 = 7.5;
/// Seconds one way may drive at a crossing and then both wait.
const GREEN: f64 = 11.;
const WAITS: f64 = 2.6;
/// Meters before the middle of a crossing's first lane where they stop.
const LINE: f64 = 9.;
/// From the end of its lane so many meters a car looks for another one to turn into.
const TURNS: f64 = 9.;

/// What they are: how long, how wide, and how often there is one.
const KINDS: [(f64, f64, usize); 5] = [(4.6, 1.85, 9), (4.7, 1.85, 4), (4.8, 1.95, 5), (5.6, 2.05, 3), (11., 2.5, 1)];
/// What else stands on the sidewalks by the road and flies off when it is hit: how long, wide and high. A trash can, a cone, a crate, a
/// newspaper box, a carton. Their kinds follow those of the cars.
const THINGS: [(f64, f64, f64); 5] = [(0.64, 0.64, 1.0), (0.44, 0.44, 0.74), (0.84, 0.84, 0.8), (0.5, 0.48, 1.15), (0.6, 0.5, 0.46)];
/// One in so many meters each way at most, so far around the hero, and seconds after which one that was hit stands there again.
const CELL: f64 = 8.;
const STANDS: f64 = 85.;
const ANEW: f64 = 75.;
/// Whoever runs is fast enough to send those flying.
const KICKS: f64 = 5.;
/// Their numbers begin here: each place has its own, the same for all players.
const PLACES: u32 = 2_000_000;

/// How long, wide and high a car is, or one of those things.
fn size(kind: usize) -> (f64, f64, f64) {
    KINDS.get(kind).map_or_else(|| THINGS[(kind - KINDS.len()).min(THINGS.len() - 1)], |one| (one.0, one.1, if kind == 4 { 3.1 } else { 1.9 }))
}

/// How many colours the layer has for each.
const PAINTS: usize = 12;

/// Meters a second from which on whoever runs or flies into a car sends it flying, how much of that it gets, and the most of it.
const STRIKES: f64 = 13.;
const GETS: f64 = 0.72;
const FASTEST: f64 = 62.;
/// How fast it falls, how much is left when it comes down or hits a wall, and how much of its way it loses in a second on the street.
const FALLS: f64 = 17.;
const BOUNCES: (f64, f64) = (0.34, 0.38);
const SCRAPES: f64 = 14.;
/// Seconds it lies there before it goes.
const LIES: f64 = 14.;

/// A car that was hit: no longer on its lane, but in the air, tumbling, or on its roof.
struct Flung {
    speed: [f64; 3],
    /// How it is turned around its own length, and how fast it turns around that and around what is up.
    roll: f64,
    rolls: f64,
    spins: f64,
    /// How high the ground was where it was last known.
    floor: f64,
    /// Since when it lies still.
    still: Option<f64>,
    /// How often something hit it: the layer shows and plays every time.
    hits: i64,
    hard: f64,
}

struct Turn {
    by: [[f64; 2]; 3],
    long: f64,
    done: f64,
    into: usize,
    at: f64,
}

struct Car {
    number: u32,
    kind: usize,
    paint: usize,
    lane: usize,
    /// How far along its lane, in meters as the map counts them.
    s: f64,
    speed: f64,
    likes: f64,
    brakes: bool,
    turn: Option<Turn>,
    /// Where it is and which way it looks.
    at: [f64; 3],
    yaw: f64,
    climbs: f64,
    /// At the end of a road that leads nowhere it goes, and how far it has.
    gone: Option<f64>,
    flung: Option<Flung>,
    /// Since when it waits until the road it turns into is free.
    waits: Option<f64>,
    /// How long another one has been in the same place.
    inside: f64,
}

/// A car as others are told of it: number, kind, paint, place in tenths of a meter... and hundredths of a radian, and so on. All whole
/// numbers: number, what it is (kind and paint), x, y, z, which way, how steep, how fast, whether it brakes, how much of it is there. One that was hit has more:
/// its speed (x, y, z), how it is rolled and how fast, how fast it spins, how often it has been hit, and how hard the last time.
pub type Word = Vec<i64>;

#[derive(Default)]
pub struct Traffic {
    map: String,
    cars: Vec<Car>,
    looked: f64,
    next: f64,
    came: f64,
    last: u32,
    /// Every lane's crossings, worked out when one comes to a city: where it is, from and to.
    crossings: Vec<Vec<[f64; 2]>>,
    /// Where the hero was the last time, and the last blow of every player that was counted.
    hero: Option<[f64; 3]>,
    blows: std::collections::HashMap<u8, u32>,
    /// What stands on the sidewalks around the hero; where something was hit, and when; and when it was looked at last.
    things: Vec<Car>,
    hit: std::collections::HashMap<u32, f64>,
    placed: f64,
}

/// Where other roads cross each lane.
fn crossings(lanes: &[Lane]) -> Vec<Vec<[f64; 2]>> {
    lanes.iter().map(|lane| {
        let mut all: Vec<f64> = lanes.iter().filter(|other| other.along_x != lane.along_x && (other.from..other.to).contains(&lane.side) && (lane.from + 12. ..lane.to - 6.).contains(&other.side)).map(|other| other.side).collect();
        all.sort_by(f64::total_cmp);
        let mut out: Vec<[f64; 2]> = Vec::new();
        for side in all {
            match out.last_mut() {
                Some(last) if side - last[1] < 14. => last[1] = side,
                _ => out.push([side, side]),
            }
        }
        out
    }).collect()
}

/// Whether the roads along x may drive now, or the others.
fn green(along_x: bool, now: f64) -> bool {
    let round = now.rem_euclid(2. * GREEN);
    if along_x { round < GREEN - WAITS } else { (GREEN..2. * GREEN - WAITS).contains(&round) }
}

fn bent(by: &[[f64; 2]; 3], t: f64) -> ([f64; 2], f64) {
    let at = |n: usize| (1. - t) * (1. - t) * by[0][n] + 2. * t * (1. - t) * by[1][n] + t * t * by[2][n];
    let way = |n: usize| (1. - t) * (by[1][n] - by[0][n]) + t * (by[2][n] - by[1][n]);
    ([at(0), at(1)], way(1).atan2(way(0)))
}

impl Lane {
    fn way(&self) -> f64 {
        match (self.along_x, self.up) {
            (true, true) => 0.,
            (true, false) => std::f64::consts::PI,
            (false, true) => std::f64::consts::FRAC_PI_2,
            (false, false) => -std::f64::consts::FRAC_PI_2,
        }
    }

    /// Meters left to its end.
    fn left(&self, s: f64) -> f64 {
        if self.up { self.to - s } else { s - self.from }
    }

    /// How far ahead something is for whoever is at `s`, and how far to the side.
    fn sees(&self, s: f64, at: [f64; 3]) -> (f64, f64) {
        let (along, side) = if self.along_x { (at[0], at[1]) } else { (at[1], at[0]) };
        ((along - s) * if self.up { 1. } else { -1. }, (side - self.side).abs())
    }
}

impl Traffic {
    /// Ten times a second, when the layer asks. `hero`: where it is. `fight`: where one of the great villains is. `people`: who else is about.
    pub fn tick(&mut self, now: f64, map: &str, hero: [f64; 3], fight: Option<[f64; 3]>, people: &[[f64; 3]]) {
        let passed = (now - std::mem::replace(&mut self.looked, now)).clamp(0., 0.4);
        if self.map != map {
            (self.map, self.came, self.next) = (map.to_owned(), now, 0.);
            self.cars.clear();
            self.things.clear();
            self.hit.clear();
            self.crossings = streets::of(map).map(|streets| crossings(&streets.lanes)).unwrap_or_default();
        }
        let Some((streets, city)) = streets::of(map).zip(heights::of(map)) else { return };
        let theirs: Vec<Word> = peers::cars(map);
        // Whoever stands in the road, and how much room each needs.
        let mut in_the_way: Vec<([f64; 3], f64)> = std::iter::once((hero, 1.2)).chain(people.iter().map(|at| (*at, 1.))).chain(peers::heroes(map.as_bytes()).into_iter().map(|one| (one.1, 1.2))).collect();
        in_the_way.extend(fight.map(|at| (at, 14.)));
        in_the_way.extend(theirs.iter().filter(|car| !is_thing(car)).map(|car| (place(car), 2.6)));
        let all: Vec<(u32, [f64; 3], f64)> = self.cars.iter().map(|car| (car.number, car.at, KINDS[car.kind].0)).collect();
        for car in &mut self.cars {
            match &mut car.flung {
                Some(_) => tumbles(car, streets, city, now, passed),
                None => drive(car, streets, &self.crossings, now, passed, &all, &in_the_way),
            }
        }
        for thing in &mut self.things {
            tumbles(thing, streets, city, now, passed);
        }
        self.places(streets, hero, now, &theirs);
        // Two that got into each other at a crossing and stay so: the newer one goes.
        for car in &mut self.cars {
            let meets = car.flung.is_none() && all.iter().any(|(number, at, _)| *number < car.number && flat(*at, car.at) < 2.2 && (at[2] - car.at[2]).abs() < 2.);
            car.inside = if meets { car.inside + passed } else { 0. };
            if car.inside > 1.2 && car.gone.is_none() {
                car.gone = Some(0.);
            }
        }
        self.strikes(map, hero, passed);
        self.cars.retain(|car| car.gone.is_none_or(|gone| gone < 1.) && flat(car.at, hero) < GOES);
        // Another player nearby brings some of their own.
        let share = peers::heroes(map.as_bytes()).iter().filter(|other| flat(other.1, hero) < GOES).count() + 1;
        let first = now - self.came < AT_FIRST.1;
        if now < self.next || fight.is_some_and(|fight| flat(fight, hero) < 90.) {
            return;
        }
        self.next = now + if first { 0. } else { 0.3 };
        for _ in 0..if first { 12 } else { 9 } {
            if self.cars.len() < MANY / share.min(3) {
                self.comes(streets, hero, if first { AT_FIRST.0 } else { COMES.0 }, &theirs);
            }
        }
    }

    /// Whoever comes fast enough sends cars flying, and so does a great blow near them, and a car that flies into another one.
    fn strikes(&mut self, map: &str, hero: [f64; 3], passed: f64) {
        let was = self.hero.replace(hero).filter(|was| passed > 0.01 && flat(*was, hero) < 60.);
        let mut runs: Vec<([f64; 3], [f64; 3])> = was.map(|was| (was, std::array::from_fn(|n| (hero[n] - was[n]) / passed))).into_iter().collect();
        let (mine, others) = (peers::mine(), peers::others());
        runs.extend(others.iter().filter(|other| other.map == map).map(|other| (std::array::from_fn(|n| other.at[n] - other.speed[n] * passed), other.speed)));
        for car in self.cars.iter_mut().chain(&mut self.things) {
            let (long, wide, high) = size(car.kind);
            let thing = car.kind >= KINDS.len();
            for (from, speed) in &runs {
                let fast = speed[0].hypot(speed[1]);
                // Somebody far above its roof passes over it; and what flies already is hit again only by the faster.
                if fast < if thing { KICKS } else { STRIKES } || car.flung.as_ref().is_some_and(|flung| flung.still.is_none() && flung.speed[0].hypot(flung.speed[1]) > fast * 0.5) {
                    continue;
                }
                let met = (0..=8).map(|n| f64::from(n) / 8. * passed).any(|t| {
                    let at: [f64; 3] = std::array::from_fn(|n| from[n] + speed[n] * t - car.at[n]);
                    let (c, s) = (car.yaw.cos(), car.yaw.sin());
                    (at[0] * c + at[1] * s).abs() < long / 2. + 0.8 && (at[1] * c - at[0] * s).abs() < wide / 2. + 0.8 && (-2. ..high + 0.6).contains(&at[2])
                });
                if met {
                    if thing {
                        // Light as it is, it goes off as fast as what hits it, and not quite straight.
                        let (share, wild) = ((FASTEST / fast).min(0.95), (clock::roll() - 0.5) * 0.5);
                        fling(car, [(speed[0] - speed[1] * wild) * share, (speed[1] + speed[0] * wild) * share, (2.5 + fast * 0.22).min(14.)], fast);
                        continue;
                    }
                    let share = GETS * if car.kind == 4 { 0.5 } else { 1. } * (FASTEST / (fast * GETS)).min(1.);
                    let up = (4.5 + fast * 0.15).min(15.) * if car.kind == 4 { 0.6 } else { 1. };
                    fling(car, [speed[0] * share, speed[1] * share, up + speed[2].max(0.) * 0.3], fast);
                }
            }
        }
        // The great blows of all players and their bosses, each once. What was before the first look isn't news.
        for state in mine.iter().chain(&others).filter(|state| state.map == map) {
            let last = state.blows.last().map_or(0, |blow| blow.0);
            let before = self.blows.insert(state.who, last).unwrap_or(last);
            for (_, at, reach, _) in state.blows.iter().filter(|blow| blow.0 > before) {
                // What flies already goes on: it may be what struck there.
                for car in self.cars.iter_mut().chain(&mut self.things).filter(|car| car.flung.as_ref().is_none_or(|flung| flung.still.is_some())) {
                    let far = flat(*at, car.at).max(0.5);
                    if far < reach + 2. && (at[2] - car.at[2]).abs() < reach.max(4.) {
                        let hard = (8. + 1.1 * reach) * (1.2 - far / (reach + 2.));
                        fling(car, [(car.at[0] - at[0]) / far * hard, (car.at[1] - at[1]) / far * hard, 4. + hard * 0.45], hard * 2.);
                    }
                }
            }
        }
        // One pushes the next.
        for n in 0..self.cars.len() {
            let Some((at, speed)) = self.cars[n].flung.as_ref().filter(|flung| flung.speed[0].hypot(flung.speed[1]) > 8.).map(|flung| (self.cars[n].at, flung.speed)) else { continue };
            let mut met = false;
            for thing in self.things.iter_mut().filter(|thing| thing.flung.as_ref().is_none_or(|flung| flung.still.is_some())) {
                if flat(at, thing.at) < 2.4 && (at[2] - thing.at[2]).abs() < 1.8 {
                    fling(thing, [speed[0] * 1.1, speed[1] * 1.1, 4. + speed[2].abs() * 0.4], speed[0].hypot(speed[1]));
                }
            }
            for other in self.cars.iter_mut().filter(|other| other.flung.is_none()) {
                if flat(at, other.at) < 3.4 && (at[2] - other.at[2]).abs() < 1.8 {
                    fling(other, [speed[0] * 0.55, speed[1] * 0.55, 3. + speed[2].abs() * 0.3], speed[0].hypot(speed[1]));
                    met = true;
                }
            }
            if let Some(flung) = self.cars[n].flung.as_mut().filter(|_| met) {
                flung.speed = [speed[0] * 0.5, speed[1] * 0.5, speed[2].abs() * 0.5];
            }
        }
    }

    /// What stands on the sidewalks comes near and goes again with the hero. Where depends on the place alone, so all players have the same.
    fn places(&mut self, streets: &Streets, hero: [f64; 3], now: f64, theirs: &[Word]) {
        // What one of the others hit flies there, and doesn't stand here any more.
        for word in theirs.iter().filter(|word| is_thing(word) && word.len() > 10) {
            let place = u32::try_from(word[0]).unwrap_or(0) / 8;
            self.hit.insert(place, now);
            self.things.retain(|thing| thing.number / 8 != place || thing.flung.is_some());
        }
        for thing in self.things.iter().filter(|thing| thing.flung.is_some()) {
            self.hit.insert(thing.number / 8, now);
        }
        self.things.retain(|thing| thing.gone.is_none_or(|gone| gone < 1.) && flat(thing.at, hero) < STANDS + 15.);
        if now - self.placed < 0.7 {
            return;
        }
        self.placed = now;
        self.hit.retain(|_, when| now - *when < ANEW);
        let (x, y, far) = ((hero[0] / CELL).floor() as i64, (hero[1] / CELL).floor() as i64, (STANDS / CELL) as i64);
        for (i, k) in (-far..=far).flat_map(|i| (-far..=far).map(move |k| (x + i, y + k))) {
            let number = (PLACES + (i.rem_euclid(1024) * 1024 + k.rem_euclid(1024)) as u32) * 8 + u32::from(peers::who() - 1);
            if self.hit.contains_key(&(number / 8)) || self.things.iter().any(|thing| thing.number == number) {
                continue;
            }
            let Some((kind, paint, at, yaw)) = stands(streets, i, k).filter(|one| flat(one.2, hero) < STANDS && (-40. ..SEES).contains(&(hero[2] - one.2[2]))) else { continue };
            self.things.push(Car { number, kind, paint, lane: 0, s: 0., speed: 0., likes: 0., brakes: false, turn: None, at, yaw, climbs: 0., gone: None, flung: None, waits: None, inside: 0. });
        }
    }

    /// One more, somewhere on a lane where there is room, and not before the hero's eyes.
    fn comes(&mut self, streets: &Streets, hero: [f64; 3], near: f64, theirs: &[Word]) {
        let (turn, long) = (clock::roll() * std::f64::consts::TAU, near + (COMES.1 - near) * clock::roll());
        let there = [hero[0] + long * turn.cos(), hero[1] + long * turn.sin(), hero[2]];
        let Some((lane, s)) = streets.lanes.iter().enumerate().filter_map(|(n, lane)| {
            let (s, side) = if lane.along_x { (there[0], there[1]) } else { (there[1], there[0]) };
            ((side - lane.side).abs() < 12. && (lane.from + 8. ..lane.to - 8.).contains(&s) && lane.left(s) > 25.).then_some((n, s, clock::roll()))
        }).min_by(|a, b| a.2.total_cmp(&b.2)).map(|one| (one.0, one.1)) else { return };
        let at = streets.lanes[lane].at(s);
        let taken = self.cars.iter().map(|car| car.at).chain(theirs.iter().map(place)).any(|other| flat(other, at) < 15.);
        if taken || flat(at, hero) < near || !(-40. ..SEES).contains(&(hero[2] - at[2])) || self.crossings[lane].iter().any(|zone| (zone[0] - 8. ..zone[1] + 8.).contains(&s)) {
            return;
        }
        let mut pick = clock::roll() * KINDS.iter().map(|kind| kind.2).sum::<usize>() as f64;
        let kind = KINDS.iter().position(|kind| { pick -= kind.2 as f64; pick < 0. }).unwrap_or(0);
        self.last = self.last % 1_000_000 + 1;
        let likes = DRIVES * (0.85 + 0.3 * clock::roll()) * if kind == 4 { 0.85 } else { 1. };
        self.cars.push(Car { number: self.last * 8 + u32::from(peers::who() - 1), kind, paint: (clock::roll() * PAINTS as f64) as usize % PAINTS, lane, s, speed: likes * 0.8, likes, brakes: false, turn: None, at, yaw: streets.lanes[lane].way(), climbs: 0., gone: None, flung: None, waits: None, inside: 0. });
    }

    fn words(&self) -> Vec<Word> {
        let whole = |value: f64, parts: f64| (value * parts).round() as i64;
        self.cars.iter().chain(&self.things).map(|car| {
            let mut word = vec![
            i64::from(car.number), (car.kind * 100 + car.paint) as i64, whole(car.at[0], 100.), whole(car.at[1], 100.), whole(car.at[2], 100.), whole(car.yaw, 1000.), whole(car.climbs, 1000.), whole(car.speed, 100.), i64::from(car.brakes),
            whole(1. - car.gone.unwrap_or(0.), 100.)];
            if let Some(flung) = &car.flung {
                word.extend(flung.speed.map(|part| whole(part, 100.)));
                word.extend([whole(flung.roll, 1000.), whole(flung.rolls, 1000.), whole(flung.spins, 1000.), flung.hits, whole(flung.hard, 1.)]);
            }
            word
        }).collect()
    }

    /// The cars that fly about now: whoever is in their way is hit by them (`ram::bumps`).
    pub fn flies(&self) -> Vec<crate::ram::Goes> {
        self.cars.iter().filter_map(|car| {
            let speed = car.flung.as_ref().filter(|flung| flung.still.is_none())?.speed;
            let fast = speed.iter().map(|part| part * part).sum::<f64>().sqrt();
            (fast > 7.).then(|| crate::ram::Goes { from: std::array::from_fn(|n| car.at[n] - speed[n] * 0.1), to: car.at, wide: KINDS[car.kind].1 / 2. + 0.7, fast })
        }).collect()
    }

    /// What the layer gets: these and those of the other players.
    pub fn said(&self) -> Json {
        let mine = self.words();
        let all: Vec<Word> = mine.iter().cloned().chain(peers::cars(&self.map)).collect();
        // What only stands there the others know themselves.
        peers::drives(mine.into_iter().filter(|word| !is_thing(word) || word.len() > 10).collect());
        json!(all)
    }
}

/// What stands in that square of the city, if anything does: what it is, its colour, where, and how it is turned. By the road, where nobody walks.
fn stands(streets: &Streets, i: i64, k: i64) -> Option<(usize, usize, [f64; 3], f64)> {
    let mut dice = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (k as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    let mut roll = || {
        dice ^= dice >> 29;
        dice = dice.wrapping_mul(0xBF58_476D_1CE4_E5B9).wrapping_add(0x94D0_49BB_1331_11EB);
        dice ^= dice >> 32;
        (dice >> 11) as f64 / (1u64 << 53) as f64
    };
    if roll() > 0.55 {
        return None;
    }
    let what = roll();
    let kind = [0.34, 0.5, 0.68, 0.86, 1.].iter().position(|most| what < *most).unwrap_or(0);
    let (paint, yaw) = ((roll() * PAINTS as f64) as usize % PAINTS, roll() * std::f64::consts::TAU);
    (0..5).find_map(|_| {
        let (x, y) = ((i as f64 + roll()) * CELL, (k as f64 + roll()) * CELL);
        let z = streets.walk(x, y)?;
        let road = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().find(|(a, b)| {
            let there = (x + a * 2.2, y + b * 2.2);
            streets.walk(there.0, there.1).is_none() && streets.open(there.0, there.1).is_some_and(|low| (0.1..0.5).contains(&(z - low)))
        })?;
        // All of it has to stand on the sidewalk.
        (streets.walk(x + road.0 * 0.5, y + road.1 * 0.5).is_some() && streets.walk(x - road.0, y - road.1).is_some()).then_some(())?;
        // A newspaper box looks at whoever walks by.
        Some((KINDS.len() + kind, paint, [x, y, z], if kind == 3 { f64::atan2(-road.1, -road.0) } else { yaw }))
    })
}

fn is_thing(car: &Word) -> bool {
    car.get(1).is_some_and(|what| *what >= (KINDS.len() * 100) as i64)
}

/// Where a car is that somebody told of.
fn place(car: &Word) -> [f64; 3] {
    [2, 3, 4].map(|n| car.get(n).copied().unwrap_or(0) as f64 / 100.)
}

/// It is hit: off it goes, with that speed.
fn fling(car: &mut Car, speed: [f64; 3], hard: f64) {
    let (c, s) = (car.yaw.cos(), car.yaw.sin());
    // Hit from the side it rolls over, from behind it spins.
    let side = speed[1] * c - speed[0] * s;
    let was = car.flung.take();
    let (roll, hits) = was.as_ref().map_or((0., 0), |was| (was.roll, was.hits));
    let wild = clock::roll() - 0.5;
    car.flung = Some(Flung { speed, roll, rolls: (side * 0.22 + wild * 3.).clamp(-9., 9.), spins: (wild * speed[0].hypot(speed[1]) * 0.16).clamp(-5., 5.), floor: was.as_ref().map_or(car.at[2], |was| was.floor), still: None, hits: hits + 1, hard });
    (car.turn, car.brakes, car.gone) = (None, true, None);
}

/// One that was hit flies, comes down, scrapes along and lies there.
fn tumbles(car: &mut Car, streets: &Streets, city: &City, now: f64, passed: f64) {
    let Some(flung) = &mut car.flung else { return };
    if let Some(since) = flung.still {
        if now - since > LIES {
            *car.gone.get_or_insert(0.) += passed;
        }
        return;
    }
    const STEP: f64 = 0.02;
    for _ in 0..(passed / STEP).round() as usize {
        flung.speed[2] -= FALLS * STEP;
        let next: [f64; 3] = std::array::from_fn(|n| car.at[n] + flung.speed[n] * STEP);
        let street = streets.open(next[0], next[1]);
        // A wall is where nothing open is and the city is higher than the car. What it is under already is none: a bridge, a tree.
        let wall = |x: f64, y: f64| streets.open(x, y).is_none() && city.top(x, y).is_none_or(|top| top > next[2].max(flung.floor) + 1.);
        let under = wall(car.at[0], car.at[1]);
        if !under && wall(next[0], next[1]) {
            let sides = [wall(next[0], car.at[1]), wall(car.at[0], next[1])];
            let fast = flung.speed[0].hypot(flung.speed[1]);
            for n in 0..2 {
                flung.speed[n] *= if sides[n] || sides == [false; 2] { -BOUNCES.1 } else { 0.8 };
            }
            if fast > 9. {
                (flung.hits, flung.hard) = (flung.hits + 1, fast);
            }
            (flung.spins, flung.rolls) = (-flung.spins * 0.6, flung.rolls * 0.7);
            // Up and down it goes on.
            let floor = streets.open(car.at[0], car.at[1]).unwrap_or(car.at[2]);
            car.at[2] = next[2].max(floor.min(car.at[2]));
            continue;
        }
        car.at = next;
        if let Some(ground) = street.or_else(|| city.top(next[0], next[1]).filter(|_| !under)) {
            flung.floor = ground;
        }
        let ground = flung.floor;
        // On its roof or its side it lies a little differently, and the layer draws it turned around its middle.
        if car.at[2] <= ground {
            car.at[2] = ground;
            let down = -flung.speed[2];
            flung.speed[2] = if down > 3.5 { down * BOUNCES.0 } else { 0. };
            if down > 6. {
                (flung.hits, flung.hard) = (flung.hits + 1, down * 1.3);
                (flung.speed[0], flung.speed[1]) = (flung.speed[0] * 0.8, flung.speed[1] * 0.8);
            }
            let fast = flung.speed[0].hypot(flung.speed[1]);
            let less = ((fast - SCRAPES * STEP) / fast.max(0.01)).max(0.);
            (flung.speed[0], flung.speed[1]) = (flung.speed[0] * less, flung.speed[1] * less);
            // It falls over onto one of its four sides, and turns slower.
            flung.spins *= 1. - 1.6 * STEP;
            let side = (flung.roll / std::f64::consts::FRAC_PI_2).round() * std::f64::consts::FRAC_PI_2;
            if fast < 7. || flung.rolls.abs() < 1.5 {
                flung.rolls = (side - flung.roll) * 9.;
            } else {
                flung.rolls *= 1. - 0.9 * STEP;
            }
            if fast < 0.3 && flung.speed[2] == 0. && (side - flung.roll).abs() < 0.03 {
                (flung.still, flung.speed, flung.rolls, flung.spins, flung.roll) = (Some(now), [0.; 3], 0., 0., side);
                break;
            }
        }
        flung.roll += flung.rolls * STEP;
        car.yaw += flung.spins * STEP;
    }
    (car.speed, car.climbs) = (0., car.climbs * 0.9);
}

fn flat(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn drive(car: &mut Car, streets: &Streets, crossings: &[Vec<[f64; 2]>], now: f64, passed: f64, all: &[(u32, [f64; 3], f64)], in_the_way: &[([f64; 3], f64)]) {
    let lane = &streets.lanes[car.lane];
    let (long, wide, _) = KINDS[car.kind];
    // How far it may go until something is in its way.
    let mut room = f64::MAX;
    if let Some(turn) = &car.turn {
        // While it turns it looks straight ahead only.
        let (c, s) = (car.yaw.cos(), car.yaw.sin());
        for (at, half) in all.iter().filter(|other| other.0 != car.number).map(|other| (other.1, other.2 / 2.)).chain(in_the_way.iter().copied()) {
            let (x, y) = (at[0] - car.at[0], at[1] - car.at[1]);
            let (ahead, side) = (x * c + y * s, (y * c - x * s).abs());
            if (0. ..14.).contains(&ahead) && side < wide / 2. + half.min(1.2) && (at[2] - car.at[2]).abs() < 2.5 {
                room = room.min(ahead - long / 2. - half - 1.);
            }
        }
        room = room.max(if turn.done < 0.5 { 0.4 } else { 1. });
    } else {
        for (_, at, other) in all.iter().filter(|other| other.0 != car.number) {
            let (ahead, side) = lane.sees(car.s, *at);
            if ahead > 0. && side < 1.9 && (at[2] - car.at[2]).abs() < 3. {
                room = room.min(ahead - (long + other) / 2. - 2.2);
            }
        }
        for (at, half) in in_the_way {
            let (ahead, side) = lane.sees(car.s, *at);
            if (-0.5..45.).contains(&ahead) && side < wide / 2. + half + 0.3 && (at[2] - car.at[2]).abs() < 2.5 {
                room = room.min(ahead - long / 2. - half - 1.5);
            }
        }
        // The next crossing, while the others drive there. Whoever can't stop any more goes on.
        if !green(lane.along_x, now) {
            for zone in &crossings[car.lane] {
                let line = if lane.up { zone[0] - LINE } else { zone[1] + LINE };
                let ahead = (line - car.s) * if lane.up { 1. } else { -1. } - long / 2.;
                if ahead > -1. && ahead > car.speed * car.speed / (2. * BRAKES) - 1.5 {
                    room = room.min(ahead);
                }
            }
        }
    }
    let likes = if car.turn.is_some() { 5.5 } else if lane.left(car.s) < TURNS + 16. { 7. } else { car.likes };
    // As fast as it can still stop from, softly.
    if car.waits.is_some() {
        room = 0.;
    }
    let may = if room > 200. { likes } else { likes.min((2. * 0.45 * BRAKES * room.max(0.)).sqrt()) };
    car.brakes = may < car.speed - 0.3 || may < 0.3;
    car.speed = (car.speed + (may - car.speed).clamp(-BRAKES * passed, PULLS * passed)).max(0.);
    if room < 0.15 && car.speed < 1.5 {
        car.speed = 0.;
    }
    let step = car.speed * passed;
    if let Some(turn) = &mut car.turn {
        turn.done += step / turn.long;
        let (at, yaw) = bent(&turn.by, turn.done.min(1.));
        let z = streets.open(at[0], at[1]).filter(|z| (z - car.at[2]).abs() < 0.5).unwrap_or(car.at[2]);
        (car.at, car.yaw) = ([at[0], at[1], car.at[2] + (z - car.at[2]) * 0.2], yaw);
        if turn.done >= 1. {
            (car.lane, car.s, car.turn) = (turn.into, turn.at, None);
        }
        return;
    }
    car.s += if lane.up { step } else { -step };
    let at = lane.at(car.s);
    let (front, back) = (lane.at(car.s + 1.6), lane.at(car.s - 1.6));
    (car.at, car.yaw, car.climbs) = (at, lane.way(), (front[2] - back[2]).atan2(3.2) * if lane.up { 1. } else { -1. });
    let left = lane.left(car.s);
    if let Some(gone) = &mut car.gone {
        *gone += passed / 0.8;
    } else if left < TURNS {
        match into(car, streets) {
            Some(turn) => {
                // Not into somebody else; but nobody waits for ever either.
                let others = || all.iter().filter(|other| other.0 != car.number && (other.1[2] - car.at[2]).abs() < 3.);
                let end = [turn.by[2][0], turn.by[2][1], 0.];
                let half = bent(&turn.by, 0.5).0;
                let free = others().all(|other| flat(other.1, end) > 9. && flat(other.1, [half[0], half[1], 0.]) > 6.);
                if free || car.waits.is_some_and(|since| now - since > 9.) {
                    (car.turn, car.waits) = (Some(turn), None);
                } else {
                    car.waits.get_or_insert(now);
                }
            }
            None if left < 4. => car.gone = Some(0.),
            None => {}
        }
    }
}

/// The lane a car turns into at the end of its own. None: there is none.
fn into(car: &Car, streets: &Streets) -> Option<Turn> {
    let lane = &streets.lanes[car.lane];
    let toward = if lane.up { 1. } else { -1. };
    let ways = streets.lanes.iter().enumerate().filter(|(_, other)| other.along_x != lane.along_x).filter_map(|(n, other)| {
        let ahead = (other.side - car.s) * toward;
        // So far beside its own lane it is in the other one.
        let over = (ahead * 0.9).clamp(5., 14.);
        let at = lane.side + if other.up { over } else { -over };
        ((3. ..26.).contains(&ahead) && (other.from..other.to).contains(&at) && other.left(at) > 40.).then(|| {
            let there = other.at(at);
            let corner = if lane.along_x { [other.side, lane.side] } else { [lane.side, other.side] };
            (Turn { by: [[car.at[0], car.at[1]], corner, [there[0], there[1]]], long: (ahead + over) * 0.85, done: 0., into: n, at }, (there[2] - car.at[2]).abs(), clock::roll())
        })
    });
    ways.filter(|way| way.1 < 1.5).min_by(|a, b| a.2.total_cmp(&b.2)).map(|way| way.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_on_the_sidewalk_flies_when_it_is_hit() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        for (map, hero) in [("METROPOLIS/MMET101/MMET101", [1000., -700., 0.]), ("GOTHAM/MGOT101/MGOT101", [475., 750., 0.])] {
            let streets = streets::of(map).unwrap();
            let mut traffic = Traffic::default();
            traffic.tick(100., map, hero, None, &[]);
            let many = traffic.things.len();
            assert!((12..110).contains(&many), "{map}: {many}");
            let some: Vec<_> = traffic.things.iter().map(|thing| (thing.number, thing.at)).collect();
            assert!(some.iter().all(|(number, at)| some.iter().filter(|other| other.0 == *number).count() == 1 && streets.walk(at[0], at[1]).is_some_and(|z| (z - at[2]).abs() < 0.01)));
            // Somebody else who comes there has the same.
            let mut other = Traffic::default();
            other.tick(100., map, hero, None, &[]);
            assert_eq!(some, other.things.iter().map(|thing| (thing.number, thing.at)).collect::<Vec<_>>());
            // Run into: off it goes, lies there, and stands again much later.
            let (number, at) = some[0];
            traffic.hero = Some([at[0] - 0.8, at[1], at[2]]);
            traffic.tick(100.1, map, [at[0], at[1], at[2]], None, &[]);
            assert!(traffic.things.iter().any(|thing| thing.number == number && thing.flung.is_some()), "{map}");
            let word = traffic.words().into_iter().find(|word| word[0] == i64::from(number)).unwrap();
            assert!(is_thing(&word) && word.len() == 18);
            for n in 1..=170 {
                traffic.tick(100.1 + f64::from(n) * 0.1, map, [at[0], at[1], at[2] + 30.], None, &[]);
            }
            assert!(!traffic.things.iter().any(|thing| thing.number == number), "{map}");
            for n in 0..8 {
                traffic.tick(200. + f64::from(n) * 0.5, map, [at[0], at[1], at[2] + 30.], None, &[]);
            }
            assert!(traffic.things.iter().any(|thing| thing.number == number && thing.at == at), "{map}");
        }
    }

    #[test]
    fn they_drive_one_behind_the_other_and_stop_for_people() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        for (map, hero) in [("METROPOLIS/MMET101/MMET101", [1000., -700., 0.]), ("GOTHAM/MGOT101/MGOT101", [475., 750., 0.])] {
            let streets = streets::of(map).unwrap();
            let mut all = Traffic::default();
            let time = std::cell::Cell::new(1000.);
            let step = |all: &mut Traffic, people: &[[f64; 3]]| {
                time.set(time.get() + 0.1);
                all.tick(time.get(), map, hero, None, people);
            };
            for _ in 0..60 {
                step(&mut all, &[]);
            }
            assert!(all.cars.len() > MANY / 3, "{map}: {}", all.cars.len());
            let (mut far, mut turned, mut close, mut stood) = (0., 0, 0, 0);
            for _ in 0..900 {
                let was: Vec<(u32, [f64; 3], bool)> = all.cars.iter().map(|car| (car.number, car.at, car.turn.is_some())).collect();
                step(&mut all, &[]);
                for car in &all.cars {
                    if let Some(was) = was.iter().find(|was| was.0 == car.number) {
                        let long = flat(was.1, car.at);
                        // Never a jump, and always on the ground of a street.
                        assert!(long < 2.2 && (was.1[2] - car.at[2]).abs() < 0.9, "{long} {:?} {:?}", was.1, car.at);
                        far += long;
                        turned += usize::from(car.turn.is_some() && !was.2);
                        stood += usize::from(long < 0.01);
                    }
                    close += all.cars.iter().filter(|other| other.number != car.number && flat(other.at, car.at) < 2.).count();
                }
            }
            println!("{map}: {far:.0} m, {turned} turns, {stood} standing, {close} too close, {} cars", all.cars.len());
            assert!(far > 6000. && turned > 0 && close < 400);
            // Somebody stands in the road: nobody is run over.
            let car = all.cars.iter().find(|car| car.turn.is_none() && car.gone.is_none() && streets.lanes[car.lane].left(car.s) > 80.).unwrap();
            let (number, lane) = (car.number, &streets.lanes[car.lane]);
            let stands = lane.at(car.s + if lane.up { 30. } else { -30. });
            for _ in 0..120 {
                step(&mut all, &[stands]);
                assert!(all.cars.iter().find(|car| car.number == number).is_none_or(|car| flat(car.at, stands) > 3.));
            }
            // And whoever comes at full speed sends it flying, and it comes to rest on the ground again.
            let car = all.cars.iter().filter(|car| car.turn.is_none() && car.gone.is_none() && car.flung.is_none() && car.kind < 4).min_by(|a, b| flat(a.at, hero).total_cmp(&flat(b.at, hero))).unwrap();
            let (number, at) = (car.number, car.at);
            all.hero = Some([at[0] - 4., at[1], at[2] + 0.5]);
            time.set(time.get() + 0.1);
            all.tick(time.get(), map, [at[0] + 2., at[1], at[2] + 0.5], None, &[]);
            let found = |all: &Traffic| all.cars.iter().position(|car| car.number == number);
            assert!(all.cars[found(&all).unwrap()].flung.as_ref().is_some_and(|flung| flung.speed[0] > 30. && flung.hits == 1));
            assert_eq!(all.words()[found(&all).unwrap()].len(), 18);
            let (mut top, mut still) = (0f64, false);
            for _ in 0..130 {
                step(&mut all, &[]);
                if let Some(n) = found(&all) {
                    let car = &all.cars[n];
                    top = top.max(car.at[2] - at[2]);
                    assert!(car.at.iter().all(|part| part.is_finite()) && car.at[2] > at[2] - 12. && flat(car.at, at) < 190., "{at:?} {:?} {:?}", car.at, car.flung.as_ref().map(|flung| flung.speed));
                    still |= car.flung.as_ref().is_some_and(|flung| flung.still.is_some());
                } else {
                    // So far from the hero there are none any more.
                    still = true;
                }
            }
            println!("{map}: {top:.1} m up");
            assert!(top > 0.4 && still, "{top} {still} {:?}", found(&all).map(|n| (all.cars[n].at, all.cars[n].yaw, all.cars[n].flung.as_ref().map(|flung| (flung.speed, flung.roll, flung.rolls)))));
            let words = all.words();
            assert!(words.iter().all(|word| word[9] == 100 || word[9] < 100) && flat(place(&words[0]), all.cars[0].at) < 0.01);
            all.tick(time.get(), "SOMEWHERE", hero, None, &[]);
            assert!(all.cars.is_empty());
        }
    }
}
