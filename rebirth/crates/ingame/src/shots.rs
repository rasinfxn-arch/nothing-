//! What heroes and villains shoot, throw and gather, in any colour: beams, things that fly, balls of energy that grow, rings that burst,
//! breath, strikes from the sky, waves over the ground, and what shines around somebody. The server says what, from where to where,
//! in which colour and for how long; every player's game draws the same.
//!
//! It is made of the player's own pictures like everything in `sprites`, on a sheet of its own (`tools/boss_vfx.py`, SHOTS). DCUO's own
//! effects of this sort only end when its server says so, and some not even then.
use crate::shade::Camera;
use crate::sprites::{cell, moved, roll, Bit, Look, Stands, ASHES, GLOW, LIGHT, M, PARTS, SHOTS, SMOKE, THICK};
use crate::{doom, inside, peers};
use std::f32::consts::TAU;
use std::sync::Mutex;

type Vector = [f32; 3];

/// The lower half of the sheet.
const SPARK: u8 = 0;
const FLARE: u8 = 1;
const CURL: u8 = 2;
const BALL: u8 = 3;
const RING: u8 = 4;
const WHIRL: u8 = 5;
const SHIELD: u8 = 6;
const HEAD: u8 = 7;
/// The plain one of the streams.
const PLAIN: u8 = 3;
/// A stream is cut into pieces of so many centimeters: each is as near or far as it is.
const PIECE: f32 = 260.;
const MOST: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Beam,
    /// It flies there, and bursts.
    Bolt,
    /// A ring bursts around the place.
    Nova,
    /// A cone of it, from somebody's mouth or hands.
    Breath,
    /// It gathers, and grows.
    Orb,
    /// Out of the sky, onto the place.
    Fall,
    /// A wall of it runs out over the ground.
    Wave,
    /// It rises around somebody, and goes with them.
    Aura,
    /// A ball around somebody, that goes with them.
    Shield,
    /// A flat fan of heat out of somebody's eyes, with waves that run out through it.
    Heat,
}

const KINDS: [Kind; 10] = [Kind::Beam, Kind::Bolt, Kind::Nova, Kind::Breath, Kind::Orb, Kind::Fall, Kind::Wave, Kind::Aura, Kind::Shield, Kind::Heat];

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    kind: Kind,
    from: Vector,
    to: Vector,
    colour: Vector,
    lasts: f32,
    /// Half as wide as it is, or how far it reaches around; in the game's units like everything here.
    size: f32,
    /// Which stream it is made of: 0 fire, 1 silk, 2 lightning, 3 plain.
    stream: u8,
    /// Whom it goes with: 0 nobody, else a player's number.
    whose: u64,
    /// Where that one stood last.
    stood: Option<Vector>,
    number: u64,
    age: f32,
    seed: f32,
}

struct All {
    shots: Vec<Shot>,
    /// Those that were told of already.
    seen: Vec<u64>,
    first: bool,
    own: u64,
    time: f32,
    dice: u32,
}

static ALL: Mutex<All> = Mutex::new(All { shots: Vec::new(), seen: Vec::new(), first: true, own: 1, time: 0., dice: 11 });

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

fn long(a: Vector) -> f32 {
    a.iter().map(|part| part * part).sum::<f32>().sqrt()
}

fn thing(n: u8) -> [f32; 4] {
    let (x, y) = (f32::from(n % 4) / 4., 0.5 + f32::from(n / 4) / 4.);
    [x + 0.002, y + 0.002, x + 0.248, y + 0.248]
}

/// One word of the server: (number, kind, from, to, colour, seconds, size, stream, whose), in meters.
type Word = (u64, u8, Vector, Vector, Vector, f32, f32, u8, u64);

pub fn told(said: &serde_json::Value) {
    let Ok(words) = serde_json::from_value::<Vec<Word>>(said["shots"].clone()) else { return };
    let Ok(mut all) = ALL.lock() else { return };
    all.own = said["you"].as_u64().unwrap_or(all.own);
    // The first word is about what was before.
    let before = std::mem::replace(&mut all.first, false);
    for (number, kind, from, to, colour, lasts, size, stream, whose) in words {
        if all.seen.contains(&number) {
            continue;
        }
        all.seen.push(number);
        if usize::from(kind) == KINDS.len() {
            // That one is over before its time: it goes out softly.
            all.shots.iter_mut().filter(|shot| shot.number == whose).for_each(|shot| shot.lasts = shot.lasts.min(shot.age + 0.16));
            continue;
        }
        let Some(kind) = KINDS.get(usize::from(kind)).copied().filter(|_| !before) else { continue };
        let seed = roll(&mut all.dice);
        all.shots.push(Shot { kind, from: from.map(|part| part * M), to: to.map(|part| part * M), colour, lasts: lasts.clamp(0.1, 40.), size: size * M, stream: stream.min(3), whose, stood: None, number, age: 0., seed });
        match kind {
            Kind::Wave | Kind::Fall => doom::plays("FALL", 0.5),
            Kind::Nova if size > 6. => doom::plays("BLAST", 0.35),
            _ => {}
        }
    }
    for (many, most) in [(all.shots.len(), MOST), (all.seen.len(), 600)] {
        let much = many.saturating_sub(most);
        if most == MOST { drop(all.shots.drain(..much)) } else { drop(all.seen.drain(..much)) }
    }
}

/// Where a player's hero stands now. None: it isn't here.
pub fn stands(whose: u64, own: u64) -> Option<Vector> {
    if whose == own { inside::place() } else { peers::crew().iter().find(|friend| friend.who == whose && friend.place.is_none()).map(|friend| friend.at) }
}

impl Shot {
    fn share(&self) -> f32 {
        (self.age / self.lasts).clamp(0., 1.)
    }

    /// It comes up at once and goes out softly.
    fn alive(&self) -> f32 {
        (self.age / 0.07).min(1.) * ((self.lasts - self.age) / 0.16).clamp(0., 1.)
    }

    /// Where what flies is now.
    fn now(&self) -> Vector {
        let t = self.share();
        plus(self.from, moved(self.from, self.to), if self.kind == Kind::Fall { t * t } else { t })
    }

    /// Deep, or so much light would only be white.
    fn colour(&self, much: f32) -> [f32; 4] {
        // An aura has the colour its player picked for auras, if there is one.
        let own = if self.kind == Kind::Aura { crate::tint::aura_of(self.whose) } else { None };
        let [r, g, b] = own.unwrap_or(self.colour).map(|part| 0.68 * part.powf(1.35));
        [r, g, b, much]
    }

    /// A picture of the sheet that faces the camera.
    fn faces(&self, n: u8, at: Vector, half: f32, turn: f32, much: f32) -> Look {
        Look { sheet: SHOTS, part: thing(n), at, size: [half; 2], stands: Stands::Faces(turn), colour: self.colour(much), paint: 1., adds: 1., soft: (0.4 * half).clamp(10., 200.) }
    }

    /// And one that lies on the ground.
    fn lies(&self, n: u8, at: Vector, half: f32, turn: f32, much: f32) -> Look {
        // More than that would mean a wall.
        Look { stands: Stands::Lies(turn.rem_euclid(TAU)), ..self.faces(n, plus(at, [0., 0., 1.], 14.), half, 0., much) }
    }

    fn glows(&self, at: Vector, half: f32, much: f32) -> Look {
        Look { sheet: PARTS, part: cell(GLOW), at, size: [half; 2], stands: Stands::Faces(0.), colour: self.colour(much), paint: 0., adds: 1., soft: 0.5 * half }
    }

    /// Light on the ground.
    fn shines(&self, at: Vector, half: f32, much: f32) -> Look {
        Look { stands: Stands::Lies(0.), ..self.glows(plus(at, [0., 0., 1.], 15.), half, much) }
    }

    /// A stream from here to there, that runs that way.
    fn stream(&self, out: &mut Vec<Look>, row: u8, from: Vector, to: Vector, wide: [f32; 2], fast: f32, much: f32, time: f32) {
        let way = moved(from, to);
        let far = long(way).max(1.);
        let many = (far / PIECE).ceil().clamp(1., 26.);
        // How much of the sheet's width is as long as this: a stream is about four times as long as it is wide before it comes again.
        let whole = far / (wide[0].max(wide[1]) * 2. * 4.) * 0.5;
        let begins = (self.seed - time * fast).rem_euclid(1.) * 0.5;
        for n in 0..many as usize {
            let (a, b) = (n as f32 / many, (n + 1) as f32 / many);
            let middle = plus(from, way, (a + b) / 2.);
            let half = way.map(|part| part * 0.5 / many * 1.01);
            let left = (begins + whole * a).rem_euclid(0.5);
            let width = wide[0] + (wide[1] - wide[0]) * (a + b) / 2.;
            let top = f32::from(row) / 8.;
            out.push(Look { sheet: SHOTS, part: [left, top + 0.002, (left + whole / many).min(1.), top + 0.123], at: middle, size: [long(half), width], stands: Stands::Along(half), colour: self.colour(much), paint: 1., adds: 1., soft: (0.5 * width).clamp(8., 120.) });
        }
    }

    fn looks(&self, out: &mut Vec<Look>, time: f32) {
        let (t, alive, size, turn) = (self.share(), self.alive(), self.size, time * 3. + self.seed * TAU);
        let beats = 1. + 0.10 * (time * 47. + self.seed * 20.).sin() + 0.06 * (time * 91.).sin();
        match self.kind {
            Kind::Beam => {
                // It shoots there in a tenth of a second.
                let reaches = plus(self.from, moved(self.from, self.to), (self.age / 0.10).min(1.));
                let wide = size * beats * alive;
                self.stream(out, PLAIN, self.from, reaches, [2.6 * wide, 3.0 * wide], 0.4, 0.34 * alive, time);
                self.stream(out, self.stream, self.from, reaches, [1.35 * wide, 1.7 * wide], 2.6, alive, time);
                self.stream(out, 2, self.from, reaches, [1.9 * wide, 2.3 * wide], 1.4, 0.7 * alive, time + 7.);
                self.stream(out, PLAIN, self.from, reaches, [0.55 * wide, 0.62 * wide], 3., alive, time);
                out.push(self.faces(FLARE, self.from, 3.4 * wide, turn * 0.5, alive));
                out.push(self.faces(BALL, self.from, 1.5 * wide, turn, alive));
                out.push(self.faces(SPARK, reaches, 4.6 * wide * (0.8 + 0.4 * (time * 31.).sin().abs()), turn * 5., alive));
                out.push(self.glows(reaches, 6.5 * wide, 0.5 * alive));
                out.push(self.shines(reaches, 5. * size + 200., 0.5 * alive));
            }
            Kind::Bolt | Kind::Fall => {
                let (at, way) = (self.now(), moved(self.from, self.to));
                let far = long(way).max(1.);
                let tail = plus(at, way, -((if self.kind == Kind::Fall { 16. } else { 9. }) * size).min(t * far) / far);
                self.stream(out, self.stream, tail, at, [0.2 * size, 1.25 * size], 3., 0.95, time);
                self.stream(out, PLAIN, tail, at, [0.1 * size, 0.6 * size], 2., 0.8, time);
                // The head looks the way it flies.
                let half = way.map(|part| part / far * 1.9 * size);
                out.push(Look { sheet: SHOTS, part: thing(HEAD), at: plus(at, half, -0.1), size: [1.9 * size, 1.9 * size], stands: Stands::Along(half), colour: self.colour(1.), paint: 1., adds: 1., soft: 20. });
                out.push(self.faces(BALL, at, 1.15 * size * beats, turn * 2., 1.));
                out.push(self.glows(at, 4.2 * size, 0.55));
                if self.kind == Kind::Fall {
                    // Where it will come down.
                    out.push(self.lies(RING, self.to, 3.2 * size * (1.5 - 0.5 * t), turn * 0.3, 0.35 + 0.65 * t));
                    out.push(self.lies(WHIRL, self.to, 2.4 * size, turn, 0.6 * t));
                }
            }
            Kind::Nova => {
                let (wide, fades) = (size * (0.2 + 0.95 * t.powf(0.45)), (1. - t).powf(1.3));
                out.push(self.lies(RING, self.to, 1.24 * wide, turn * 0.4, fades));
                out.push(self.lies(WHIRL, self.to, 0.95 * wide, -turn * 1.5, 0.8 * fades));
                out.push(self.shines(self.to, 1.3 * size, 0.38 * fades));
                let up = plus(self.to, [0., 0., 1.], 0.18 * size + 60.);
                // However far it reaches, its middle doesn't fill the picture.
                let heart = size.min(9. * M);
                out.push(self.faces(SPARK, up, (0.5 + 0.9 * t) * 0.6 * heart, self.seed * 6., 0.9 * (1. - 1.7 * t).max(0.)));
                out.push(self.faces(RING, up, 0.8 * wide, turn, 0.55 * fades));
                out.push(self.faces(FLARE, up, 1.1 * heart, 0., 0.8 * (1. - 2.2 * t).max(0.)));
            }
            Kind::Breath => {
                let way = moved(self.from, self.to);
                let far = long(way).max(1.);
                let (ahead, aside) = (way.map(|part| part / far), [-way[1] / far, way[0] / far, 0.]);
                let reaches = (self.age / 0.18).min(1.) * far;
                for (n, off) in [0., 0.55, -0.55, 0.28, -0.28].into_iter().enumerate() {
                    let wave = 0.10 * (time * 9. + n as f32 * 2.1).sin();
                    let to = plus(plus(self.from, ahead, reaches * (1. - 0.12 * f32::from(off != 0.))), aside, (off + wave) * size * reaches / far);
                    self.stream(out, if n < 3 { self.stream } else { 2 }, self.from, to, [0.06 * size, 0.42 * size], 2.2 + 0.3 * n as f32, alive * if n < 3 { 0.30 } else { 0.20 }, time + n as f32 * 3.);
                }
                out.push(self.faces(BALL, self.from, 0.13 * size * beats, turn, 0.55 * alive));
                out.push(self.faces(FLARE, self.from, 0.34 * size, 0., 0.6 * alive));
                out.push(self.shines(plus(self.from, ahead, 0.6 * reaches), 1.2 * size, 0.45 * alive));
            }
            Kind::Heat => {
                let way = moved(self.from, self.to);
                let far = long(way).max(1.);
                let ahead = way.map(|part| part / far);
                let flat = ahead[0].hypot(ahead[1]).max(0.01);
                let aside = [-ahead[1] / flat, ahead[0] / flat, 0.];
                let reaches = (self.age / 0.28).min(1.) * far;
                let stands = |begins: f32| Stands::Sheet(ahead, aside, begins);
                // Half as wide as it is so far out; narrow at the eyes.
                let wide = |at: f32| size * (0.035 + 0.965 * at / far);
                let place = |at: f32, up: f32| plus(plus(self.from, ahead, at), [0., 0., 1.], up);
                // The sheet itself, thin and still, out of pieces that widen.
                let many = 18;
                for n in 0..many {
                    let (a, b) = (n as f32 / many as f32 * far, (n + 1) as f32 / many as f32 * far);
                    if a > reaches {
                        break;
                    }
                    let (middle, fades) = ((a + b) / 2., 1. - 0.55 * a / far);
                    for (row, fast, much) in [(1u8, 1.1, 0.34), (0, 1.7, 0.26)] {
                        let left = (a / far * 0.9 - time * fast * 0.5 + self.seed).rem_euclid(0.5);
                        let top = f32::from(row) / 8.;
                        out.push(Look { sheet: SHOTS, part: [left, top + 0.002, left + 0.05, top + 0.123], at: place(middle, 0.), size: [(b - a) * 0.5, wide(b) * if row == 1 { 1. } else { 0.8 }], stands: stands(wide(a) / wide(b)), colour: self.colour(much * alive * fades), paint: 1., adds: 1., soft: 25. });
                    }
                }
                // Wave after wave runs out through it, a hand higher than the rest, and gets wider as it goes.
                let apart = 2.6 * M;
                let run = (time * 15. * M).rem_euclid(apart);
                for n in 0..(far / apart).ceil() as usize {
                    let at = run + n as f32 * apart;
                    if at > reaches {
                        break;
                    }
                    let fades = (1. - 0.6 * at / far) * (at / (1.2 * M)).min(1.);
                    out.push(Look { sheet: PARTS, part: cell(GLOW), at: place(at, 9.), size: [0.62 * M, 1.12 * wide(at)], stands: stands(0.9), colour: self.colour(0.70 * alive * fades), paint: 0., adds: 1., soft: 25. });
                    out.push(Look { sheet: PARTS, part: cell(GLOW), at: place(at + 14., 14.), size: [0.20 * M, 0.95 * wide(at)], stands: stands(0.95), colour: self.colour(0.62 * alive * fades), paint: 1., adds: 1., soft: 20. });
                }
                out.push(self.faces(FLARE, self.from, 0.5 * M * beats, 0., 0.9 * alive));
                out.push(self.glows(self.from, 0.5 * M, 0.8 * alive));
                out.push(self.shines(plus([self.from[0], self.from[1], self.to[2] - 25.], [ahead[0], ahead[1], 0.], 0.6 * reaches), 1.1 * size, 0.42 * alive));
            }
            Kind::Orb => {
                let half = size * (0.25 + 0.75 * t.powf(0.7)) * beats;
                out.push(self.faces(BALL, self.from, half, turn, alive));
                out.push(self.faces(SHIELD, self.from, 1.12 * half, 0., 0.7 * alive));
                for n in 0..3 {
                    out.push(self.faces(CURL, self.from, (1.35 + 0.28 * n as f32) * half, turn * (1.6 + 0.7 * n as f32) * if n == 1 { -1. } else { 1. } + n as f32 * 2., 0.9 * alive));
                }
                out.push(self.faces(FLARE, self.from, 2.6 * half, 0., 0.8 * alive));
                out.push(self.glows(self.from, 3.6 * half, 0.55 * alive));
                out.push(self.lies(WHIRL, self.to, 2.4 * size, turn, 0.8 * alive));
                out.push(self.shines(self.to, 3. * size, 0.55 * alive));
            }
            Kind::Wave => {
                let (wide, fades) = (size * t.powf(0.7), (1. - t).powf(0.7));
                out.push(self.lies(RING, self.to, 1.24 * wide, turn * 0.2, fades));
                out.push(self.lies(RING, self.to, 0.95 * wide, -turn * 0.2, 0.5 * fades));
                out.push(self.shines(self.to, 1.1 * wide, 0.26 * fades));
                // A wall of it, standing: pieces of a stream around the place.
                let many = 24;
                for n in 0..many {
                    let [a, b] = [n, n + 1].map(|n| {
                        let (s, c) = (n as f32 * TAU / many as f32).sin_cos();
                        plus(self.to, [c * wide, s * wide, 0.10 * size.min(20. * M) * fades + 20.], 1.)
                    });
                    let half = moved(a, b).map(|part| part * 0.5);
                    // One piece goes on where the other ends.
                    let left = (n as f32 * 0.10 + time * 0.25 + self.seed).rem_euclid(0.5);
                    let top = f32::from(self.stream) / 8.;
                    let high = 0.13 * size.min(20. * M);
                    out.push(Look { sheet: SHOTS, part: [left, top + 0.002, left + 0.10, top + 0.123], at: plus(plus(a, half, 1.), [0., 0., 1.], 0.5 * high), size: [long(half), high], stands: Stands::Fence(half), colour: self.colour(0.7 * fades), paint: 1., adds: 1., soft: 40. });
                }
            }
            Kind::Aura => {
                let feet = self.to;
                out.push(self.lies(WHIRL, feet, size, turn * 1.2, 0.75 * alive));
                out.push(self.lies(RING, feet, 0.8 * size, 0., 0.6 * alive));
                out.push(self.shines(feet, 1.5 * size, 0.5 * alive));
                for n in 0..3 {
                    // Curls that wind up around it.
                    let up = (time * 0.8 + n as f32 / 3. + self.seed).fract();
                    let look = self.faces(CURL, plus(feet, [0., 0., 1.], 20. + 190. * up), 0.62 * size * (1. - 0.3 * up), turn * (2. + n as f32), alive * (up * 5.).min(1.) * (1. - up));
                    out.push(look);
                }
            }
            Kind::Shield => {
                let middle = plus(self.to, [0., 0., 1.], 100.);
                let half = size * (0.6 + 0.4 * (self.age * 6.).min(1.)) * (1. + 0.02 * (time * 5.).sin());
                out.push(self.faces(SHIELD, middle, half, 0.15 * turn, 0.62 * alive));
                out.push(self.faces(CURL, middle, 1.02 * half, turn, 0.55 * alive));
                out.push(self.faces(CURL, middle, 1.02 * half, -turn * 0.7 + 2., 0.45 * alive));
                out.push(self.lies(RING, self.to, 1.1 * half, turn * 0.3, 0.5 * alive));
            }
        }
    }

    /// What comes off it while it lasts.
    fn sheds(&self, bits: &mut Vec<Bit>, dice: &mut u32, seconds: f32) {
        let blank = Bit {
            thing: LIGHT, burst: false, crack: None, at: self.now(), speed: [0.; 3], pulls: 0., slows: 1.2, age: 0., lasts: 0.5, size: [14., 3.], roll: 0., turns: 0., colour: self.colour(0.95), paint: 1., adds: 1., lies: false, ground: f32::MIN,
        };
        let mut wild = |much: f32| -> Vector { std::array::from_fn(|_| (roll(dice) - 0.5) * 2. * much) };
        let many = |each: f32, by_chance: f32| (each * seconds + by_chance) as usize;
        let chance = wild(0.5)[0] + 0.5;
        match self.kind {
            Kind::Beam if self.age > 0.1 => {
                for _ in 0..many(75., chance) {
                    let speed = plus(wild(700.), [0., 0., 1.], 260.);
                    bits.push(Bit { at: self.to, speed, pulls: 900., lasts: 0.45, size: [0.30 * self.size + 5., 2.], ..blank });
                }
            }
            Kind::Bolt | Kind::Fall => {
                for _ in 0..many(if self.kind == Kind::Fall { 110. } else { 60. }, chance) {
                    bits.push(Bit { at: plus(blank.at, wild(0.5 * self.size), 1.), speed: wild(110.), lasts: 0.45, size: [0.42 * self.size, 4.], ..blank });
                }
                if self.stream == 0 {
                    for _ in 0..many(24., chance) {
                        bits.push(Bit { thing: SMOKE, speed: wild(60.), lasts: 1.1, size: [0.5 * self.size, 1.7 * self.size], colour: [0.06, 0.05, 0.05, 0.5], paint: 0., adds: 0., ..blank });
                    }
                }
            }
            Kind::Breath => {
                let way = moved(self.from, self.to);
                let far = long(way).max(1.);
                for _ in 0..many(70., chance) {
                    let off = wild(0.45 * self.size / far);
                    let speed: Vector = std::array::from_fn(|n| (way[n] / far + off[n] * if n == 2 { 0.4 } else { 1. }) * far * 2.1);
                    let light = wild(1.)[0] > 0.1;
                    bits.push(Bit { thing: if light { ASHES } else { THICK }, at: self.from, speed, slows: 0.5, lasts: 0.55, size: [0.05 * self.size, 0.42 * self.size], roll: wild(3.)[0], colour: self.colour(if light { 0.42 } else { 0.24 }), ..blank });
                }
            }
            Kind::Heat => {
                // Embers that fly along with the waves.
                let way = moved(self.from, self.to);
                let far = long(way).max(1.);
                let ahead = way.map(|part| part / far);
                for _ in 0..many(60., chance) {
                    let off = wild(1.);
                    let at = far * (0.15 + 0.75 * off[0].abs());
                    let side = 0.8 * self.size * at / far * off[1];
                    let place = plus(plus(self.from, ahead, at), [-ahead[1], ahead[0], 0.], side);
                    bits.push(Bit { at: place, speed: plus(ahead.map(|part| part * 900.), [0., 0., 1.], 60. + 90. * off[2]), slows: 1.5, lasts: 0.5, size: [12., 2.], ..blank });
                }
            }
            Kind::Orb => {
                for _ in 0..many(70., chance) {
                    // From all around, into it.
                    let off = wild(4.2 * self.size);
                    bits.push(Bit { at: plus(self.from, off, 1.), speed: off.map(|part| -part * 1.9), slows: 0., lasts: 0.5, size: [0.05 * self.size + 9., 3.], ..blank });
                }
            }
            Kind::Aura => {
                for _ in 0..many(34., chance) {
                    let off = wild(0.75 * self.size);
                    bits.push(Bit { at: [self.to[0] + off[0], self.to[1] + off[1], self.to[2] + 10.], speed: [0., 0., 190. + off[2].abs()], slows: 0.2, lasts: 0.9, size: [11., 2.], ..blank });
                }
            }
            Kind::Wave => {
                let wide = self.size * self.share().powf(0.7);
                for _ in 0..many(90., chance) {
                    let (s, c) = (wild(3.2)[0]).sin_cos();
                    let dust = wild(1.)[0] > 0.2;
                    bits.push(Bit { thing: if dust { THICK } else { LIGHT }, at: [self.to[0] + c * wide, self.to[1] + s * wide, self.to[2] + 40.], speed: [c * 500., s * 500., 160.], slows: 2., lasts: if dust { 1.4 } else { 0.6 }, size: if dust { [90., 330.] } else { [30., 4.] },
                        colour: if dust { [0.16 + 0.2 * self.colour[0], 0.15 + 0.2 * self.colour[1], 0.14 + 0.2 * self.colour[2], 0.42] } else { self.colour(0.95) }, paint: if dust { 0. } else { 1. }, adds: if dust { 0. } else { 1. }, ..blank });
                }
            }
            _ => {}
        }
    }

    /// Where it bursts. (A burst of its own comes with it: how far that reaches.)
    fn ends(&self, bits: &mut Vec<Bit>, dice: &mut u32) -> Option<Shot> {
        if !matches!(self.kind, Kind::Bolt | Kind::Fall) {
            return None;
        }
        let large = if self.kind == Kind::Fall { 5.5 } else { 3.6 };
        for _ in 0..if self.kind == Kind::Fall { 46 } else { 26 } {
            let speed: Vector = std::array::from_fn(|n| (roll(dice) - if n == 2 { 0.2 } else { 0.5 }) * 1500. * (0.5 + self.size / 120.).min(2.2));
            bits.push(Bit { thing: LIGHT, burst: false, crack: None, at: self.to, speed, pulls: 1100., slows: 1.6, age: 0., lasts: 0.5 + 0.5 * roll(dice), size: [0.35 * self.size + 8., 3.], roll: 0., turns: 0., colour: self.colour(1.), paint: 1., adds: 1., lies: false, ground: self.to[2] - 90. });
        }
        Some(Shot { kind: Kind::Nova, from: self.to, lasts: 0.65, size: large * self.size, age: 0., ..*self })
    }
}

/// Called once a picture: everything goes on, and what comes off it goes to all the other bits that fly about.
pub fn step(seconds: f32, bits: &mut Vec<Bit>) {
    let Ok(mut all) = ALL.lock() else { return };
    let All { shots, own, time, dice, .. } = &mut *all;
    *time = (*time + seconds) % 4096.;
    let mut more = Vec::new();
    for shot in shots.iter_mut() {
        shot.age += seconds;
        if shot.whose != 0 {
            if let Some(at) = stands(shot.whose, *own) {
                // Everything stays as far from the hero as it was; the far end of a beam stays on whom it burns.
                let by = moved(shot.stood.replace(at).unwrap_or(at), at);
                shot.from = plus(shot.from, by, 1.);
                match shot.kind {
                    Kind::Aura | Kind::Shield | Kind::Orb => shot.to = at,
                    Kind::Breath | Kind::Heat => shot.to = plus(shot.to, by, 1.),
                    _ => {}
                }
            }
        }
        shot.sheds(bits, dice, seconds);
        if shot.age >= shot.lasts {
            more.extend(shot.ends(bits, dice));
        }
    }
    shots.retain(|shot| shot.age < shot.lasts);
    shots.extend(more);
}

pub fn any() -> bool {
    ALL.lock().is_ok_and(|all| !all.shots.is_empty())
}

pub fn list(camera: &Camera, out: &mut Vec<crate::sprites::Flat>) {
    let Ok(all) = ALL.lock() else { return };
    let mut looks = Vec::new();
    all.shots.iter().for_each(|shot| shot.looks(&mut looks, all.time));
    out.extend(looks.iter().filter_map(|look| look.flat(camera)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// There is one list of them: one test after the other.
    static TURN: Mutex<()> = Mutex::new(());

    #[test]
    fn everything_that_is_shot_is_seen_and_goes() {
        let _turn = TURN.lock().unwrap_or_else(|broken| broken.into_inner());
        let camera = Camera { at: [0., 0., 170.], ..Camera::USUAL };
        told(&json!({"shots": [], "you": 1}));
        for kind in 0..KINDS.len() {
            let word = json!([100 + kind, kind, [0., 8., 1.2], [2., 16., 0.], [0.4, 0.2, 1.], 0.8, 1.0, 1, 0]);
            told(&json!({"shots": [word]}));
            // Said again, it is still only one.
            told(&json!({"shots": [word]}));
            assert_eq!(ALL.lock().unwrap().shots.len(), 1, "{kind}");
            let mut bits = Vec::new();
            (0..18).for_each(|_| step(1. / 60., &mut bits));
            let mut flats = Vec::new();
            list(&camera, &mut flats);
            assert!(flats.len() >= 3 && flats.iter().all(|flat| flat.corners.iter().all(|corner| corner.0.iter().all(|part| part.is_finite()))), "{:?} {}", KINDS[kind], flats.len());
            (0..200).for_each(|_| step(1. / 60., &mut bits));
            assert!(!any(), "{:?} goes on", KINDS[kind]);
        }
    }

    #[test]
    fn one_that_is_stopped_goes_out() {
        let _turn = TURN.lock().unwrap_or_else(|broken| broken.into_inner());
        let mut bits = Vec::new();
        told(&json!({"shots": []}));
        told(&json!({"shots": [[901, 4, [0., 8., 3.], [0., 8., 0.], [1., 0.2, 0.1], 9.0, 1.5, 0, 0]]}));
        step(0.5, &mut bits);
        let there = || ALL.lock().unwrap().shots.iter().any(|shot| shot.number == 901);
        assert!(there());
        told(&json!({"shots": [[902, KINDS.len(), [0., 0., 0.], [0., 0., 0.], [0., 0., 0.], 0., 0., 0, 901]]}));
        (0..15).for_each(|_| step(1. / 60., &mut bits));
        assert!(!there());
    }

    #[test]
    fn a_stream_never_leaves_its_row() {
        let shot = Shot { kind: Kind::Beam, from: [0., 800., 120.], to: [300., 4000., 120.], colour: [1.; 3], lasts: 1., size: 40., stream: 2, whose: 0, stood: None, number: 1, age: 0.3, seed: 0.4 };
        let mut looks = Vec::new();
        for time in 0..90 {
            shot.looks(&mut looks, time as f32 * 0.037);
        }
        assert!(looks.iter().filter(|look| matches!(look.stands, Stands::Along(_))).all(|look| look.part[0] >= 0. && look.part[2] <= 1. && look.part[2] > look.part[0] && look.part[3] - look.part[1] < 0.125));
    }
}
