//! Lanterns Light: eight moves of a Lantern, each a solid thing made of light (`constructs`): fists, a hammer, a gun, chains, a prison, the
//! battery, three jets and a whole train. Part of `energy`: the server's words, the other players, the arms, the colour and the bits of
//! light are the same there; only what is made, where it goes and what comes of it is here.
use super::*;
use crate::constructs::{self, Shape};
use crate::sprites::Corner;

/// The colour as long as nobody picks one: the green of willpower, and a deeper one.
pub const OWN: [Vector; 2] = [[0.05, 1.0, 0.26], [0.0, 0.62, 0.34]];
const UP: Vector = [0., 0., 1.];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Light {
    /// Which blow of the combo.
    Fist(u8),
    Hammer(u8),
    Gun,
    Chain,
    Cage,
    Oath,
    Jets,
    Train,
}

pub fn named(name: &str) -> Option<Light> {
    Some(match name {
        "fist" => Light::Fist(0),
        "fist 2" => Light::Fist(1),
        "fist 3" => Light::Fist(2),
        "hammer" => Light::Hammer(0),
        "hammer 2" => Light::Hammer(1),
        "gatling" => Light::Gun,
        "chain" => Light::Chain,
        "cage" => Light::Cage,
        "oath" => Light::Oath,
        "jets" => Light::Jets,
        "train" => Light::Train,
        _ => return None,
    })
}

/// Where the arms are about then, for whom the game doesn't say it (`guessed`): how far the right one and the left one are turned aside,
/// and how far up.
pub fn arms(light: Light, age: f32, first: f32) -> [[f32; 2]; 2] {
    let over = smooth((age - first + 0.16) / 0.16);
    match light {
        Light::Hammer(_) => [[0.25, 1.3 - 1.7 * over], [-0.25, 1.3 - 1.7 * over]],
        Light::Fist(1) => [[0.9, -0.9], [-0.05, 0.05]],
        Light::Fist(2) | Light::Train | Light::Cage => [[0.2, 1.2 - 1.2 * over], [-0.9, -0.8]],
        Light::Oath => [[0.15, 0.1], [-0.6, -0.9]],
        _ => [[0.05, 0.08], [-0.7, -1.0]],
    }
}

/// How it moves. Times are counted from when it begins to appear.
#[derive(Clone, Copy, PartialEq)]
enum Goes {
    /// From there to there, faster and faster, and it stays where it gets.
    Flies { from: Vector, to: Vector, starts: f32, ends: f32, up: Vector },
    /// Around the hands, from so far up behind the head down onto the ground at that time.
    Swings { lands: f32, aside: f32 },
    /// In the hand.
    Held,
    /// It stands there; it comes down from so high.
    Stands { at: Vector, drops: f32, turned: f32 },
    /// Around the hero: which one of how many.
    Around { place: f32 },
    /// On and on, that way.
    Runs { from: Vector, way: Vector, fast: f32 },
    /// From there over that place and away; how far it leans.
    Dives { from: Vector, over: Vector, to: Vector, takes: f32, leans: f32 },
}

pub struct Built {
    shape: Shape,
    goes: Goes,
    waits: f32,
    age: f32,
    lasts: f32,
    /// How long it takes to appear.
    forms: f32,
    size: f32,
    /// How fast it turns around itself: the barrels along their way, wheels around their axle.
    spins: f32,
    deep: bool,
    bright: f32,
    /// Light runs to it from the ring.
    tied: bool,
    /// At its end it breaks to pieces; otherwise it only goes out.
    breaks: bool,
}

const BLANK_BUILT: Built = Built { shape: Shape::Fist, goes: Goes::Held, waits: 0., age: 0., lasts: 1., forms: 0.16, size: 1., spins: 0., deep: false, bright: 1., tied: false, breaks: true };

/// A chain from the hand: to where, and how far it is out; when it began to come back, and until when it is there.
pub struct Chain {
    to: Vector,
    age: f32,
    lasts: f32,
}

/// Rails on the ground: from where, which way, how far; since when, and for how long.
pub struct Rails {
    from: Vector,
    way: Vector,
    far: f32,
    age: f32,
    lasts: f32,
}

#[derive(Default)]
pub struct Made {
    built: Vec<Built>,
    chains: Vec<Chain>,
    rails: Vec<Rails>,
    /// How long the eyes of a ring are open: what shines on the hand.
    ring: f32,
}

impl Made {
    pub fn is_empty(&self) -> bool {
        self.built.is_empty() && self.chains.is_empty() && self.rails.is_empty() && self.ring <= 0.
    }
}

fn level(way: Vector) -> Vector {
    one([way[0], way[1], 0.])
}

/// Three ways for something that looks that way and has its top about there.
fn ways(ahead: Vector, up: Vector) -> [Vector; 3] {
    let left = one(cross(up, ahead));
    [ahead, left, cross(ahead, left)]
}

/// Turned around an axis.
fn turned(v: Vector, axis: Vector, turn: f32) -> Vector {
    let (s, c) = turn.sin_cos();
    plus(plus(times(v, c), cross(axis, v), s), axis, dot(axis, v) * (1. - c))
}

impl Built {
    /// Where it is now, and its three ways.
    fn stands(&self, energy: &Energy) -> (Vector, [Vector; 3]) {
        let age = self.age;
        let (at, mut ways_) = match self.goes {
            Goes::Flies { from, to, starts, ends, up } => {
                let share = ((age - starts) / (ends - starts).max(0.02)).clamp(0., 1.);
                let way = one(less(to, from));
                // It draws back first, and gives a little where it hits.
                let back = -0.45 * M * smooth(age / starts.max(0.02)) * (1. - share) - 14. * ((age - ends).max(0.) * 30.).min(1.) * (-(age - ends).max(0.) * 9.).exp();
                (plus(between(from, to, share * share), way, back), ways(way, up))
            }
            Goes::Swings { lands, aside } => {
                let hands = between(energy.arms[0][1], energy.arms[1][1], 0.5);
                let share = (age / lands).min(1.);
                // Up and back, held for a moment, and down.
                let high = if share < 0.62 { 0.9 + 1.25 * smooth(share / 0.62) } else { 2.15 - 2.52 * ((share - 0.62) / 0.38).powi(2) };
                let bounces = 0.16 * (-(age - lands).max(0.) * 7.).exp() * ((age - lands).max(0.) * 24.).sin();
                let side = [-energy.ahead[1], energy.ahead[0], 0.];
                let lean = one(plus(side, UP, aside));
                let ahead = one(turned(energy.ahead, lean, -(high + bounces)));
                let up = cross(ahead, lean);
                (hands, [ahead, lean, up])
            }
            Goes::Held => {
                let now = energy.moves.iter().rev().find(|one| matches!(one.kind, Kind::Light(_)));
                let way = now.map_or(energy.ahead, |now| one(less(now.to, energy.hand(0))));
                // Every shot pushes it back.
                let kick = 5. * (energy.time * 61.).sin().max(0.) * (age / 0.5).min(1.);
                (plus(plus(energy.hand(0), way, 0.34 * M - kick), UP, 3.), ways(way, UP))
            }
            Goes::Stands { at, drops, turned } => {
                let share = (age / self.forms.max(0.05)).min(1.);
                let ahead = [turned.cos(), turned.sin(), 0.];
                (plus(at, UP, drops * (1. - share * share) + 5. * (-(age - self.forms).max(0.) * 8.).exp() * ((age - self.forms).max(0.) * 26.).sin().abs()), ways(ahead, UP))
            }
            Goes::Around { place } => {
                let turn = TAU * place + energy.time * 1.5;
                let out = [turn.cos(), turn.sin(), 0.];
                let far = 1.18 * M * (0.3 + 0.7 * smooth(age / 0.4));
                (plus(plus(plus(energy.hero, UP, 1.06 * M + 9. * (energy.time * 1.9 + 5. * place).sin()), out, far), UP, 0.), ways(out, UP))
            }
            Goes::Runs { from, way, fast } => {
                let sways = 1.6 * (age * 31. + self.waits).sin();
                (plus(plus(from, way, fast * age), UP, sways), ways(way, UP))
            }
            Goes::Dives { from, over, to, takes, leans } => {
                let share = (age / takes).min(1.);
                let at = |t: f32| plus(plus(times(from, (1. - t) * (1. - t)), times(less(times(over, 2.), times(plus(from, to, 1.), 0.5)), 1.), 2. * t * (1. - t)), to, t * t);
                let way = one(less(at((share + 0.01).min(1.01)), at(share - 0.01)));
                (at(share), { let [a, b, c] = ways(way, UP); let turn = leans * (share * PI).sin(); [a, turned(b, a, turn), turned(c, a, turn)] })
            }
        };
        if self.spins != 0. {
            let turn = self.spins * age;
            let axis = if self.shape == Shape::Wheels { 1 } else { 0 };
            let on = ways_[axis];
            ways_ = ways_.map(|way| turned(way, on, turn));
        }
        (at, ways_)
    }

    /// How far it has appeared (1.1: all of it), and how much of it there is left.
    fn there(&self) -> (f32, f32) {
        let left = self.lasts - self.age;
        (1.12 * (self.age / self.forms.max(0.01)).min(1.), if self.breaks { 1. } else { (left / 0.22).clamp(0., 1.) })
    }
}

impl Energy {
    fn builds(&mut self, built: Built) {
        if self.made.built.len() < 40 {
            self.made.built.push(built);
        }
    }

    /// It is made: light gathers where it will be.
    fn forms(&mut self, at: Vector, size: f32) {
        self.gathers(at, 1.2 * size, 16, 0.16, 5., false);
        self.add(Bit { cell: GLOW, at, lasts: 0.35, size: [0.5 * size, 1.6 * size], bright: 0.55, deep: true, ..BLANK });
        self.add(Bit { cell: STAR, at, lasts: 0.22, size: [0.4 * size, 1.1 * size], bright: 0.6, ..BLANK });
    }

    /// What a construct of hard light does where it hits: a ring across its way, light that tears, splinters.
    fn strikes(&mut self, at: Vector, way: Vector, size: f32) {
        let (side, up) = aside(way);
        let (turned, other) = (TAU * self.roll(), TAU * self.roll());
        for (k, wide) in [(0., 2.2), (1., 3.1)] {
            self.add(Bit { cell: SHOCK, stands: Stands::Plane(side, up), at, waits: 0.05 * k, lasts: 0.42, size: [0.3 * size, wide * size], roll: k, bright: 0.95 - 0.3 * k, deep: k > 0., ..BLANK });
        }
        self.add(Bit { cell: STAR, at, lasts: 0.22, size: [1.4 * size, 2.6 * size], roll: turned, ..BLANK });
        self.add(Bit { cell: BURST, at, lasts: 0.34, size: [0.5 * size, 1.9 * size], roll: other, bright: 0.9, ..BLANK });
        self.add(Bit { cell: GLOW, at, lasts: 0.5, size: [1.6 * size, 2.2 * size], bright: 0.55, deep: true, ..BLANK });
        self.sparks(at, Some(times(way, -1.)), 1.1, 22, 9. * size + 4. * M, 5.);
        self.shards(at, 9, 5. * size + 2. * M, 0.05 * size + 6.);
    }

    /// The ground gives way under something heavy.
    fn cracks(&mut self, at: Vector, size: f32) {
        let low = plus(at, UP, 7.);
        let turned = TAU * self.roll();
        self.add(Bit { cell: VEINS, stands: Stands::Ground, at: low, lasts: 2.0, size: [0.9 * size, 1.5 * size], roll: turned, bright: 1., ..BLANK });
        self.add(Bit { cell: GLOW, stands: Stands::Ground, at: low, lasts: 1.5, size: [1.6 * size, 2. * size], bright: 0.5, deep: true, ..BLANK });
        for (k, wide) in [(0., 2.3), (1., 3.2)] {
            self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: low, waits: 0.08 * k, lasts: 0.7, size: [0.4 * size, wide * size], roll: 2. * k, bright: 0.95 - 0.2 * k, deep: k > 0., ..BLANK });
        }
        for n in 0..9 {
            let turn = (n as f32 + self.roll()) * TAU / 9.;
            let (round, lasts, fast) = (TAU * self.roll(), 0.6 + 0.5 * self.roll(), (2.5 + 2. * self.roll()) * size);
            self.add(Bit { cell: CLOUD, at: plus(low, [turn.cos(), turn.sin(), 0.3], 0.4 * size), speed: [turn.cos() * fast, turn.sin() * fast, 0.35 * size], slows: 2.8, lasts, size: [0.25 * size, 0.75 * size], roll: round, turns: 1., bright: 0.4, deep: n % 2 == 0, ..BLANK });
        }
        self.sparks(low, Some(UP), 0.8, 26, 6. * size, 6.);
    }

    /// It breaks: its own pieces fly apart.
    fn shatters(&mut self, built: &Built) {
        let (at, ways) = built.stands(self);
        let mesh = constructs::of(built.shape);
        let many = (18. + 10. * built.size).min(40.) as usize;
        let on = match built.goes {
            Goes::Flies { from, to, .. } => times(one(less(to, from)), 2. * M),
            Goes::Runs { way, fast, .. } => times(way, 0.6 * fast),
            _ => [0.; 3],
        };
        for n in 0..many {
            let Some(three) = mesh.get((self.roll() * mesh.len() as f32) as usize) else { continue };
            let local = times(three[0].at, built.size);
            let out = plus(plus(times(ways[0], local[0]), ways[1], local[1]), ways[2], local[2]);
            let wild = any_way(&mut self.dice);
            let (fast, lasts, size) = (1.5 + 3. * self.roll(), 0.4 + 0.5 * self.roll(), (5. + 9. * self.roll()) * built.size.sqrt());
            let (round, turns) = (TAU * self.roll(), 14. * (self.roll() - 0.5));
            self.add(Bit { cell: SHARD, at: plus(at, out, 1.), speed: plus(on, one(plus(one(out), wild, 0.8)), fast * M), falls: 8. * M, slows: 1.3, lasts, size: [size, 0.35 * size], roll: round, turns, bright: 0.95, deep: n % 3 == 0, ..BLANK });
        }
        self.add(Bit { cell: GLOW, at, lasts: 0.3, size: [1.1 * M * built.size, 1.7 * M * built.size], bright: 0.5, ..BLANK });
    }

    // ---- the moves

    pub(super) fn light_begins(&mut self, light: Light, lands: &[f32], to: Vector, way: Vector, aim: Option<Vector>, seconds: f32) {
        constructs::begin();
        let (first, last) = (lands[0], lands.last().copied().unwrap_or(lands[0]));
        let chest = plus(self.hero, UP, 1.25 * M);
        let side = [-self.ahead[1], self.ahead[0], 0.];
        // What the one before still has in its hands goes.
        for built in &mut self.made.built {
            if matches!(built.goes, Goes::Held) || matches!(built.goes, Goes::Swings { lands, .. } | Goes::Flies { ends: lands, .. } if built.age < lands - 0.05) {
                built.lasts = built.lasts.min(built.age + 0.05);
            }
        }
        self.made.ring = self.made.ring.max(last + 1.2);
        let hits = |far: f32, short: f32| aim.map_or(plus(chest, way, far), |_| plus(to, way, -short));
        match light {
            Light::Fist(step) => {
                self.sounds(sound::FORMS, 0.45);
                if step == 2 {
                    // Out of the sky, onto them.
                    let goal = aim.map_or(plus(self.hero, level(way), 4. * M), |at| at);
                    let from = plus(plus(goal, UP, 7.5 * M), level(way), -2.6 * M);
                    self.forms(from, 1.6 * M);
                    self.builds(Built { goes: Goes::Flies { from, to: plus(goal, UP, 0.9 * M), starts: 0.62 * first, ends: first, up: level(way) }, lasts: first + 0.45, forms: 0.45 * first, size: 2.6, tied: true, ..BLANK_BUILT });
                } else {
                    let turn = if step == 0 { -1. } else { 1. };
                    let from = plus(plus(plus(chest, way, 1.35 * M), side, 0.8 * turn * M), UP, 0.45 * M);
                    self.forms(from, M);
                    self.builds(Built { goes: Goes::Flies { from, to: hits(5. * M, 0.55 * M), starts: 0.58 * first, ends: first, up: one(plus(UP, side, 0.5 * turn)) }, lasts: first + 0.28, forms: 0.5 * first, size: 1.7, tied: true, ..BLANK_BUILT });
                }
            }
            Light::Hammer(step) => {
                self.sounds(sound::FORMS, 0.6);
                let hands = between(self.hand(0), self.hand(1), 0.5);
                self.forms(plus(hands, UP, 1.2 * M), 1.4 * M);
                self.builds(Built { shape: Shape::Hammer, goes: Goes::Swings { lands: first, aside: if step == 0 { 0.12 } else { -0.12 } }, lasts: first + 0.55, forms: 0.45 * first, size: if step == 0 { 1.25 } else { 1.65 }, ..BLANK_BUILT });
            }
            Light::Gun => {
                self.sounds(sound::FORMS, 0.6);
                self.forms(plus(self.hand(0), way, 0.5 * M), 1.1 * M);
                let lasts = first + seconds + 0.15;
                self.builds(Built { shape: Shape::Gun, lasts, forms: 0.7 * first, size: 0.95, ..BLANK_BUILT });
                self.builds(Built { shape: Shape::Barrels, lasts, forms: first, size: 0.95, spins: 27., ..BLANK_BUILT });
            }
            Light::Chain => {
                self.sounds(sound::FORMS, 0.5);
                self.forms(self.hand(0), 0.8 * M);
            }
            Light::Cage => {
                self.sounds(sound::FORMS, 0.6);
                self.forms(self.hand(0), 0.9 * M);
                let at = aim.unwrap_or(plus(self.hero, level(way), 7. * M));
                self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: plus(at, UP, 8.), lasts: first + 0.05, size: [3.2 * M, 1.0 * M], bright: 0.85, slow: true, ..BLANK });
                self.add(Bit { cell: BEAM, stands: Stands::Plane(UP, [0.; 3]), at: plus(at, UP, 3.5 * M), lasts: first + 0.2, size: [7. * M, 1.1 * M], bright: 0.5, deep: true, ..BLANK });
            }
            Light::Oath => {
                self.sounds(sound::OATH, 0.95);
                let at = plus(plus(self.hero, self.ahead, 1.15 * M), UP, 0.72 * M);
                self.forms(plus(at, UP, 0.5 * M), 1.1 * M);
                self.builds(Built { shape: Shape::Lantern, goes: Goes::Stands { at, drops: -0.25 * M, turned: self.ahead[1].atan2(self.ahead[0]) }, lasts: first + 1.3, forms: 0.6 * first, size: 0.85, breaks: false, ..BLANK_BUILT });
                self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: [0., 0., 7.], with: true, lasts: first + 0.1, size: [5. * M, 0.6 * M], bright: 0.7, slow: true, ..BLANK });
            }
            Light::Jets => {
                self.sounds(sound::FORMS, 0.5);
                self.sounds(sound::JETS, 1.);
                let goal = aim.map_or(plus(self.hero, level(way), 14. * M), |at| at);
                let on = level(less(goal, self.hero));
                let wing = [-on[1], on[0], 0.];
                for (n, aside) in [(0., 0.), (1., 3.1), (2., -3.1)] {
                    let waits = 0.16 * n + 0.12;
                    let lands = lands.get(n as usize).copied().unwrap_or(last);
                    let place = |along: f32, high: f32, wide: f32| plus(plus(plus(goal, on, along * M), wing, aside * wide * M), UP, high * M);
                    // It is over them a little after its shots are there.
                    let takes = 2. * (lands + 0.12 - waits).max(0.3);
                    self.builds(Built { shape: Shape::Jet, goes: Goes::Dives { from: place(-24., 9., 1.5), over: place(0., 4.2, 0.8), to: place(26., 15., 2.2), takes, leans: if n == 0. { 1.2 } else { -0.5 * aside.signum() } }, waits, lasts: takes, forms: 0.25, size: 1.15, breaks: false, ..BLANK_BUILT });
                }
            }
            Light::Train => {
                self.sounds(sound::TRAIN, 1.);
                let on = level(way);
                let start = plus(self.hero, on, 1.6 * M);
                let (starts, far) = (0.48 * first, 34. * M);
                self.made.rails.push(Rails { from: start, way: on, far, age: 0., lasts: last + 1.1 });
                // A gate of light, out of which it comes.
                let (side, up) = aside(on);
                let gate = plus(start, UP, 1.9 * M);
                for (k, size) in [(0., 2.9), (1., 3.3)] {
                    self.add(Bit { cell: SHOCK, stands: Stands::Plane(side, up), at: plus(gate, on, 10. * k), lasts: last + 0.5, size: [0.4 * M, size * M], turns: 1.5 - 3. * k, bright: 0.95, deep: k > 0., slow: true, ..BLANK });
                }
                self.add(Bit { cell: PLASMA, stands: Stands::Plane(side, up), at: gate, lasts: last + 0.4, size: [0.3 * M, 2.3 * M], turns: 1.2, bright: 0.38, deep: true, slow: true, ..BLANK });
                let fast = 27. * M;
                // Its nose is at the gate when it starts; what is behind it isn't there yet (`seen` cuts it off at the gate).
                for (k, shape) in [Shape::Engine, Shape::Wagon, Shape::Wagon].into_iter().enumerate() {
                    let from = plus(start, on, -(3.1 + 5. * k as f32) * M);
                    let lasts = (far - 1. * M + 5. * k as f32 * M) / fast;
                    self.builds(Built { shape, goes: Goes::Runs { from, way: on, fast }, waits: starts, lasts, forms: 0.01, ..BLANK_BUILT });
                    for n in 0..if k == 0 { 4 } else { 2 } {
                        let x = if k == 0 { -1.45 + 0.95 * n as f32 } else { -1.5 + 3. * n as f32 };
                        let from = plus(plus(from, on, x * M), UP, 0.465 * M);
                        self.builds(Built { shape: Shape::Wheels, goes: Goes::Runs { from, way: on, fast }, waits: starts, lasts: lasts - x / 27., forms: 0.01, spins: fast / 46.5, deep: true, ..BLANK_BUILT });
                    }
                }
            }
        }
    }

    /// The server says whom it hit.
    pub(super) fn light_hits(&mut self, light: Light, part: usize, hits: &[Vector], way: Vector, seconds: f32) {
        let chest = |at: &Vector| plus(*at, UP, 1.05 * M);
        match light {
            Light::Fist(_) | Light::Hammer(_) | Light::Train => {
                for at in hits.iter().take(6) {
                    self.strikes(chest(at), way, if light == Light::Train { 1.1 * M } else { 0.8 * M });
                }
                if light == Light::Train && !hits.is_empty() {
                    self.sounds(sound::PUNCHES, 0.9);
                }
            }
            Light::Gun => {
                let now = self.moves.iter().rposition(|one| one.kind == Kind::Light(light));
                if let (Some(n), Some(at)) = (now, hits.first()) {
                    (self.moves[n].aim, self.moves[n].to) = (Some(*at), chest(at));
                }
            }
            Light::Chain => {
                for at in hits.iter().take(8) {
                    self.made.chains.push(Chain { to: chest(at), age: 0., lasts: 1.35 });
                }
                if hits.is_empty() {
                    // Nobody is there: three of them go out all the same.
                    for turn in [-0.45, 0.05, 0.5] {
                        let way = turned(self.ahead, UP, turn);
                        self.made.chains.push(Chain { to: plus(plus(self.hero, UP, 1.2 * M), way, 9. * M), age: 0., lasts: 1.0 });
                    }
                }
            }
            Light::Cage => {
                let places: Vec<Vector> = if hits.is_empty() { self.moves.iter().rfind(|one| one.kind == Kind::Light(light)).map(|one| plus(one.to, UP, -1.05 * M)).into_iter().collect() } else { hits.iter().take(5).copied().collect() };
                for (n, at) in places.into_iter().enumerate() {
                    let turned = self.roll();
                    self.builds(Built { shape: Shape::Cage, goes: Goes::Stands { at: plus(at, UP, 2.), drops: 4. * M, turned }, waits: 0.03 * n as f32, lasts: if hits.is_empty() { 1.2 } else { seconds.max(1.) }, forms: 0.17, tied: n == 0, ..BLANK_BUILT });
                }
            }
            Light::Jets if part == 0 || !hits.is_empty() => {
                if let Some(at) = hits.get(part % hits.len().max(1)) {
                    self.strikes(chest(at), way, 0.8 * M);
                }
            }
            _ => {}
        }
    }

    /// One picture further with one move. `before`: how old it was the picture before.
    pub(super) fn light_acts(&mut self, light: Light, now: &mut Move, seconds: f32) {
        let (first, last) = (now.lands[0], now.lands.last().copied().unwrap_or(now.lands[0]));
        // The ring shines brightest when it makes something.
        self.warm[0] = self.warm[0].max(if now.age < last { 0.9 } else { 0.35 });
        match light {
            Light::Gun => {
                let ends = first + now.seconds;
                let way = one(less(now.to, self.hand(0)));
                let mouth = plus(plus(self.hand(0), way, 1.86 * M), UP, 3.);
                if now.age >= first && now.begun == 0 {
                    (now.begun, now.next) = (2, 0.);
                    self.hums = self.sounds(sound::FIRES, 0.95);
                    self.shakes(0.);
                }
                if now.begun == 2 && now.age >= ends {
                    now.begun = 3;
                    sound::ends(std::mem::take(&mut self.hums));
                }
                if now.begun == 2 {
                    now.next -= seconds;
                    while now.next <= 0. {
                        now.next += 0.042;
                        // Each shot: fire before the mouth, a streak that flies, and where it ends it bursts.
                        let (wild, turned) = (any_way(&mut self.dice), TAU * self.roll());
                        let to = plus(now.to, wild, 0.34 * M * self.roll());
                        let far = long(less(to, mouth));
                        let (on, fast) = (one(less(to, mouth)), 95. * M);
                        let takes = (far / fast).max(0.03);
                        let deep = self.roll() > 0.6;
                        self.add(Bit { cell: STREAK, stands: Stands::Flies, at: plus(mouth, on, 0.5 * M), speed: times(on, fast), lasts: takes, size: [11., 9.], bright: 1., deep, ..BLANK });
                        self.add(Bit { cell: BURST, at: mouth, lasts: 0.07, size: [0.30 * M, 0.75 * M], roll: turned, bright: 0.95, ..BLANK });
                        self.add(Bit { cell: BURST, at: plus(to, on, -0.2 * M), waits: takes, lasts: 0.16, size: [0.2 * M, 0.8 * M], roll: turned, bright: 0.9, deep, ..BLANK });
                        if self.roll() > 0.55 {
                            self.add(Bit { cell: STAR, at: mouth, lasts: 0.06, size: [0.8 * M, 1.5 * M], roll: turned, bright: 0.8, ..BLANK });
                            self.sparks(plus(to, on, -0.2 * M), Some(times(on, -1.)), 0.9, 3, 8. * M, 4.5);
                            // What is left of the shots falls out at its side.
                            let side = cross(UP, way);
                            let out = plus(plus(times(side, -2.6 * M), UP, 2.2 * M), wild, 0.6 * M);
                            self.add(Bit { cell: SHARD, at: plus(self.hand(0), way, 0.2 * M), speed: out, falls: 9. * M, lasts: 0.7, size: [7., 4.], roll: turned, turns: 11., bright: 0.95, ..BLANK });
                        }
                        if self.roll() > 0.7 {
                            self.add(Bit { cell: GLOW, stands: Stands::Ground, at: plus(now.to, UP, -1. * M), lasts: 0.2, size: [1.8 * M, 2.2 * M], bright: 0.4, ..BLANK });
                        }
                    }
                }
            }
            Light::Oath if now.age < first => {
                let at = plus(plus(self.hero, self.ahead, 1.15 * M), UP, 1.24 * M);
                now.next -= seconds;
                if now.next <= 0. && now.age > 0.25 * first {
                    now.next = 0.05;
                    // Light goes from the battery into the ring.
                    let fist = self.hand(0);
                    let (wild, lasts) = (any_way(&mut self.dice), 0.16 + 0.10 * self.roll());
                    let from = plus(at, wild, 0.3 * M);
                    self.add(Bit { cell: STREAK, stands: Stands::Flies, at: from, speed: times(less(fist, from), 1. / lasts), lasts, size: [8., 5.], bright: 1., slow: true, ..BLANK });
                    self.zaps(at, 1, 0.7 * M, 0.2, 0.25);
                }
            }
            Light::Oath if now.begun == 0 => {
                now.begun = 1;
                self.heals = Some((0., now.seconds.max(1.)));
                let chest = [0., 0., 1.15 * M];
                self.add(Bit { cell: GLOW, at: chest, with: true, lasts: 0.9, size: [1.4 * M, 4.2 * M], bright: 0.9, ..BLANK });
                self.add(Bit { cell: STAR, at: chest, with: true, lasts: 0.5, size: [1.6 * M, 3.6 * M], roll: 0.4, bright: 0.95, ..BLANK });
                self.add(Bit { cell: DOME, at: chest, with: true, lasts: 0.8, size: [0.6 * M, 3. * M], bright: 0.6, deep: true, ..BLANK });
                for (k, size) in [(0., 4.), (1., 6.)] {
                    self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: [0., 0., 8.], with: true, waits: 0.12 * k, lasts: 0.9, size: [0.5 * M, size * M], roll: k, deep: k > 0., bright: 0.95, ..BLANK });
                }
                self.motes(30, 1.);
                self.shakes(0.);
                for n in 0..5 {
                    self.builds(Built { shape: Shape::Plate, goes: Goes::Around { place: n as f32 / 5. }, waits: 0.06 * n as f32, lasts: now.seconds.max(1.) - 0.06 * n as f32, forms: 0.3, size: 0.85, deep: n % 2 == 1, bright: 0.85, ..BLANK_BUILT });
                }
            }
            _ => {}
        }
        // And in the moment it does something.
        while now.lands.get(now.done).is_some_and(|land| now.age >= *land) {
            let part = now.done;
            now.done += 1;
            match light {
                Light::Fist(step) => {
                    let at = self.made.built.iter().rev().find(|built| built.shape == Shape::Fist).map(|built| match built.goes { Goes::Flies { to, .. } => to, _ => now.to });
                    let at = plus(at.unwrap_or(now.to), now.way, 0.5 * M);
                    self.sounds(sound::PUNCHES, if step == 2 { 1. } else { 0.85 });
                    if step == 2 {
                        let ground = [at[0], at[1], at[2] - 0.9 * M];
                        self.cracks(ground, 2.6 * M);
                        self.sounds(sound::SLAMS, 0.9);
                        self.shakes(35.);
                    } else {
                        self.strikes(at, now.way, 0.95 * M);
                        self.shakes(0.);
                    }
                }
                Light::Hammer(step) => {
                    let far = if step == 0 { 3.5 } else { 4.5 } * M;
                    let at = plus(self.hero, self.ahead, far);
                    self.cracks(at, if step == 0 { 2.2 } else { 3.3 } * M);
                    self.strikes(plus(at, UP, 0.5 * M), times(UP, -1.), if step == 0 { 1.1 } else { 1.6 } * M);
                    self.sounds(sound::SLAMS, 1.);
                    self.shakes(if step == 0 { 25. } else { 45. });
                }
                Light::Chain => {
                    self.sounds(sound::CHAINS, 0.95);
                    let hand = self.hand(0);
                    self.add(Bit { cell: STAR, at: hand, lasts: 0.25, size: [0.9 * M, 1.8 * M], bright: 0.9, ..BLANK });
                }
                Light::Cage => drop(self.sounds(sound::CAGES, 1.)),
                Light::Jets => {
                    // Where its shots are.
                    let turn = part as f32 * 2.1 + 0.6;
                    let far = if part == 0 { 0. } else { 1.7 * M };
                    let at = plus(now.to, [turn.cos(), turn.sin(), 0.], far);
                    self.explodes(plus(at, UP, -0.5 * M), if part == 0 { 2.1 } else { 1.7 } * M);
                    self.sounds(sound::BLASTS, 0.85);
                    self.shakes(if part == 0 { 30. } else { 0. });
                }
                Light::Train => self.shakes(if part == 0 { 50. } else { 25. }),
                _ => {}
            }
        }
    }

    /// One picture further with everything that is made, whatever the hero does by then.
    pub(super) fn light_goes(&mut self, seconds: f32) {
        self.made.ring = (self.made.ring - seconds).max(0.);
        let mut built = std::mem::take(&mut self.made.built);
        built.retain_mut(|one| {
            if one.waits > 0. {
                one.waits -= seconds;
                if one.waits > 0. {
                    return true;
                }
            }
            let before = one.age;
            one.age += seconds;
            let here = one.stands(self).0;
            match (one.shape, one.goes) {
                (Shape::Cage, _) if before < one.forms && one.age >= one.forms => {
                    self.cracks(here, 1.25 * M);
                    self.sparks(plus(here, UP, 2.5 * M), None, 0., 14, 6. * M, 5.);
                    self.shakes(0.);
                }
                (Shape::Jet, Goes::Dives { over, takes, .. }) => {
                    let way = one.stands(self).1[0];
                    for side in [-1., 1.] {
                        let tail = plus(plus(here, one.stands(self).1[1], side * 14. * one.size), way, -1.5 * M * one.size);
                        self.add(Bit { cell: GLOW, at: tail, lasts: 0.28, size: [0.30 * M, 0.10 * M], bright: 0.85, deep: side > 0., ..BLANK });
                    }
                    // It shoots while it comes down.
                    let share = one.age / takes;
                    if (0.18..0.46).contains(&share) && (one.age / 0.05).floor() != (before / 0.05).floor() {
                        let ground = plus(over, UP, -3.6 * M);
                        let wild = any_way(&mut self.dice);
                        for side in [-1., 1.] {
                            let from = plus(plus(here, one.stands(self).1[1], side * 0.96 * M * one.size), way, 0.2 * M);
                            let to = plus(ground, [wild[0], wild[1], 0.], 2.4 * M);
                            let far = long(less(to, from));
                            let on = ((far / (85. * M)).max(0.04), wild[2] > 0.);
                            self.add(Bit { cell: STREAK, stands: Stands::Flies, at: from, speed: times(less(to, from), 1. / on.0), lasts: on.0, size: [12., 9.], bright: 1., deep: on.1, ..BLANK });
                            self.add(Bit { cell: BURST, at: plus(to, UP, 0.2 * M), waits: on.0, lasts: 0.22, size: [0.3 * M, 1.1 * M], roll: 6. * wild[0], bright: 0.9, deep: on.1, ..BLANK });
                        }
                    }
                }
                (Shape::Engine, Goes::Runs { way, from, fast }) => {
                    // Steam of light out of its chimney, and sparks from under it.
                    if fast * one.age > 2.2 * M && (one.age / 0.03).floor() != (before / 0.03).floor() {
                        let top = plus(plus(here, way, 1.68 * M), UP, 3.3 * M);
                        let (round, wild, lasts) = (TAU * self.roll(), any_way(&mut self.dice), 0.7 + 0.5 * self.roll());
                        self.add(Bit { cell: CLOUD, at: top, speed: plus(plus(times(way, 5. * M), UP, 4. * M), wild, 1.2 * M), slows: 1.8, lasts, size: [0.35 * M, 1.5 * M], roll: round, turns: 1.4, bright: 0.5, deep: round > 3., ..BLANK });
                        for side in [-1., 1.] {
                            let low = plus(plus(here, one.stands(self).1[1], side * 0.64 * M), UP, 8.);
                            self.sparks(low, Some(plus(times(way, -1.), UP, 0.5)), 0.5, 2, 11. * M, 5.);
                        }
                        // Its lamp lights the way.
                        let lamp = plus(plus(here, way, 2.3 * M), UP, 2.62 * M);
                        self.add(Bit { cell: GLOW, at: lamp, lasts: 0.07, size: [1.3 * M, 1.3 * M], bright: 0.9, ..BLANK });
                        self.add(Bit { cell: GLOW, stands: Stands::Ground, at: plus(plus(here, way, 5.4 * M), UP, 8.), lasts: 0.08, size: [3.2 * M, 3.2 * M], bright: 0.6, ..BLANK });
                    }
                    let _ = from;
                }
                _ => {}
            }
            if one.age < one.lasts {
                return true;
            }
            if one.breaks {
                self.shatters(one);
                match one.shape {
                    Shape::Engine => {
                        self.explodes(plus(here, UP, 1.5 * M), 2.6 * M);
                        self.sounds(sound::BLASTS, 1.);
                        self.shakes(40.);
                    }
                    Shape::Barrels | Shape::Wheels => {}
                    Shape::Plate | Shape::Wagon => drop(self.sounds(sound::SHATTERS, 0.35)),
                    _ => drop(self.sounds(sound::SHATTERS, 0.6)),
                }
            }
            false
        });
        built.append(&mut self.made.built);
        self.made.built = built;
        for chain in &mut self.made.chains {
            chain.age += seconds;
        }
        let gone: Vec<Vector> = self.made.chains.iter().filter(|chain| chain.age >= chain.lasts).map(|chain| self.chain_end(chain)).collect();
        self.made.chains.retain(|chain| chain.age < chain.lasts);
        for at in gone {
            self.sparks(at, None, 0., 8, 5. * M, 5.);
            self.shards(at, 8, 4. * M, 9.);
        }
        self.made.rails.iter_mut().for_each(|rails| rails.age += seconds);
        self.made.rails.retain(|rails| rails.age < rails.lasts);
    }

    /// Where a chain ends now: it flies out, grasps, and comes back to right before the hero.
    fn chain_end(&self, chain: &Chain) -> Vector {
        let hand = self.hand(0);
        let out = smooth(chain.age / 0.13);
        let back = smooth((chain.age - 0.26) / 0.62);
        let near = plus(hand, one(less(chain.to, hand)), 1.9 * M);
        let to = if long(less(chain.to, hand)) < 2. * M { chain.to } else { between(chain.to, near, back) };
        between(hand, to, out)
    }

    // ---- how it looks

    /// Adds one solid thing to what is drawn.
    #[allow(clippy::too_many_arguments)]
    fn solid(&self, camera: &Camera, out: &mut Vec<(f32, [Corner; 3])>, shape: Shape, (at, ways): (Vector, [Vector; 3]), size: f32, deep: bool, (grown, there): (f32, f32), from: Option<(Vector, Vector)>) {
        let from_here = less(at, camera.at);
        if long(from_here) > 900. * M || there <= 0.01 {
            return;
        }
        let colour = self.tone(deep, 0.98 * there);
        let turn = |v: Vector| plus(plus(times(ways[0], v[0]), ways[1], v[1]), ways[2], v[2]);
        for three in constructs::of(shape) {
            let places = three.map(|corner| plus(from_here, turn(corner.at), size));
            let looks = three.map(|corner| turn(corner.looks));
            // Only what looks this way.
            if (0..3).map(|n| dot(looks[n], places[n])).sum::<f32>() >= 0. {
                continue;
            }
            let seen = places.map(|place| [dot(place, camera.right) * camera.lens[0], dot(place, camera.up) * camera.lens[1], dot(place, camera.ahead)]);
            if seen.iter().any(|seen| seen[2] < 14.) || [0, 1].iter().any(|n| seen.iter().all(|seen| seen[*n] > seen[2]) || seen.iter().all(|seen| seen[*n] < -seen[2])) {
                continue;
            }
            // What is still behind the gate isn't there; the rest grows from its back to its front.
            let left = |n: usize| match from {
                Some((gate, way)) => (dot(less(plus(places[n], camera.at, 1.), gate), way) / (3. * M)).clamp(-4., 4.),
                None => grown - three[n].along,
            };
            let far = seen.iter().map(|seen| seen[2]).sum::<f32>() / 3.;
            out.push((far, std::array::from_fn(|n| {
                let corner = &three[n];
                Corner([seen[n][0], seen[n][1], seen[n][2], corner.face[0] * size, corner.face[1] * size, 0., corner.wide[0] * size, corner.wide[1] * size, colour[0], colour[1], colour[2], colour[3], looks[n][0], looks[n][1], looks[n][2], left(n)])
            })));
        }
    }

    /// Everything solid, what is furthest away first.
    pub(super) fn solids(&self, camera: &Camera) -> Vec<Corner> {
        let mut out = Vec::new();
        for built in self.made.built.iter().filter(|built| built.waits <= 0.) {
            let (grown, there) = built.there();
            let gate = match built.goes {
                Goes::Runs { way, .. } => self.made.rails.last().map(|rails| (rails.from, way)),
                _ => None,
            };
            self.solid(camera, &mut out, built.shape, built.stands(self), built.size, built.deep, (grown, there * built.bright), gate);
        }
        for chain in &self.made.chains {
            let (hand, end) = (self.hand(0), self.chain_end(chain));
            let (far, way) = (long(less(end, hand)), one(less(end, hand)));
            if far < 20. {
                continue;
            }
            let fades = ((chain.lasts - chain.age) / 0.12).clamp(0., 1.);
            let all = ways(way, UP);
            const LINK: f32 = 29.;
            let many = ((far - 40.) / LINK).clamp(0., 60.) as usize;
            // It hangs a little, and swings.
            let hangs = 0.035 * far * (1. - smooth((chain.age - 0.2) / 0.3)).max(0.25);
            for n in 0..many {
                let share = (n as f32 + 0.5) * LINK / far;
                let swings = (chain.age * 21. - 7. * share).sin() * 9. * (share * PI).sin();
                let at = plus(plus(plus(hand, way, far * share), UP, -hangs * (share * PI).sin()), all[1], swings);
                let [a, b, c] = all;
                let ways = if n % 2 == 0 { [a, b, c] } else { [a, c, times(b, -1.)] };
                self.solid(camera, &mut out, Shape::Link, (at, ways), 1.55, n % 2 == 1, (1.2, fades), None);
            }
            self.solid(camera, &mut out, Shape::Hand, (plus(end, way, -0.35 * M), all), 1.15, false, (1.2, fades), None);
        }
        if let Some((size, [at, way, top])) = self.ring {
            // Larger than a real one: from behind the hero that would be a dot.
            self.solid(camera, &mut out, Shape::Ring, (at, [way, cross(top, way), top]), 1.35 * size, false, (1.2, 1.), None);
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        out.into_iter().flat_map(|one| one.1).collect()
    }

    /// What only shines: the ring, the light from it to what it makes, the rails.
    pub(super) fn shines(&self, camera: &Camera, out: &mut Vec<Flat>) {
        let hand = self.ring.map_or_else(|| self.hand(0), |(size, [at, _, top])| plus(at, top, 2.6 * size));
        let ring = smooth(self.made.ring / 0.4);
        if let Some((size, _)) = self.ring.filter(|_| ring < 0.98) {
            // At rest it glows, breathes slowly, and now and then light runs over it.
            let breathes = 0.5 + 0.5 * (self.time * 1.7).sin();
            let glint = (1. - ((self.time % 4.3) - 0.35).abs() / 0.35).max(0.);
            let rest = 1. - ring;
            out.extend(lit(camera, hand, (8. + 2. * breathes + 9. * glint) * size, 0.6 * glint, STAR, SHEET, self.tone(false, rest * (0.42 + 0.15 * breathes + 0.35 * glint)), 1., 6.).map(Flat::over));
            out.extend(lit(camera, hand, (21. + 4. * breathes) * size, 0., GLOW, SHEET, self.tone(true, rest * (0.26 + 0.08 * breathes)), 1., 14.).map(Flat::over));
        }
        if ring > 0.02 {
            let beats = 1. + 0.10 * (self.time * 31.).sin();
            out.extend(lit(camera, hand, 0.55 * M * beats, 0.3 + 0.2 * self.time, STAR, SHEET, self.tone(false, 0.8 * ring), 1., 8.).map(Flat::over));
            out.extend(lit(camera, hand, 0.9 * M * beats, 0., GLOW, SHEET, self.tone(true, 0.35 * ring), 1., 20.).map(Flat::over));
        }
        for built in self.made.built.iter().filter(|built| built.waits <= 0.) {
            let (at, ways) = built.stands(self);
            let (grown, there) = built.there();
            let size = match built.shape {
                Shape::Fist => 1.5,
                Shape::Hammer => 0.,
                Shape::Gun => 1.2,
                Shape::Cage => 2.6,
                Shape::Lantern => 1.5,
                Shape::Plate => 0.7,
                Shape::Jet => 1.9,
                Shape::Engine => 4.2,
                _ => 0.,
            } * built.size * M;
            let middle = plus(at, UP, if matches!(built.shape, Shape::Cage) { 1.2 * M } else if built.shape == Shape::Lantern { 0.6 * M } else if built.shape == Shape::Engine { 1.5 * M } else { 0. });
            if built.shape == Shape::Hammer {
                let head = plus(at, ways[0], 2.5 * M * built.size);
                out.extend(lit(camera, head, 1.7 * M * built.size, 0., GLOW, SHEET, self.tone(true, 0.45 * there), 1., 60.));
            }
            if size > 0. {
                out.extend(lit(camera, middle, size, 0., GLOW, SHEET, self.tone(true, 0.34 * there), 1., 60.));
            }
            if built.tied && built.age < 0.9 {
                let fades = (1. - (built.age - 0.5).max(0.) / 0.4) * there * grown.min(1.);
                let back = plus(middle, ways[0], if built.shape == Shape::Fist { -1.1 * M * built.size } else { 0. });
                self.stream(camera, out, (hand, back), [0.07 * M, 0.34 * M], BEAM, 3.2 * M, 4.5, true, 0.55 * fades);
                self.stream(camera, out, (hand, back), [0.03 * M, 0.13 * M], BEAM, 2.2 * M, 6.5, false, 0.85 * fades);
            }
        }
        if let Some(lantern) = self.made.built.iter().find(|built| built.shape == Shape::Lantern) {
            let (at, _) = lantern.stands(self);
            let heart = plus(at, UP, 0.52 * M);
            let (grown, there) = lantern.there();
            self.orb(camera, heart, 0.24 * M * grown.min(1.) * (1. + 0.07 * (self.time * 19.).sin()), there, out);
            self.stream(camera, out, (heart, hand), [0.20 * M, 0.08 * M], ARCS, 1.1 * M, 2.4, false, 0.9 * there * grown.min(1.));
        }
        for rails in &self.made.rails {
            let grown = smooth(rails.age / 0.35);
            let there = smooth((rails.lasts - rails.age) / 0.5) * 0.95;
            let side = cross(UP, rails.way);
            let low = plus(rails.from, UP, 6.);
            for aside in [-1., 1.] {
                let from = plus(low, side, 0.66 * M * aside);
                self.stream(camera, out, (from, plus(from, rails.way, rails.far * grown)), [9., 9.], BEAM, 5. * M, 2., false, there);
            }
            let many = (rails.far * grown / (1.1 * M)) as usize;
            for n in 0..many {
                let middle = plus(low, rails.way, (n as f32 + 0.5) * 1.1 * M);
                if let Some(places) = sides(camera, plus(middle, side, -M), plus(middle, side, M), [8.; 2]) {
                    let [r, g, b, a] = self.tone(true, 0.75 * there);
                    out.extend(patch(camera, places, lying(sprites::cell(STREAK)), SHEET, [r, g, b], [a; 4], self.adds, 12.));
                }
            }
        }
    }
}
