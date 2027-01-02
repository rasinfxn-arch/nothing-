//! Cars in the streets of the two cities. Where they drive says the server (`traffic.rs` there). What they look like are the models others made
//! (`models.rs`): the scene draws them with everything else that stands in the street. Here are only their shadows, and their lamps and what those shine on.
use crate::shade::Camera;
use crate::models::{self, Coat};
use crate::sprites::Corner;
use serde_json::Value;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::Mutex;

type Vector = [f32; 3];

/// What a surface is, for the shader (`ps_car`).
const SHADOW: f32 = 5.;
const SHINES: f32 = 6.;
const GLOWS: f32 = 9.;
/// From this kind on they are things on the sidewalk, no cars (`litter.rs`).
pub const THINGS: usize = 5;
/// So far away, in the game's units, nobody sees them any more, and there they begin to come.
const FAR: (f32, f32) = (17_500., 21_500.);
/// Milliseconds without a word after which there are none.
const FRESH: u64 = 1500;
/// Ordinary ones, as light: silver, white, black, grey, blue, red, dark green, beige, wine, navy, petrol, graphite.
const INKS: [Vector; 12] = [
    [0.42, 0.44, 0.47], [0.78, 0.78, 0.76], [0.012, 0.012, 0.015], [0.13, 0.14, 0.15], [0.03, 0.10, 0.34], [0.42, 0.02, 0.02], [0.02, 0.10, 0.06], [0.50, 0.42, 0.30], [0.16, 0.01, 0.03], [0.01, 0.02, 0.09], [0.02, 0.16, 0.20], [0.05, 0.055, 0.06],
];

/// A corner of something flat that lies on the street: centimeters ahead, to the side and up; and where on it that is.
type Point = (Vector, [f32; 2]);

/// What drives for each kind the server has, by its paint; with its lamps: how far ahead, to the side and up, in front and behind.
fn looks_like(kind: usize, paint: usize) -> (&'static str, [Vector; 2]) {
    match (kind, paint) {
        (0, 3) => ("car-police", [[250., 62., 68.], [-250., 70., 76.]]),
        (0, 1 | 5 | 10) => ("car-sport", [[218., 66., 62.], [-218., 60., 86.]]),
        (0, _) => ("car-sedan", [[247., 62., 68.], [-247., 70., 76.]]),
        (1, _) => ("car-taxi", [[258., 78., 86.], [-258., 86., 86.]]),
        (2, 0 | 1 | 6 | 7) => ("car-pickup", [[255., 74., 84.], [-256., 80., 84.]]),
        (2, _) => ("car-suv", [[206., 68., 82.], [-206., 78., 96.]]),
        (3, _) => ("car-van", [[240., 80., 84.], [-240., 86., 88.]]),
        _ => ("car-fire", [[372., 104., 72.], [-372., 108., 72.]]),
    }
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

fn dot(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| a[n] * b[n]).sum()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    pub kind: usize,
    paint: usize,
    /// In the game's units: where it is now, and how fast.
    pub at: Vector,
    pub yaw: f32,
    climbs: f32,
    pub speed: f32,
    brakes: bool,
    there: f32,
    /// How far its wheels have turned.
    rolls: f32,
    /// What was said last.
    said: (Vector, f32),
    /// How much of it has come already: none appears at once.
    came: f32,
    /// Something hit it: its speed, how it is rolled over and how fast, how fast it spins, and how often it was hit.
    flung: Option<Flung>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Flung {
    speed: Vector,
    roll: f32,
    said: f32,
    rolls: f32,
    spins: f32,
    hits: u32,
}

/// How fast a car falls in the game's units, as the server counts it.
const FALLS: f32 = 1700.;

#[derive(Default)]
struct All {
    cars: HashMap<u64, Car>,
    heard: u64,
    drawn: u64,
}

static ALL: Mutex<Option<All>> = Mutex::new(None);

fn now() -> u64 {
    crate::inside::now()
}

/// A turn to the other angle on the shortest way.
fn toward(from: f32, to: f32, much: f32) -> f32 {
    from + ((to - from + TAU * 1.5).rem_euclid(TAU) - TAU / 2.) * much
}

/// What the server says, ten times a second: `[number, what it is, x, y, z, which way, how steep, how fast, whether it brakes, how much of it is there]`.
pub fn told(said: &Value) {
    if let Ok(mut all) = ALL.lock() {
        let crashes = all.get_or_insert_with(All::default).hear(said, now());
        drop(all);
        for (at, speed, hard) in crashes {
            let far = crate::ways::place().map_or(3000., |hero: Vector| { let way = plus(at, hero, -1.); dot(way, way).sqrt() });
            if far < 14_000. {
                crate::sprites::crash(plus(at, [0., 0., 1.], 70.), speed, hard);
            }
            let loud = (0.35 + hard / 50.).min(1.) / (1. + (far / 2200.).powi(2));
            if loud > 0.01 {
                crate::sound::plays(crate::sound::CRASHES, loud, 0.);
            }
            if far < 1500. && hard > 12. {
                crate::rush::crash(hard * 0.7);
            }
        }
    }
}

impl All {
    /// Says where one was hit just now, how fast it goes off and how hard that was.
    fn hear(&mut self, said: &Value, now: u64) -> Vec<(Vector, Vector, f32)> {
        let Some(said) = said.as_array() else { return Vec::new() };
        let mut cars = HashMap::with_capacity(said.len());
        let mut crashes = Vec::new();
        for one in said {
            let part = |n: usize| one[n].as_i64().unwrap_or(0) as f32;
            let (Some(number), what) = (one[0].as_u64(), one[1].as_u64().unwrap_or(0) as usize) else { continue };
            let (at, yaw) = ([part(2), part(3), part(4)], part(5) / 1000.);
            let was = self.cars.get(&number).filter(|was| { let off = plus(was.at, at, -1.); dot(off, off) < 1500. * 1500. });
            let flung = one[10].is_i64().then(|| {
                let (roll, before) = (part(13) / 1000., was.and_then(|was| was.flung));
                let hits = part(16) as u32;
                if hits > before.map_or(0, |before| before.hits) && was.is_some() {
                    // What is light makes little of it.
                    crashes.push((at, [part(10), part(11), part(12)], if what / 100 >= THINGS { (part(17) * 0.3).min(11.) } else { part(17) }));
                }
                Flung { speed: [part(10), part(11), part(12)], roll: before.map_or(0., |before| before.roll), said: roll, rolls: part(14) / 1000., spins: part(15) / 1000., hits }
            });
            let car = Car { kind: (what / 100).min(9), paint: what % 100 % INKS.len(), at: was.map_or(at, |was| was.at), yaw: was.map_or(yaw, |was| was.yaw), climbs: part(6) / 1000., speed: part(7), brakes: one[8] == 1, there: part(9) / 100., rolls: was.map_or(0., |was| was.rolls), said: (at, yaw), came: was.map_or(0., |was| was.came), flung };
            cars.insert(number, car);
        }
        (self.cars, self.heard) = (cars, now);
        crashes
    }

    /// They go on between two words, and softly to where they really are.
    fn goes_on(&mut self, now: u64) {
        let passed = (now.saturating_sub(std::mem::replace(&mut self.drawn, now)) as f32 / 1000.).min(0.1);
        let since = now.saturating_sub(self.heard) as f32 / 1000.;
        let soft = 1. - (-passed * 7.).exp();
        for car in self.cars.values_mut() {
            car.came = (car.came + passed / 0.7).min(1.);
            if let Some(flung) = &mut car.flung {
                // It flies on as it was told, and never through the street on its own.
                let falls = if flung.speed[2].abs() > 1. { 0.5 * FALLS * since * since } else { 0. };
                let should = plus(plus(car.said.0, flung.speed, since), [0., 0., -1.], falls);
                let quick = 1. - (-passed * 16.).exp();
                let goes = plus(car.at, flung.speed, passed);
                car.at = plus(goes, plus(should, goes, -1.), quick);
                car.yaw = toward(car.yaw + flung.spins * passed, car.said.1 + flung.spins * since, quick);
                flung.roll += flung.rolls * passed;
                flung.roll += (flung.said + flung.rolls * since - flung.roll) * quick;
                continue;
            }
            let step = |yaw: f32, seconds: f32| [yaw.cos() * car.speed * seconds, yaw.sin() * car.speed * seconds, 0.];
            let should = plus(car.said.0, step(car.said.1, since), 1.);
            let goes = plus(car.at, step(car.yaw, passed), 1.);
            car.at = plus(goes, plus(should, goes, -1.), soft);
            car.yaw = toward(car.yaw, car.said.1, soft);
            car.rolls = (car.rolls + car.speed * passed / 34.) % TAU;
        }
    }
}

/// The ways one of them lies: ahead, to its side, up. And how much higher its middle is than it would be on its wheels: turned over it lies on its side or its roof.
fn lies(car: &Car, half: [f32; 2]) -> ([Vector; 3], Vector) {
    let ((s, c), (up, level)) = (car.yaw.sin_cos(), car.climbs.sin_cos());
    let (ahead, side, over) = ([c * level, s * level, up], [-s, c, 0.], [-c * up, -s * up, level]);
    let (rs, rc) = car.flung.map_or(0., |flung| flung.roll).sin_cos();
    let axes = [ahead, plus(side.map(|part| part * rc), over, rs), plus(over.map(|part| part * rc), side, -rs)];
    // It turns around its middle.
    let lifts = half[1] * rc.abs() + half[0] * rs.abs();
    (axes, plus(plus(car.at, over, lifts), axes[2], -half[1]))
}

/// One as the scene draws it: what it is, where, how it lies, and what is its own.
pub struct Drives {
    pub built: &'static models::Built,
    pub at: Vector,
    pub axes: [Vector; 3],
    pub coat: Coat,
    /// Its headlights shine: where their light is, and how much of it.
    pub shines: Option<(Vector, f32)>,
}

fn is_dark(day: f32) -> f32 {
    let sky = crate::weather::now();
    // In the rain they have their lamps on by day as well.
    (1. - day).max(0.55 * sky.rain * sky.outside)
}

/// All of them that are near enough to be seen. They go on by what passed since the last time.
pub fn drive(camera: &Camera, day: f32) -> Vec<Drives> {
    let Ok(mut all) = ALL.lock() else { return Vec::new() };
    let Some(all) = all.as_mut().filter(|all| now().saturating_sub(all.heard) < FRESH) else { return Vec::new() };
    all.goes_on(now());
    let dark = is_dark(day);
    all.cars.values().filter(|car| car.kind < THINGS).filter_map(|car| {
        let from = plus(car.at, camera.at, -1.);
        let far = dot(from, from).sqrt();
        let (name, [front, _]) = looks_like(car.kind, car.paint);
        let built = models::get(name).filter(|_| far < FAR.1)?;
        // All of it is behind the camera, or beside the picture.
        let (deep, reach) = (dot(from, camera.ahead), built.reach + 60.);
        if deep < -reach || [(camera.right, camera.lens[0]), (camera.up, camera.lens[1])].iter().any(|(axis, lens)| dot(from, *axis).abs() * lens > deep.max(0.) + reach * (lens + 1.)) {
            return None;
        }
        let (axes, at) = lies(car, [(built.top[1] - built.low[1]) * 0.42, built.top[2] / 2.]);
        let there = car.there.min(car.came).min((FAR.1 - far) / (FAR.1 - FAR.0)).clamp(0., 1.);
        let paint = models::own_paint(name).map(|_| INKS[car.paint]);
        let shines = (dark > 0.3 && car.flung.is_none() && far < 3500.).then(|| (plus(plus(at, axes[0], front[0] + 190.), axes[2], 55.), 1.1 * dark * there));
        Some(Drives { built, at, axes, coat: Coat { rolls: car.rolls, paint, there }, shines })
    }).collect()
}

/// Where the wheels of those near that place roll, and how fast.
pub fn wheels(hero: Vector) -> Vec<(Vector, f32)> {
    let Ok(all) = ALL.lock() else { return Vec::new() };
    let Some(all) = all.as_ref() else { return Vec::new() };
    let near = all.cars.values().filter(|car| car.kind < THINGS && car.flung.is_none() && { let from = plus(car.at, hero, -1.); dot(from, from) < 1600. * 1600. });
    near.flat_map(|car| {
        let at = looks_like(car.kind, car.paint).0;
        models::wheels(at).into_iter().flat_map(|wheels| under_wheels(wheels, car.at, car.yaw)).map(|at| (at, car.speed.abs()))
    }).collect()
}

/// Where four wheels stand on the street.
pub fn under_wheels([front, rear, _, beside]: [f32; 4], at: Vector, yaw: f32) -> [Vector; 4] {
    let (s, c) = yaw.sin_cos();
    let side = if beside < 0. { 0. } else { beside + 12. };
    [(front, side), (front, -side), (rear, side), (rear, -side)].map(|(x, y)| [at[0] + c * x - s * y, at[1] + s * x + c * y, at[2]])
}

/// Their shadows, lamps and the light of those on the street, as the camera sees them: triangles for the graphics card, the farthest first. `day`: how much
/// light there is, 0 to 1.
pub fn shown(camera: &Camera, day: f32) -> Vec<Corner> {
    let Ok(all) = ALL.lock() else { return Vec::new() };
    let Some(all) = all.as_ref().filter(|all| now().saturating_sub(all.heard) < FRESH && models::ready()) else { return Vec::new() };
    let mut some: Vec<(f32, Car)> = all.cars.values().map(|car| { let from = plus(car.at, camera.at, -1.); (dot(from, from).sqrt(), *car) }).filter(|one| one.0 < FAR.1).collect();
    some.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out = Vec::new();
    for (far, car) in some {
        draws(&car, camera, far, is_dark(day), &mut out);
    }
    out
}

fn draws(car: &Car, camera: &Camera, far: f32, dark: f32, out: &mut Vec<Corner>) {
    let thing = car.kind.checked_sub(THINGS).map(|n| (n, crate::litter::size(n)));
    let (name, [front, rear]) = looks_like(car.kind, car.paint);
    let there = car.there.min(car.came).min((FAR.1 - far) / (FAR.1 - FAR.0)).clamp(0., 1.) * 0.98;
    let ([ahead, side, over], _) = lies(&Car { flung: None, ..*car }, [0.; 2]);
    let from = plus(car.at, camera.at, -1.);
    let [long, wide] = if let Some((_, half)) = thing { [half[0], half[1]] } else { models::get(name).map_or([250., 92.], |built| [built.top[0], built.top[1].min(105.)]) };
    let (deep, reach) = (dot(from, camera.ahead), long + 1100.);
    if there < 0.01 || deep < -reach || [(camera.right, camera.lens[0]), (camera.up, camera.lens[1])].iter().any(|(axis, lens)| dot(from, *axis).abs() * lens > deep.max(0.) + reach * (lens + 1.)) {
        return;
    }
    let mut put = |faces: [(Vector, [f32; 2]); 3], what: f32, more: f32, ink: Vector| {
        let seen = faces.map(|(place, _)| [dot(place, camera.right) * camera.lens[0], dot(place, camera.up) * camera.lens[1], dot(place, camera.ahead)]);
        if seen.iter().any(|seen| seen[2] < 25.) || [0, 1].iter().any(|n| seen.iter().all(|seen| seen[*n] > seen[2]) || seen.iter().all(|seen| seen[*n] < -seen[2])) {
            return;
        }
        out.extend(std::array::from_fn::<_, 3, _>(|n| Corner([seen[n][0], seen[n][1], seen[n][2], faces[n].1[0], faces[n].1[1], 0., what, more, ink[0], ink[1], ink[2], there, over[0], over[1], over[2], 0.])));
    };
    let turned = |v: Vector| plus(plus(plus(from, ahead, v[0]), side, v[1]), over, v[2]);
    // What lies on the street: the shadow, and by night the light ahead of it.
    let flat = |x: [f32; 2], y: f32, high: f32| -> [[Point; 3]; 2] {
        let corner = |u: f32, v: f32| ([x[0] + (x[1] - x[0]) * u, y * (2. * v - 1.), high], [2. * u - 1., 2. * v - 1.]);
        let [p, q, r, t] = [corner(0., 0.), corner(1., 0.), corner(1., 1.), corner(0., 1.)];
        [[p, q, r], [p, r, t]]
    };
    let soft = if thing.is_some() { 14. } else { 45. };
    flat([-long - soft, long + soft], wide + soft, 7.).into_iter().for_each(|faces| put(faces.map(|(at, uv)| (turned(at), uv)), SHADOW, 0., [0.; 3]));
    if let Some((n, half)) = thing {
        let (axes, at) = lies(car, [half[1], half[2] / 2.]);
        crate::litter::draws(n, car.paint, axes, at, camera, there, out);
        return;
    }
    if car.flung.is_some() {
        return;
    }
    if dark > 0.3 {
        for n in 0..4 {
            // In pieces, so that the one before the camera isn't lost as a whole.
            flat([long + 10. + 250. * n as f32, long + 260. + 250. * n as f32], 190., 9.).into_iter().for_each(|faces| put(faces.map(|(at, uv)| (turned(at), [(n as f32 + 0.5 + 0.5 * uv[0]) / 4., uv[1]])), SHINES, dark, [0.; 3]));
        }
    }
    // Its lamps, for whoever looks at them from before or behind.
    let sees = dot(ahead, from) / far.max(1.);
    let size = 26. + far * 0.0045;
    for (lamp, faces, much, ink) in [(front, -sees, dark * 1.3, [1., 0.90, 0.72]), (rear, sees, if car.brakes { 1.25 } else { 0.55 * dark }, [1., 0.045, 0.02])] {
        let much = much * (faces * 1.6).clamp(0., 1.);
        if much < 0.02 {
            continue;
        }
        for hand in [-1., 1.] {
            // A little before the lamp, so that the car itself doesn't hide it.
            let at = turned([lamp[0] + 14. * lamp[0].signum(), lamp[1] * hand, lamp[2]]);
            let size = if lamp[0] < 0. { size * 0.8 } else { size };
            let corner = |u: f32, v: f32| (plus(plus(at, camera.right, u * size), camera.up, v * size), [u, v]);
            let [p, q, r, t] = [corner(-1., -1.), corner(1., -1.), corner(1., 1.), corner(-1., 1.)];
            put([p, q, r], GLOWS, much, ink);
            put([p, r, t], GLOWS, much, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn they_drive_on_between_two_words() {
        let mut all = All { drawn: 1000, ..All::default() };
        all.hear(&json!([[9, 102, 0, 0, 20, 0, 0, 1000, 0, 100]]), 1000);
        for n in 1..=10 {
            all.goes_on(1000 + 10 * n);
        }
        let car = all.cars[&9];
        assert!((car.at[0] - 100.).abs() < 1. && car.at[2] == 20. && car.kind == 1 && car.rolls > 0.);
        // A word that is a little off moves it softly.
        all.hear(&json!([[9, 102, 130, 20, 20, 1571, 0, 1000, 1, 100]]), 1100);
        all.goes_on(1110);
        let now = all.cars[&9];
        assert!(now.at[0] < 125. && now.at[1] < 8. && now.brakes && (now.yaw - 1.571 * 0.067).abs() < 0.02, "{now:?}");
        // Hit: it is told once, and it flies.
        let hit = json!([[9, 102, 130, 20, 20, 1571, 0, 0, 1, 100, 3000, 0, 900, 0, 4000, 1000, 1, 40]]);
        assert_eq!((all.hear(&hit, 1120).len(), all.hear(&hit, 1121).len()), (1, 0));
        all.goes_on(1220);
        let now = all.cars[&9];
        assert!(now.at[0] > 300. && now.at[2] > 50. && now.flung.unwrap().roll > 0.3, "{now:?}");
        all.hear(&json!([]), 1200);
        assert!(all.cars.is_empty());
        assert!((toward(3.1, -3.1, 1.) - (TAU - 3.1)).abs() < 1e-3);
    }

    #[test]
    fn every_kind_has_a_shadow_and_lamps() {
        let camera = Camera { at: [0., -900., 200.], ..Camera::USUAL };
        let car = Car { kind: 0, paint: 3, at: [0.; 3], yaw: 1.5708, climbs: 0., speed: 0., brakes: false, there: 1., rolls: 0., said: ([0.; 3], 0.), came: 1., flung: None };
        for kind in 0..5 {
            for paint in 0..INKS.len() {
                let lamps = |dark: f32, brakes: bool| {
                    let mut out = Vec::new();
                    draws(&Car { kind, paint, brakes, ..car }, &camera, 900., dark, &mut out);
                    assert!(out.len() % 3 == 0 && out.iter().all(|corner| corner.0.iter().all(|number| number.is_finite())));
                    (out.iter().filter(|corner| corner.0[6] == GLOWS).count(), out.iter().filter(|corner| corner.0[6] == SHADOW).count())
                };
                // Seen from behind: its rear lamps shine by night, and by day when it brakes.
                assert_eq!([lamps(1., false), lamps(0., false), lamps(0., true)], [(12, 6), (0, 6), (12, 6)], "{kind} {paint}");
                assert!(models::wheels(looks_like(kind, paint).0).is_some());
            }
        }
        let mut out = Vec::new();
        draws(&Car { at: [0., -3000., 0.], ..car }, &camera, 2100., 1., &mut out);
        assert!(out.is_empty());
        // Turned over it lies on its roof, as high as its middle was.
        let over = Car { yaw: 0., flung: Some(Flung { speed: [0.; 3], roll: std::f32::consts::PI, said: 0., rolls: 0., spins: 0., hits: 1 }), ..car };
        let (axes, at) = lies(&over, [80., 70.]);
        assert!((at[2] - 140.).abs() < 0.1 && axes[2][2] < -0.99 && axes[0][0] > 0.99);
        assert!(lies(&Car { yaw: 0., ..car }, [80., 70.]).1[2].abs() < 1e-3);
    }
}
