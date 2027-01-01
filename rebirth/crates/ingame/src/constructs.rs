//! What a Lantern makes out of light (`lantern`): solid things, as triangles, made here when they are first wanted. Nobody needs a file.
//!
//! Each of them looks along its first way, has its left along the second and its top along the third, in centimeters. A corner also
//! knows how far it is from the edges of its face, for the bright lines there, and how far along the whole thing it is: it is drawn from
//! its beginning to its end when it appears.
use std::f32::consts::TAU;
use std::sync::OnceLock;

pub type Vector = [f32; 3];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    Fist,
    Hammer,
    Gun,
    /// The barrels of the gun, which turn.
    Barrels,
    Link,
    Hand,
    Cage,
    Lantern,
    Plate,
    Jet,
    Engine,
    Wheels,
    Wagon,
    Ring,
}

pub const ALL: [Shape; 14] = [Shape::Fist, Shape::Hammer, Shape::Gun, Shape::Barrels, Shape::Link, Shape::Hand, Shape::Cage, Shape::Lantern, Shape::Plate, Shape::Jet, Shape::Engine, Shape::Wheels, Shape::Wagon, Shape::Ring];

#[derive(Clone, Copy)]
pub struct Corner {
    pub at: Vector,
    pub looks: Vector,
    /// Where on its face it is, and how large that is: a line of light runs where one of them is at its end. `NONE`: no line that way.
    pub face: [f32; 2],
    pub wide: [f32; 2],
    pub along: f32,
}

const NONE: f32 = 4000.;

pub type Mesh = Vec<[Corner; 3]>;

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}
fn dot(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| a[n] * b[n]).sum()
}
fn cross(a: Vector, b: Vector) -> Vector {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn long(a: Vector) -> f32 {
    dot(a, a).sqrt()
}
fn one(a: Vector) -> Vector {
    let far = long(a).max(1e-5);
    a.map(|part| part / far)
}

const X: Vector = [1., 0., 0.];
const Y: Vector = [0., 1., 0.];
const Z: Vector = [0., 0., 1.];

#[derive(Default)]
struct Made(Mesh);

impl Made {
    /// Three corners; they look where they are said to, whichever way around they are told.
    fn three(&mut self, corners: [(Vector, Vector, [f32; 2]); 3], wide: [f32; 2]) {
        self.0.push(corners.map(|(at, looks, face)| Corner { at, looks, face, wide, along: 0. }));
    }

    /// A flat face with a line around it. In order around it; it looks away from `inside`.
    fn face(&mut self, c: [Vector; 4], inside: Vector) {
        let mut looks = one(cross(plus(c[1], c[0], -1.), plus(c[3], c[0], -1.)));
        if dot(looks, plus(c[0], inside, -1.)) < 0. {
            looks = looks.map(|part| -part);
        }
        let (wide, high) = (0.5 * (long(plus(c[1], c[0], -1.)) + long(plus(c[2], c[3], -1.))), 0.5 * (long(plus(c[3], c[0], -1.)) + long(plus(c[2], c[1], -1.))));
        let at = [[0., 0.], [wide, 0.], [wide, high], [0., high]];
        for [a, b, d] in [[0, 1, 2], [0, 2, 3]] {
            self.three([a, b, d].map(|n: usize| (c[n], looks, at[n])), [wide, high]);
        }
    }

    /// A box with sharp edges.
    fn block(&mut self, middle: Vector, half: Vector) {
        let at = |x: f32, y: f32, z: f32| plus(middle, [x * half[0], y * half[1], z * half[2]], 1.);
        for side in [-1., 1.] {
            self.face([at(side, -1., -1.), at(side, 1., -1.), at(side, 1., 1.), at(side, -1., 1.)], middle);
            self.face([at(-1., side, -1.), at(1., side, -1.), at(1., side, 1.), at(-1., side, 1.)], middle);
            self.face([at(-1., -1., side), at(1., -1., side), at(1., 1., side), at(-1., 1., side)], middle);
        }
    }

    /// A box with round edges, standing on those three ways.
    fn soft(&mut self, middle: Vector, half: Vector, round: f32, ways: [Vector; 3]) {
        let inner = half.map(|part| (part - round).max(0.));
        let put = |local: Vector| {
            let near: Vector = std::array::from_fn(|n| local[n].clamp(-inner[n], inner[n]));
            let looks = one(plus(local, near, -1.));
            let place = plus(near, looks, round);
            let turned = |v: Vector| plus(plus(ways[0].map(|part| part * v[0]), ways[1], v[1]), ways[2], v[2]);
            (plus(middle, turned(place), 1.), turned(looks))
        };
        for axis in 0..3 {
            let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
            // What is very round has one step more at its edges.
            let steps = |n: usize| if round >= 9. { vec![-half[n], -inner[n] - 0.45 * round, -inner[n], inner[n], inner[n] + 0.45 * round, half[n]] } else { vec![-half[n], -inner[n], inner[n], half[n]] };
            let (bs, cs) = (steps(b), steps(c));
            for side in [-1., 1.] {
                for m in 0..bs.len() - 1 {
                    for k in 0..cs.len() - 1 {
                        let corner = |p: f32, q: f32| {
                            let mut local = [0.; 3];
                            (local[axis], local[b], local[c]) = (side * half[axis], p, q);
                            let (at, looks) = put(local);
                            (at, looks, [0.5 * NONE; 2])
                        };
                        let all = [corner(bs[m], cs[k]), corner(bs[m + 1], cs[k]), corner(bs[m + 1], cs[k + 1]), corner(bs[m], cs[k + 1])];
                        for three in [[0, 1, 2], [0, 2, 3]] {
                            self.three(three.map(|n: usize| all[n]), [NONE; 2]);
                        }
                    }
                }
            }
        }
    }

    /// Something round: how wide it is at each place along a way, with a line wherever `lines` says so (every ring of it, or none).
    fn turned(&mut self, from: Vector, way: Vector, profile: &[(f32, f32)], around: usize, lines: bool) {
        let side = one(if way[2].abs() > 0.9 { X } else { cross(Z, way) });
        let up = cross(way, side);
        for two in profile.windows(2) {
            let ((r0, h0), (r1, h1)) = (two[0], two[1]);
            let tall = ((r1 - r0).powi(2) + (h1 - h0).powi(2)).sqrt();
            if tall < 1e-3 {
                continue;
            }
            // Which way it looks, in the plane of its profile.
            let (out, on) = ((h1 - h0) / tall, -(r1 - r0) / tall);
            for n in 0..around {
                let ring = |n: usize| {
                    let (s, c) = (n as f32 / around as f32 * TAU).sin_cos();
                    plus(side.map(|part| part * c), up, s)
                };
                let (a, b) = (ring(n), ring(n + 1));
                let at = |way_: Vector, r: f32, h: f32| plus(plus(from, way, h), way_, r);
                let looks = |way_: Vector| one(plus(way_.map(|part| part * out), way, on));
                let face = |v: f32| [0.5 * NONE, if lines { v } else { 0.5 * NONE }];
                let wide = [NONE, if lines { tall } else { NONE }];
                let all = [(at(a, r0, h0), looks(a), face(0.)), (at(b, r0, h0), looks(b), face(0.)), (at(b, r1, h1), looks(b), face(tall)), (at(a, r1, h1), looks(a), face(tall))];
                if r0 > 1e-3 {
                    self.three([all[0], all[1], all[2]], wide);
                }
                if r1 > 1e-3 {
                    self.three([all[0], all[2], all[3]], wide);
                }
            }
        }
    }

    /// A rod, closed at both ends.
    fn rod(&mut self, from: Vector, to: Vector, thick: f32, around: usize, lines: bool) {
        let far = long(plus(to, from, -1.));
        self.turned(from, one(plus(to, from, -1.)), &[(0., 0.), (thick, 0.), (thick, far), (0., far)], around, lines);
    }

    /// A rope along those places. `closed`: it comes back to where it began.
    fn rope(&mut self, places: &[Vector], thick: f32, around: usize, closed: bool) {
        let count = places.len();
        let at = |n: isize| if closed { places[n.rem_euclid(count as isize) as usize] } else { places[n.clamp(0, count as isize - 1) as usize] };
        let middle = places.iter().fold([0.; 3], |sum, place| plus(sum, *place, 1. / count as f32));
        let ring = |n: isize| -> Vec<(Vector, Vector)> {
            let way = one(plus(at(n + 1), at(n - 1), -1.));
            let mut out = plus(at(n), middle, -1.);
            out = plus(out, way, -dot(out, way));
            let out = one(if long(out) < 1e-2 { cross(way, if way[2].abs() > 0.9 { X } else { Z }) } else { out });
            let up = cross(way, out);
            (0..=around).map(|k| {
                let (s, c) = (k as f32 / around as f32 * TAU).sin_cos();
                let looks = plus(out.map(|part| part * c), up, s);
                (plus(at(n), looks, thick), looks)
            }).collect()
        };
        for n in 0..if closed { count } else { count - 1 } as isize {
            let (a, b) = (ring(n), ring(n + 1));
            for k in 0..around {
                let all = [a[k], a[k + 1], b[k + 1], b[k]].map(|one| (one.0, one.1, [0.5 * NONE; 2]));
                self.three([all[0], all[1], all[2]], [NONE; 2]);
                self.three([all[0], all[2], all[3]], [NONE; 2]);
            }
        }
    }

    /// A ring around a way.
    fn ring(&mut self, middle: Vector, way: Vector, large: f32, thick: f32, steps: usize) {
        let side = one(if way[2].abs() > 0.9 { X } else { cross(Z, way) });
        let up = cross(way, side);
        let places: Vec<Vector> = (0..steps).map(|n| {
            let (s, c) = (n as f32 / steps as f32 * TAU).sin_cos();
            plus(plus(middle, side, large * c), up, large * s)
        }).collect();
        self.rope(&places, thick, 6, true);
    }

    /// A flat plate with that outline, so thick, with a line around it. The outline has no dents.
    fn plate(&mut self, outline: &[Vector], thick: Vector) {
        let count = outline.len();
        let middle = outline.iter().fold([0.; 3], |sum, place| plus(sum, *place, 1. / count as f32));
        for n in 0..count {
            let (a, b) = (outline[n], outline[(n + 1) % count]);
            for side in [-1., 1.] {
                let (a, b, c) = (plus(a, thick, side), plus(b, thick, side), plus(middle, thick, side));
                let edge = one(plus(b, a, -1.));
                let from = plus(c, a, -1.);
                let inner = long(plus(from, edge, -dot(from, edge)));
                let looks = one(thick.map(|part| part * side));
                self.three([(a, looks, [0., 0.5 * NONE]), (b, looks, [0., 0.5 * NONE]), (c, looks, [inner, 0.5 * NONE])], [NONE; 2]);
            }
            self.face([plus(a, thick, -1.), plus(b, thick, -1.), plus(b, thick, 1.), plus(a, thick, 1.)], middle);
        }
    }

    /// The sign of it: a ring between two bars, lying on something that looks that way.
    fn sign(&mut self, middle: Vector, looks: Vector, up: Vector, size: f32) {
        self.ring(middle, looks, 0.62 * size, 0.13 * size, 20);
        let side = cross(up, looks);
        for end in [-1., 1.] {
            let bar = plus(middle, up, end * 0.98 * size);
            self.soft(bar, [0.13 * size, 0.72 * size, 0.13 * size], 0.08 * size, [looks, side, up]);
        }
    }
}

fn fist() -> Made {
    let mut m = Made::default();
    let ways = [X, Y, Z];
    // The back of the hand, and the four fingers folded under it.
    m.soft([-24., 0., 4.], [32., 41., 20.], 13., ways);
    for (n, (y, size)) in [(-31.5, 0.93), (-10.5, 1.03), (10.5, 1.0), (31., 0.88)].into_iter().enumerate() {
        let down = if n == 3 { 1.5 } else { 0. };
        m.soft([13., y, 7. - down], [18. * size, 10.6, 14. * size], 7.5, ways);
        m.soft([17. * size, y, -15. - down], [12.5 * size, 10.2, 13.], 7., ways);
        m.soft([-4., y, -23. - down], [15., 9.6, 9.], 6., ways);
    }
    // The thumb lies across them.
    let over = one([0.35, -1., -0.05]);
    m.soft([-10., 41., -12.], [20., 11., 12.], 9., [one([1., 0.25, -0.2]), one([-0.25, 1., 0.]), Z]);
    m.soft([15., 22., -33.], [22., 9.5, 9.], 7.5, [over, one(cross(Z, over)), Z]);
    // The ring it came out of, and the cuff.
    m.ring([13., -10.5, 7.], X, 15.5, 2.6, 16);
    m.turned([-54., 0., 2.], [-1., 0., 0.], &[(27., 0.), (27., 14.), (36., 17.), (39., 26.), (36., 34.), (32., 38.), (34., 47.), (38., 49.), (38., 55.), (32., 57.), (0., 48.)], 20, true);
    m
}

fn hammer() -> Made {
    let mut m = Made::default();
    m.rod([-34., 0., 0.], [226., 0., 0.], 5.6, 12, false);
    for n in 0..5 {
        m.ring([-16. + 15. * n as f32, 0., 0.], X, 6.4, 1.8, 12);
    }
    m.turned([-48., 0., 0.], X, &[(0., 0.), (9., 4.), (11., 10.), (7., 17.), (5., 20.)], 12, true);
    // The head: a block between two heavier plates.
    m.turned([196., 0., 0.], X, &[(8., 0.), (15., 10.), (15., 22.)], 14, true);
    m.soft([254., 0., 0.], [35., 33., 60.], 9., [X, Y, Z]);
    for end in [-1., 1.] {
        m.block([254., 0., end * 52.], [39., 37., 4.]);
        m.soft([254., 0., end * 74.], [43., 41., 17.], 7., [X, Y, Z]);
        m.sign([254., end * 34., 0.], [0., end, 0.], X, 19.);
    }
    m.turned([288., 0., 0.], X, &[(20., 0.), (14., 9.), (0., 30.)], 4, true);
    m
}

fn gun() -> Made {
    let mut m = Made::default();
    m.soft([-8., 0., 0.], [42., 21., 23.], 7., [X, Y, Z]);
    m.turned([32., 0., 0.], X, &[(20., 0.), (27., 4.), (27., 20.), (20., 25.)], 18, true);
    // What it eats from: a drum on its side, and a belt.
    m.turned([-12., 24., -14.], Y, &[(0., 0.), (27., 0.), (27., 26.), (0., 26.)], 18, true);
    for n in 0..7 {
        let turn = 0.5 + n as f32 * 0.23;
        m.block([8. + 3. * n as f32, 26. - 4. * n as f32, 12. + 20. * turn.sin()], [2.2, 9., 3.2]);
    }
    m.block([-22., 0., 31.], [20., 3.5, 8.]);
    m.ring([-60., 0., 0.], Y, 15., 3.6, 16);
    m.sign([-10., -22., 0.], [0., -1., 0.], Z, 11.);
    m
}

fn barrels() -> Made {
    let mut m = Made::default();
    for n in 0..6 {
        let (s, c) = (n as f32 / 6. * TAU).sin_cos();
        m.turned([46., 15. * c, 15. * s], X, &[(4.6, 0.), (4.6, 104.), (6.2, 106.), (6.2, 116.), (2.6, 116.), (2.6, 100.)], 8, false);
    }
    for at in [70., 112., 146.] {
        m.turned([at, 0., 0.], X, &[(0., 0.), (22.5, 0.), (22.5, 5.), (0., 5.)], 18, true);
    }
    m.rod([40., 0., 0.], [150., 0., 0.], 4., 8, false);
    m
}

fn link() -> Made {
    let mut m = Made::default();
    let places: Vec<Vector> = (0..16).map(|n| {
        let (s, c) = (n as f32 / 16. * TAU).sin_cos();
        [5. * c.signum() * c.abs().sqrt().min(1.) + 6.5 * c, 7. * s, 0.]
    }).collect();
    m.rope(&places, 2.5, 7, true);
    m
}

/// An open hand that reaches ahead and grasps.
fn hand() -> Made {
    let mut m = Made::default();
    m.soft([-22., 0., 0.], [26., 34., 11.], 9., [X, Y, Z]);
    for (n, y) in [-25., -8.5, 8.5, 25.].into_iter().enumerate() {
        let size = [0.94, 1.04, 1., 0.82][n];
        let out = 0.10 * (n as f32 - 1.5);
        let (a, b, c) = (one([1., out, 0.28]), one([1., out, -0.35]), one([0.55, 0.6 * out, -1.]));
        let knuckle = [2., y, 1.];
        let (two, three) = (plus(knuckle, a, 27. * size), plus(plus(knuckle, a, 27. * size), b, 24. * size));
        for (from, way, half, thick) in [(knuckle, a, 16., 8.4), (two, b, 14.5, 7.8), (three, c, 12., 7.)] {
            m.soft(plus(from, way, half * size - 2.), [half * size, thick, thick], thick * 0.72, [way, one(cross(Z, way)), cross(way, one(cross(Z, way)))]);
        }
    }
    for (from, way, half) in [([-26., 32., -3.], one([0.75, 0.8, -0.15]), 17.), ([-4., 55., -7.], one([1., -0.1, -0.5]), 15.)] {
        m.soft(plus(from, way, half), [half, 9., 9.], 6.5, [way, one(cross(Z, way)), cross(way, one(cross(Z, way)))]);
    }
    m.turned([-44., 0., 0.], [-1., 0., 0.], &[(20., 0.), (28., 4.), (28., 14.), (17., 20.), (0., 34.)], 18, true);
    m
}

/// A prison like the lamp of a lantern, its place is its middle on the ground.
fn cage() -> Made {
    let mut m = Made::default();
    m.turned([0.; 3], Z, &[(0., 0.), (104., 0.), (104., 8.), (92., 12.), (92., 18.), (78., 20.), (0., 20.)], 28, true);
    for n in 0..10 {
        let (s, c) = (n as f32 / 10. * TAU).sin_cos();
        let places: Vec<Vector> = (0..=8).map(|k| {
            let t = k as f32 / 8.;
            let r = 82. + 15. * (t * std::f32::consts::PI).sin() - 22. * t * t;
            [r * c, r * s, 16. + 196. * t]
        }).collect();
        m.rope(&places, 3.6, 7, false);
    }
    for (high, large) in [(80., 95.), (150., 88.)] {
        m.ring([0., 0., high], Z, large, 3., 30);
    }
    m.turned([0., 0., 210.], Z, &[(72., 0.), (72., 7.), (62., 13.), (44., 26.), (20., 36.), (13., 38.), (13., 46.), (0., 48.)], 28, true);
    m.ring([0., 0., 270.], Y, 14., 3.4, 18);
    m
}

/// The battery a Lantern's ring drinks from: its place is the middle of its foot.
fn lantern() -> Made {
    let mut m = Made::default();
    m.turned([0.; 3], Z, &[(0., 0.), (41., 0.), (43., 5.), (40., 12.), (31., 17.), (29., 24.), (33., 28.)], 24, true);
    m.turned([0., 0., 30.], Z, &[(30., 0.), (34., 12.), (35., 30.), (34., 48.), (30., 60.)], 24, false);
    m.turned([0., 0., 90.], Z, &[(33., 0.), (36., 4.), (33., 11.), (25., 19.), (15., 24.), (11., 26.), (11., 32.), (0., 34.)], 24, true);
    for side in [-1., 1.] {
        m.block([0., side * 37., 60.], [5., 3., 32.]);
        m.sign([side * 34., 0., 60.], [side, 0., 0.], Z, 15.);
    }
    let places: Vec<Vector> = (0..=14).map(|k| {
        let (s, c) = (k as f32 / 14. * std::f32::consts::PI).sin_cos();
        [0., 34. * c, 100. + 52. * s]
    }).collect();
    m.rope(&places, 3.4, 8, false);
    m
}

/// The ring on a finger, which goes through it ahead; on its top is the seal with the sign. It is drawn many times smaller than all the
/// rest, so its lines are told as if it were larger: otherwise it would be nothing but a line.
fn band() -> Made {
    let mut m = Made::default();
    m.ring([0.; 3], X, 1.22, 0.30, 24);
    // It gets wider towards the seal.
    for side in [-1., 1.] {
        m.soft([0., side * 0.62, 1.16], [0.42, 0.34, 0.26], 0.12, [X, Y, Z]);
    }
    m.turned([0., 0., 1.25], Z, &[(0.62, 0.), (0.86, 0.12), (0.90, 0.34), (0.76, 0.46), (0., 0.46)], 18, true);
    m.sign([0., 0., 1.74], Z, X, 0.46);
    for corner in m.0.iter_mut().flatten() {
        for n in 0..2 {
            if corner.wide[n] < NONE {
                (corner.face[n], corner.wide[n]) = (corner.face[n] * 14., corner.wide[n] * 14.);
            }
        }
    }
    m
}

/// A shield with six corners. It looks ahead.
fn plate() -> Made {
    let mut m = Made::default();
    let outline = |size: f32, x: f32| -> Vec<Vector> {
        (0..6).map(|n| {
            let (s, c) = ((n as f32 + 0.5) / 6. * TAU).sin_cos();
            [x, 0.86 * size * c, size * s]
        }).collect()
    };
    m.plate(&outline(46., 0.), [2.6, 0., 0.]);
    m.plate(&outline(34., 3.5), [2., 0., 0.]);
    m.sign([7., 0., 0.], X, Z, 15.);
    m
}

fn jet() -> Made {
    let mut m = Made::default();
    m.turned([-150., 0., 0.], X, &[(0., 6.), (15., 6.), (20., 0.), (22., 30.), (25., 90.), (25., 170.), (19., 230.), (9., 285.), (0., 318.)], 14, false);
    m.soft([62., 0., 20.], [36., 11.5, 12.], 11., [X, Y, Z]);
    for side in [-1., 1.] {
        m.plate(&[[36., side * 20., -2.], [-52., side * 150., -2.], [-84., side * 150., -2.], [-78., side * 20., -2.]], [0., 0., 2.6]);
        m.plate(&[[-94., side * 17., 2.], [-132., side * 68., 2.], [-152., side * 68., 2.], [-144., side * 17., 2.]], [0., 0., 2.2]);
        m.plate(&[[-82., side * 14., 20.], [-128., side * 30., 76.], [-150., side * 30., 76.], [-142., side * 14., 20.]], [0., 1.8, 0.6]);
        m.rod([-98., side * 96., -14.], [-10., side * 96., -14.], 6.5, 9, true);
        m.soft([18., side * 27., -3.], [36., 9., 12.], 5., [X, Y, Z]);
    }
    m
}

/// A steam engine. Its place is on the rails, under its middle.
fn engine() -> Made {
    let mut m = Made::default();
    m.block([0., 0., 84.], [228., 58., 12.]);
    m.turned([-60., 0., 172.], X, &[(0., 0.), (70., 0.), (70., 60.), (72., 62.), (72., 70.), (70., 72.), (70., 150.), (72., 152.), (72., 160.), (70., 162.), (70., 220.), (76., 224.), (76., 262.), (62., 272.), (0., 276.)], 26, true);
    m.ring([218., 0., 172.], X, 50., 3.6, 26);
    m.sign([218., 0., 172.], X, Z, 27.);
    // Its chimney, its domes, its lamp.
    m.turned([168., 0., 232.], Z, &[(20., 0.), (18., 40.), (24., 62.), (36., 84.), (36., 92.), (22., 92.), (18., 60.)], 18, true);
    m.turned([82., 0., 232.], Z, &[(26., 0.), (26., 22.), (20., 34.), (8., 41.), (0., 42.)], 18, true);
    m.turned([14., 0., 232.], Z, &[(20., 0.), (20., 18.), (14., 28.), (0., 33.)], 16, true);
    m.turned([196., 0., 262.], X, &[(0., 0.), (18., 0.), (20., 26.), (0., 27.)], 16, true);
    // Where its driver would be.
    for side in [-1., 1.] {
        m.face([[-216., side * 76., 96.], [-64., side * 76., 96.], [-64., side * 76., 190.], [-216., side * 76., 190.]], [-140., 0., 190.]);
        for x in [-216., -148., -80.] {
            m.block([x + 8., side * 76., 226.], [8., 3., 36.]);
        }
        m.rod([-58., side * 77., 196.], [196., side * 77., 196.], 2.4, 7, false);
        m.turned([150., side * 72., 60.], X, &[(0., 0.), (21., 0.), (21., 62.), (0., 62.)], 14, true);
        for n in 0..3 {
            m.block([-46. + 30. * n as f32, side * 66., 60. - 14. * n as f32 + 14.], [13., 10., 2.5]);
        }
    }
    m.face([[-66., -76., 96.], [-66., 76., 96.], [-66., 76., 262.], [-66., -76., 262.]], [-140., 0., 180.]);
    m.face([[-216., -76., 96.], [-216., 76., 96.], [-216., 76., 190.], [-216., -76., 190.]], [-140., 0., 180.]);
    m.block([-140., 0., 268.], [92., 88., 6.]);
    // What clears the way.
    for n in 0..7 {
        let y = -54. + 18. * n as f32;
        m.rod([232., y, 84.], [304. - 0.9 * y.abs(), 0.42 * y, 16.], 4., 7, false);
    }
    m.block([236., 0., 84.], [8., 70., 11.]);
    m.plate(&[[240., -62., 12.], [240., 62., 12.], [308., 14., 12.], [308., -14., 12.]], [0., 0., 3.]);
    m
}

/// One pair of its wheels, on their axle.
fn wheels() -> Made {
    let mut m = Made::default();
    m.rod([0., -66., 0.], [0., 66., 0.], 6., 9, false);
    for side in [-1., 1.] {
        let middle = [0., side * 62., 0.];
        m.ring(middle, Y, 41., 5.5, 24);
        m.turned([0., side * 62. - 7., 0.], Y, &[(0., 0.), (12., 0.), (12., 14.), (0., 14.)], 12, true);
        for n in 0..8 {
            let (s, c) = (n as f32 / 8. * TAU).sin_cos();
            m.rod(plus(middle, [c, 0., s], 9.), plus(middle, [c, 0., s], 39.), 2.6, 6, false);
        }
    }
    m
}

fn wagon() -> Made {
    let mut m = Made::default();
    m.block([0., 0., 84.], [226., 72., 11.]);
    for side in [-1., 1.] {
        m.face([[-218., side * 74., 96.], [218., side * 74., 96.], [218., side * 74., 158.], [-218., side * 74., 158.]], [0., 0., 158.]);
        for n in 0..8 {
            m.block([-212. + 60.5 * n as f32, side * 74., 194.], [7., 3., 36.]);
        }
        m.face([[-218., side * 74., 230.], [218., side * 74., 230.], [218., side * 74., 250.], [-218., side * 74., 250.]], [0., 0., 240.]);
        m.face([[side * 218., -74., 96.], [side * 218., 74., 96.], [side * 218., 74., 250.], [side * 218., -74., 250.]], [0., 0., 170.]);
        m.face([[-226., side * 80., 250.], [226., side * 80., 250.], [226., side * 40., 278.], [-226., side * 40., 278.]], [0., 0., 200.]);
    }
    m.face([[-226., -40., 278.], [226., -40., 278.], [226., 40., 278.], [-226., 40., 278.]], [0., 0., 200.]);
    m.rod([-246., 0., 84.], [-226., 0., 84.], 8., 8, true);
    m.rod([226., 0., 84.], [246., 0., 84.], 8., 8, true);
    m
}

/// The triangles of one of them.
pub fn of(shape: Shape) -> &'static Mesh {
    static MADE: [OnceLock<Mesh>; ALL.len()] = [const { OnceLock::new() }; ALL.len()];
    MADE[shape as usize].get_or_init(|| {
        let Made(mut mesh) = match shape {
            Shape::Fist => fist(),
            Shape::Hammer => hammer(),
            Shape::Gun => gun(),
            Shape::Barrels => barrels(),
            Shape::Link => link(),
            Shape::Hand => hand(),
            Shape::Cage => cage(),
            Shape::Lantern => lantern(),
            Shape::Plate => plate(),
            Shape::Jet => jet(),
            Shape::Engine => engine(),
            Shape::Wheels => wheels(),
            Shape::Wagon => wagon(),
            Shape::Ring => band(),
        };
        // What stands grows from the ground up, everything else from its back to its front.
        let along = usize::from(matches!(shape, Shape::Cage | Shape::Lantern)) * 2;
        let all = || mesh.iter().flatten().map(|corner| corner.at[along]);
        let (low, high) = (all().fold(f32::MAX, f32::min), all().fold(f32::MIN, f32::max));
        mesh.iter_mut().flatten().for_each(|corner| {
            corner.along = (corner.at[along] - low) / (high - low).max(1.);
            corner.looks = one(corner.looks);
        });
        mesh
    })
}

/// Makes all of them, aside of everything else, so that the first one doesn't make the game wait.
pub fn begin() {
    static BEGAN: std::sync::Once = std::sync::Once::new();
    BEGAN.call_once(|| {
        let _ = std::thread::Builder::new().name("constructs".into()).spawn(|| {
            for shape in ALL {
                of(shape);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_of_them_is_whole() {
        for shape in ALL {
            let mesh = of(shape);
            println!("{shape:?}: {} triangles", mesh.len());
            assert!((60..5200).contains(&mesh.len()), "{shape:?}: {}", mesh.len());
            for corner in mesh.iter().flatten() {
                assert!(corner.at.iter().chain(&corner.looks).chain(&corner.face).all(|part| part.is_finite()) && corner.at.iter().all(|part| part.abs() < 340.), "{shape:?} {:?}", corner.at);
                assert!((long(corner.looks) - 1.).abs() < 0.02 && (0. ..=1.).contains(&corner.along), "{shape:?} {:?}", corner.looks);
            }
        }
    }
}
