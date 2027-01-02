//! Whoever is hit hard goes flying: bumped into by a hero or a car, blown away by a great impact, or struck down. Here is where each of them
//! is in the air; `world_push` shows it there as it does with whoever is carried (`ram::carries`), and `ram` says what it does to them.
//! Only in the cities, where it is known how high everything is: elsewhere they would fly through walls.
use crate::clock;
use crate::heights::City;
use crate::ram::Goes;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

type Place = [f64; 3];

/// Meters a second each second, how much is left of a fall and of running into a wall, and how fast it stops on the ground.
const FALLS: f64 = 17.;
const BOUNCES: (f64, f64) = (0.25, 0.35);
const SCRAPES: f64 = 17.;
const FASTEST: f64 = 40.;
/// Nobody flies for longer, and so many at once at most.
const LASTS: f64 = 6.;
const MOST: usize = 24;
/// Seconds it is still shown where it came to lie.
const RESTS: f64 = 0.3;
/// So long what went by counts for those who lie there.
const PASSED: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Body {
    ordinal: i64,
    at: Place,
    speed: Place,
    floor: f64,
    since: f64,
    when: f64,
    down: bool,
    still: Option<f64>,
}

static ALL: Mutex<Vec<Body>> = Mutex::new(Vec::new());
static WENT: Mutex<(f64, Vec<(Goes, Place)>)> = Mutex::new((0., Vec::new()));
/// There is a map of heights where the hero is.
static KNOWN: AtomicBool = AtomicBool::new(false);

/// Off it goes, that fast. False: not here.
pub fn sends(ordinal: i64, at: Place, speed: Place) -> bool {
    if !KNOWN.load(Relaxed) || !at.iter().chain(&speed).all(|part| part.is_finite()) {
        return false;
    }
    let Ok(mut all) = ALL.lock() else { return false };
    all.retain(|one| one.ordinal != ordinal);
    if all.len() >= MOST {
        return false;
    }
    let (now, fast) = (clock::now(), speed[0].hypot(speed[1]).max(0.01));
    let share = (FASTEST / fast).min(1.);
    all.push(Body { ordinal, at, speed: [speed[0] * share, speed[1] * share, speed[2].min(18.)], floor: at[2], since: now, when: now, down: false, still: None });
    true
}

/// Away from there, the harder the nearer it is.
pub fn away(from: Place, at: Place, reach: f64) -> Place {
    let (x, y) = (at[0] - from[0], at[1] - from[1]);
    let far = x.hypot(y);
    let hard = (7. + reach * 0.7) * (1.25 - far / (reach + 1.)).clamp(0.35, 1.);
    // Right in the middle of it: anywhere.
    let (x, y) = if far < 0.3 { clock_way() } else { (x / far, y / far) };
    [x * hard, y * hard, 3.5 + hard * 0.35]
}

fn clock_way() -> (f64, f64) {
    let (y, x) = (clock::roll() * std::f64::consts::TAU).sin_cos();
    (x, y)
}

/// Where somebody is who flies, and how fast.
pub fn flies(ordinal: i64) -> Option<(Place, Place)> {
    let one = *ALL.lock().ok()?.iter().find(|one| one.ordinal == ordinal)?;
    let since = (clock::now() - one.when).clamp(0., 0.2);
    Some((std::array::from_fn(|n| if n == 2 { (one.at[2] + one.speed[2] * since).max(one.floor) } else { one.at[n] + one.speed[n] * since }), one.speed))
}

/// Whether whoever flies has touched the ground. None: it doesn't fly (any more).
pub fn is_down(ordinal: i64) -> Option<bool> {
    ALL.lock().ok()?.iter().find(|one| one.ordinal == ordinal).map(|one| one.down)
}

/// What goes by now, and how fast each way: for those who lie there.
pub fn went(all: &[Goes], ways: impl Iterator<Item = Place>) {
    if let Ok(mut went) = WENT.lock() {
        *went = (clock::now(), all.iter().map(|one| Goes { ..*one }).zip(ways).collect());
    }
}

/// Somebody who lies there was run into just now: so fast it goes off.
pub fn kicked(at: Place) -> Option<Place> {
    let went = WENT.lock().ok().filter(|went| clock::now() - went.0 < PASSED)?;
    went.1.iter().find(|(one, _)| one.meets(at, 1.)).map(|(_, way)| *way)
}

/// Ten times a second. `city`: how high it is where the hero is. The answer is who came down just now, and who got to lie.
pub fn tick(city: Option<&City>) -> (Vec<(i64, Place)>, Vec<i64>) {
    KNOWN.store(city.is_some(), Relaxed);
    let (now, mut down, mut lie) = (clock::now(), Vec::new(), Vec::new());
    let Ok(mut all) = ALL.lock() else { return (down, lie) };
    let Some(city) = city else {
        all.clear();
        return (down, lie);
    };
    for one in all.iter_mut() {
        let passed = (now - std::mem::replace(&mut one.when, now)).clamp(0., 0.3);
        let (was_down, was_still) = (one.down, one.still.is_some());
        one.goes_on(city, now, passed);
        if one.down && !was_down {
            down.push((one.ordinal, one.at));
        }
        if one.still.is_some() && !was_still {
            lie.push(one.ordinal);
        }
    }
    all.retain(|one| one.still.is_none_or(|still| now - still < RESTS));
    (down, lie)
}

impl Body {
    fn goes_on(&mut self, city: &City, now: f64, passed: f64) {
        const STEP: f64 = 0.02;
        for _ in 0..(passed / STEP).round() as usize {
            if self.still.is_some() {
                return;
            }
            self.speed[2] -= FALLS * STEP;
            let next: Place = std::array::from_fn(|n| self.at[n] + self.speed[n] * STEP);
            // What it is under already is no wall: a bridge, a tree, an awning.
            let wall = |x: f64, y: f64| city.top(x, y).is_none_or(|top| top > next[2].max(self.floor) + 1.2);
            let under = wall(self.at[0], self.at[1]);
            if !under && wall(next[0], next[1]) {
                let sides = [wall(next[0], self.at[1]), wall(self.at[0], next[1])];
                for n in 0..2 {
                    self.speed[n] *= if sides[n] || sides == [false; 2] { -BOUNCES.1 } else { 0.7 };
                }
                self.at[2] = next[2].max(self.floor);
            } else {
                self.at = next;
                if let Some(ground) = city.top(next[0], next[1]).filter(|_| !under && !wall(next[0], next[1])) {
                    self.floor = ground;
                }
            }
            if self.at[2] <= self.floor {
                self.at[2] = self.floor;
                let fell = -self.speed[2];
                self.speed[2] = if fell > 5. { fell * BOUNCES.0 } else { 0. };
                self.down = true;
                let fast = self.speed[0].hypot(self.speed[1]);
                let less = ((fast - SCRAPES * STEP) / fast.max(0.01)).max(0.);
                (self.speed[0], self.speed[1]) = (self.speed[0] * less, self.speed[1] * less);
                if fast < 0.4 && self.speed[2] == 0. {
                    (self.speed, self.still) = ([0.; 3], Some(now));
                }
            }
        }
        if now - self.since > LASTS && self.still.is_none() {
            self.at[2] = self.floor;
            (self.speed, self.still, self.down) = ([0.; 3], Some(now), true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn city() -> City {
        // A street of sixty meters, then a house.
        City::made(0, 0, 50, (0..1000).map(|n| if n % 50 >= 20 { 200 } else { 0 }).collect())
    }

    #[test]
    fn it_flies_bounces_off_a_house_and_lies_on_the_street() {
        let city = city();
        let one = |x: f64, speed: Place| Body { ordinal: 7, at: [x, 30., 0.], speed, floor: 0., since: 0., when: 0., down: false, still: None };
        let run = |mut one: Body| {
            let mut most = 0f64;
            for n in 0..60 {
                one.goes_on(&city, f64::from(n) * 0.1, 0.1);
                most = most.max(one.at[2]);
                assert!(one.at[0] < 60.1 && one.at[2] >= 0., "{one:?}");
            }
            (one, most)
        };
        let (free, high) = run(one(5., [14., 0., 7.]));
        assert!(free.still.is_some() && free.down && free.at[2] == 0. && (14. ..32.).contains(&free.at[0]) && (1. ..2.).contains(&high), "{free:?} {high}");
        let (hit, _) = run(one(52., [30., 4., 8.]));
        assert!(hit.still.is_some() && hit.at[0] < 59. && hit.at[1] > 30., "{hit:?}");
        // Under something it goes on along the ground.
        let mut under = one(70., [10., 0., 3.]);
        (0..40).for_each(|n| under.goes_on(&city, f64::from(n) * 0.1, 0.1));
        assert!(under.still.is_some() && under.at[2] == 0. && under.at[0] > 72., "{under:?}");
    }

    #[test]
    fn nearer_is_harder_and_always_away() {
        let (near, far) = (away([0.; 3], [1., 0., 0.], 8.), away([0.; 3], [7., 0., 0.], 8.));
        assert!(near[0] > far[0] && far[0] > 2. && near[1] == 0. && near[2] > 4.);
        let anywhere = away([0.; 3], [0.; 3], 8.);
        assert!(anywhere[0].hypot(anywhere[1]) > 5.);
    }
}
