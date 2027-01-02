//! Water in the streets while it rains: everybody who walks through it makes waves, and every drop a ring. Where feet and wheels are is found here;
//! the waves themselves are worked out on the graphics card (`ps_waves`), on a square of 20 m that goes along with the hero and stays where it is in
//! the world. The same list says who stands in the rain, for the water that runs down on them (`soaked` in the shader).
use crate::inside::{read, PHYSICS, PLACE, SPEED, YAW};
use crate::things;
use crate::shade::Camera;
use std::collections::HashMap;
use std::sync::Mutex;

type Vector = [f32; 3];

/// So many dots has the square, and so large is one of them (in the game's units, which are centimeters).
pub const SIDE: u32 = 512;
const DOT: f32 = 4.;
const WIDE: f32 = SIDE as f32 * DOT;
/// So many of them the shaders know.
pub const BODIES: usize = 12;
pub const STIRS: usize = 12;
/// Whoever is farther away than that is no more than a few dots of the picture.
const NEAR: f32 = 5000.;
/// How often the game's things are gone through for people, in seconds.
const LOOKS: f32 = 0.9;
const WALKS: u8 = 1;
const FLIES: u8 = 4;
const NOBODY: [f32; 4] = [0., 0., 1e9, 1000.];

/// What the graphics card needs for one picture.
#[derive(Clone, Debug)]
pub struct Shown {
    /// The middle of the square, as seen from the camera.
    pub middle: [f32; 2],
    /// How many dots it went on since the last picture.
    pub gone: [f32; 2],
    /// How many steps the water does now.
    pub steps: u32,
    /// Feet and wheels in it: where (0 to 1), one over how large they are, and how hard they push.
    pub stirs: Vec<[f32; 4]>,
    pub bodies: [[f32; 4]; BODIES],
}

#[derive(Clone, Debug)]
struct Body {
    thing: (usize, usize),
    at: Vector,
    yaw: f32,
    fast: f32,
    /// How far into a step it is, and whether it fell until now.
    gait: f32,
    fell: bool,
}

#[derive(Default)]
struct All {
    bodies: Vec<Body>,
    /// Classes of things: whether those are people.
    people: HashMap<usize, bool>,
    looked: f32,
    /// What pushed the water since the last picture: where, how large, how hard.
    pushes: Vec<(Vector, f32, f32)>,
    middle: Option<[i64; 2]>,
    carry: f32,
}

static ALL: Mutex<Option<All>> = Mutex::new(None);

fn flat(a: Vector, b: Vector) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl All {
    /// Whom to look at from now on: the nearest people.
    unsafe fn looks(&mut self, own: usize, at: Vector) {
        let mut found: Vec<(f32, (usize, usize))> = Vec::new();
        for (number, object) in things::numbered() {
            let class = things::class(object);
            let counts = class != 0 && *self.people.entry(class).or_insert_with(|| {
                let name = things::text(class).to_uppercase();
                name.starts_with("DCCHARACTER") || name.contains("PAWN")
            });
            if !counts || object == own {
                continue;
            }
            let place: Vector = read(object, PLACE);
            let far = flat(place, at);
            if far < NEAR && (place[2] - at[2]).abs() < 3000. && !things::text(object).starts_with("Default__") {
                found.push((far, (number, object)));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let was = std::mem::take(&mut self.bodies);
        // The hero itself comes first, and is no thing with a number that could be gone.
        for thing in std::iter::once((usize::MAX, own)).chain(found.into_iter().map(|one| one.1)).take(BODIES) {
            self.bodies.push(was.iter().find(|one| one.thing == thing).cloned().unwrap_or_else(|| Body { thing, at: read(thing.1, PLACE), yaw: 0., fast: 0., gait: 0., fell: false }));
        }
    }

    unsafe fn goes_on(&mut self, seconds: f32) {
        let Self { bodies, pushes, .. } = self;
        bodies.retain(|one| one.thing.0 == usize::MAX || things::is_there(one.thing));
        for one in bodies.iter_mut() {
            let (at, speed, physics): (Vector, Vector, u8) = (read(one.thing.1, PLACE), read(one.thing.1, SPEED), read(one.thing.1, PHYSICS));
            one.yaw = (read::<i32>(one.thing.1, YAW) & 0xffff) as f32 / 65536. * std::f32::consts::TAU;
            one.steps(at, speed, physics, seconds, pushes);
        }
        let many = pushes.len();
        pushes.drain(..many.saturating_sub(64));
    }
}

impl Body {
    /// Where its feet come down while it goes from where it was to there.
    fn steps(&mut self, at: Vector, speed: Vector, physics: u8, seconds: f32, pushes: &mut Vec<(Vector, f32, f32)>) {
        let went = flat(at, self.at);
        let (before, was) = (self.at, self.fast);
        self.at = at;
        // Whoever was taken somewhere else didn't walk there.
        if went > 400. || seconds <= 0. {
            return;
        }
        self.fast = was + (went / seconds - was) * (seconds * 9.).min(1.);
        let rises = ((at[2] - before[2]) / seconds).abs().max(speed[2].abs() * 0.5);
        // A friend's body is moved by hand, as if it flew (`follow`).
        let stands = physics == WALKS || physics == FLIES && self.thing.0 != usize::MAX && rises < 40. && self.fast < 1400.;
        if !stands {
            self.fell |= physics == 2;
            return;
        }
        if std::mem::take(&mut self.fell) {
            // It comes down with both feet.
            pushes.push((at, 30., -2.2));
        }
        if self.fast < 25. {
            return;
        }
        let way = [(at[0] - before[0]) / went.max(0.01), (at[1] - before[1]) / went.max(0.01)];
        let stride = 62. + 0.16 * self.fast.min(900.);
        let gait = self.gait + went / stride;
        if gait.floor() > self.gait.floor() {
            let side = if gait.floor() as i64 % 2 == 0 { 13. } else { -13. };
            let foot = [at[0] + way[0] * 18. - way[1] * side, at[1] + way[1] * 18. + way[0] * side, at[2]];
            pushes.push((foot, 10. + 5. * (self.fast / 700.).min(1.), -(0.55 + self.fast / 500.).min(1.9)));
        }
        self.gait = gait % 1024.;
        // And the legs push some of it along.
        pushes.push(([at[0] + way[0] * 14., at[1] + way[1] * 14., at[2]], 16., 0.05 * (self.fast / 400.).min(2.)));
    }
}

/// Once a picture, after everybody moved. `own`: the hero's body.
pub unsafe fn tick(own: usize, seconds: f32) {
    let Ok(mut all) = ALL.lock() else { return };
    let all = all.get_or_insert_with(All::default);
    all.looked += seconds;
    if all.looked > LOOKS || all.bodies.first().is_none_or(|one| one.thing.1 != own) {
        all.looked = 0.;
        all.looks(own, read(own, PLACE));
    }
    all.goes_on(seconds);
    // What splashes up from under their feet.
    let wet = crate::weather::now();
    if wet.wet * wet.outside > 0.35 && !crate::solid::in_room() {
        let hero: Vector = read(own, PLACE);
        for (at, large, hard) in all.pushes.iter().filter(|one| one.2 < -0.9 && flat(one.0, hero) < 1800.) {
            crate::sprites::splashes(*at, *large * 1.6, -hard * wet.wet);
        }
    }
}

/// What the graphics card needs now. `wheels`: where wheels roll, and how fast. `seconds`: since the last picture.
pub fn shown(camera: &Camera, hero: Option<Vector>, wheels: &[(Vector, f32)], wet: bool, seconds: f32) -> Option<Shown> {
    ALL.lock().ok()?.as_mut().map(|all| all.shown(camera, hero, wheels, wet, seconds))
}

impl All {
    fn shown(&mut self, camera: &Camera, hero: Option<Vector>, wheels: &[(Vector, f32)], wet: bool, seconds: f32) -> Shown {
        let mut bodies = [NOBODY; BODIES];
        for (to, one) in bodies.iter_mut().zip(&self.bodies) {
            *to = [one.at[0] - camera.at[0], one.at[1] - camera.at[1], one.at[2] - camera.at[2], one.yaw];
        }
        let around = hero.unwrap_or(camera.at);
        let now = [(around[0] / DOT).floor() as i64, (around[1] / DOT).floor() as i64];
        let was = self.middle.replace(now).unwrap_or(now);
        let gone = [(now[0] - was[0]).clamp(-4096, 4096) as f32, (now[1] - was[1]).clamp(-4096, 4096) as f32];
        let middle = [now[0] as f32 * DOT, now[1] as f32 * DOT];
        self.carry = (self.carry + seconds * 60.).min(3.);
        let steps = self.carry as u32;
        self.carry -= steps as f32;
        if !wet || steps == 0 {
            if !wet {
                self.pushes.clear();
            }
            return Shown { middle: [middle[0] - camera.at[0], middle[1] - camera.at[1]], gone, steps: if wet { steps } else { 0 }, stirs: Vec::new(), bodies };
        }
        let rolls = wheels.iter().filter(|one| one.1 > 60.).map(|(at, fast)| (*at, 17., -(0.12 + fast / 2600.).min(0.9)));
        let mut pushes: Vec<(Vector, f32, f32)> = std::mem::take(&mut self.pushes).into_iter().chain(rolls).filter(|one| (one.0[0] - middle[0]).abs() < WIDE / 2. && (one.0[1] - middle[1]).abs() < WIDE / 2. && (one.0[2] - around[2]).abs() < 400.).collect();
        // The hardest ones, if there are too many.
        pushes.sort_by(|a, b| (b.2.abs() * b.1).total_cmp(&(a.2.abs() * a.1)));
        let stirs = pushes.into_iter().take(STIRS).map(|(at, large, hard)| [(at[0] - middle[0]) / WIDE + 0.5, (at[1] - middle[1]) / WIDE + 0.5, (WIDE / large).powi(2), hard]).collect();
        Shown { middle: [middle[0] - camera.at[0], middle[1] - camera.at[1]], gone, steps, stirs, bodies }
    }
}

/// One over how large the square is.
pub const SHARE: f32 = 1. / WIDE;

#[cfg(test)]
mod tests {
    use super::*;

    fn body() -> Body {
        Body { thing: (usize::MAX, 1), at: [0.; 3], yaw: 0., fast: 0., gait: 0., fell: false }
    }

    #[test]
    fn whoever_walks_sets_one_foot_before_the_other() {
        let (mut one, mut pushes) = (body(), Vec::new());
        for n in 1..=120 {
            one.steps([n as f32 * 5., 0., 0.], [300., 0., 0.], WALKS, 1. / 60., &mut pushes);
        }
        // Two seconds at 3 m a second: about six steps, left and right in turn.
        let feet: Vec<&(Vector, f32, f32)> = pushes.iter().filter(|one| one.2 < -0.5).collect();
        assert!((4..=7).contains(&feet.len()), "{}", feet.len());
        assert!(feet.windows(2).all(|two| two[0].0[1] * two[1].0[1] < 0. && two[1].0[0] > two[0].0[0]));
        // Who flies over it doesn't touch it, and who was brought somewhere else didn't walk.
        pushes.clear();
        (0..60).for_each(|n| one.steps([600. + n as f32 * 5., 0., 300.], [300., 0., 0.], FLIES, 1. / 60., &mut pushes));
        one.steps([9000., 0., 0.], [0.; 3], WALKS, 1. / 60., &mut pushes);
        assert!(pushes.is_empty(), "{pushes:?}");
        // A jump ends with a splash.
        one.steps([9000., 0., 50.], [0., 0., -300.], 2, 1. / 60., &mut pushes);
        one.steps([9000., 0., 0.], [0.; 3], WALKS, 1. / 60., &mut pushes);
        assert!(pushes[0].2 < -2., "{pushes:?}");
    }

    #[test]
    fn the_water_stays_where_it_is_in_the_world() {
        let (mut all, mut camera) = (All::default(), Camera::USUAL);
        let mut place = [0f32; 2];
        for n in 0..50 {
            let hero = [n as f32 * 7.3, n as f32 * -3.1, 0.];
            camera.at = [hero[0] - 300., hero[1], 170.];
            all.pushes.push(([20., 30., 0.], 10., -1.));
            let now = all.shown(&camera, Some(hero), &[], true, 1. / 60.);
            assert_eq!((now.steps, now.stirs.len()), (1, 1));
            // The same place of the world is always the same dot, once the square has gone on.
            let dot = [now.stirs[0][0] * SIDE as f32, now.stirs[0][1] * SIDE as f32];
            if n > 0 {
                assert!((place[0] - now.gone[0] - dot[0]).abs() < 0.01 && (place[1] - now.gone[1] - dot[1]).abs() < 0.01, "{place:?} {dot:?} {:?}", now.gone);
            }
            place = dot;
        }
        // Dry it rests.
        assert_eq!(all.shown(&camera, None, &[([0.; 3], 900.)], false, 1. / 60.).steps, 0);
    }
}
