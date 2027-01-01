//! Cars in the streets of the two cities. Where they drive says the server (`traffic.rs` there); what they look like is made here, out of
//! nothing: DCUO's own are for far away only. They are drawn over the picture, hidden by whatever is before them, as the surfboards are.
use crate::shade::Camera;
use crate::sprites::Corner;
use serde_json::Value;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{Mutex, OnceLock};

type Vector = [f32; 3];

/// What a surface is, for the shader (`ps_car`).
const PAINT: f32 = 0.;
const CABIN: f32 = 1.;
const WHEEL: f32 = 2.;
const LAMPS: f32 = 3.;
const REAR: f32 = 4.;
const SHADOW: f32 = 5.;
const SHINES: f32 = 6.;
const DARK: f32 = 7.;
const SIGN: f32 = 8.;
/// Paint again, but darker: the boards of a crate. Only known here.
const WOOD: f32 = -1.;
/// Points around a ring, and around a wheel.
/// From this kind on they are things on the sidewalk, no cars.
const THINGS: usize = 5;
/// All sides of a box, as axis and end: the four around it, then below and above.
const ROUNDABOUT: [(usize, bool); 6] = [(0, false), (0, true), (1, false), (1, true), (2, false), (2, true)];
/// Where on a car's paint no lines of doors are.
const PLAIN: [f32; 2] = [400., 60.];
const AROUND: usize = 16;
const ROUND: usize = 14;
/// So far away, in the game's units, nobody sees them any more, and there they begin to come.
const FAR: (f32, f32) = (17_500., 21_500.);
/// Milliseconds without a word after which there are none.
const FRESH: u64 = 1500;
/// Ordinary ones, as light: silver, white, black, grey, blue, red, dark green, beige, wine, navy, petrol, graphite.
const INKS: [Vector; 12] = [
    [0.42, 0.44, 0.47], [0.78, 0.78, 0.76], [0.012, 0.012, 0.015], [0.13, 0.14, 0.15], [0.03, 0.10, 0.34], [0.42, 0.02, 0.02], [0.02, 0.10, 0.06], [0.50, 0.42, 0.30], [0.16, 0.01, 0.03], [0.01, 0.02, 0.09], [0.02, 0.16, 0.20], [0.05, 0.055, 0.06],
];

#[derive(Clone, Copy)]
struct Point {
    /// Centimeters: ahead, to the side, up.
    at: Vector,
    looks: Vector,
    uv: [f32; 2],
    /// How far to the side, as a share of the half width there.
    side: f32,
}

/// Triangles of one kind, from the lowest to what stands on it: drawn in that order nothing needs to know what hides what.
struct Part {
    what: f32,
    more: f32,
    faces: Vec<[Point; 3]>,
}

struct Shape {
    parts: Vec<Part>,
    /// Where its wheels are.
    wheels: Vec<Vector>,
    round: f32,
    half: [f32; 2],
    high: f32,
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

fn dot(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| a[n] * b[n]).sum()
}

fn cross(a: Vector, b: Vector) -> Vector {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: Vector) -> Vector {
    let long = dot(a, a).sqrt().max(1e-5);
    a.map(|part| part / long)
}

/// A point of a rounded box of half the size one.
fn rounded(n: usize, sharp: f32) -> [f32; 2] {
    let (s, c) = (n as f32 / AROUND as f32 * TAU + TAU / (2 * AROUND) as f32).sin_cos();
    [c, s].map(|part| part.signum() * part.abs().powf(sharp))
}

/// Skin over rings of points, each as many; `closed`: with a lid on both ends. What lies outside is where the points go round against the clock
/// for whoever looks along the rings.
fn skin(rings: &[Vec<(Vector, [f32; 2], f32)>], outside: impl Fn(Vector) -> Vector) -> Vec<[Point; 3]> {
    let many = rings[0].len();
    let point = |r: usize, n: usize| {
        let (at, uv, side) = rings[r][n % many];
        let (before, after) = (rings[r.saturating_sub(1)][n % many].0, rings[(r + 1).min(rings.len() - 1)][n % many].0);
        let looks = unit(cross(plus(rings[r][(n + 1) % many].0, rings[r][(n + many - 1) % many].0, -1.), plus(after, before, -1.)));
        Point { at, looks: if dot(looks, outside(at)) < 0. { looks.map(|part| -part) } else { looks }, uv, side }
    };
    let mut out = Vec::new();
    for r in 0..rings.len() - 1 {
        for n in 0..many {
            let four = [point(r, n), point(r, n + 1), point(r + 1, n + 1), point(r + 1, n)];
            out.extend([[four[0], four[1], four[2]], [four[0], four[2], four[3]]]);
        }
    }
    for (r, other) in [(0, 1), (rings.len() - 1, rings.len() - 2)] {
        let middle = |r: usize| rings[r].iter().fold([0.; 3], |sum, one| plus(sum, one.0, 1. / many as f32));
        let looks = unit(plus(middle(r), middle(other), -1.));
        let flat = |n: usize| { let (at, uv, side) = rings[r][n % many]; Point { at, looks, uv, side } };
        let uv = [0, 1].map(|k| rings[r].iter().map(|one| one.1[k]).sum::<f32>() / many as f32);
        out.extend((0..many).map(|n| [Point { at: middle(r), looks, uv, side: 0. }, flat(n), flat(n + 1)]));
    }
    out
}

/// A body out of pieces across: how far ahead, half as wide, from how high to how high.
fn body(some: &[[f32; 4]]) -> Vec<[Point; 3]> {
    let rings: Vec<_> = some.iter().map(|[x, wide, low, top]| (0..AROUND).map(|n| {
        let [y, z] = rounded(n, 0.42);
        let at = [*x, y * wide, (low + top) / 2. + z * (top - low) / 2.];
        (at, [at[0], at[2]], y)
    }).collect()).collect();
    skin(&rings, |at| [0., at[1], at[2] - 60.])
}

/// What one sits in, out of pieces up: how high, from how far back to how far ahead, half as wide, and how far up the windows it is (0 to 1).
fn cabin(some: &[[f32; 5]]) -> Vec<[Point; 3]> {
    let rings: Vec<_> = some.iter().map(|[z, back, front, wide, up]| (0..AROUND).map(|n| {
        let [x, y] = rounded(n, 0.34);
        ([(back + front) / 2. + x * (front - back) / 2., y * wide, *z], [0.5 + 0.5 * x, *up], y)
    }).collect()).collect();
    let middle = (some[0][1] + some[0][2]) / 2.;
    skin(&rings, move |at| [at[0] - middle, at[1], 0.01])
}

/// A box that is no more than four sides and a lid.
fn block(from: Vector, to: Vector) -> Vec<[Point; 3]> {
    let mut out = Vec::new();
    for axis in 0..3 {
        for (side, end) in [(-1., from), (1., to)] {
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let corner = |u: f32, v: f32| {
                let mut at = [0.; 3];
                (at[axis], at[a], at[b]) = (end[axis], from[a] + (to[a] - from[a]) * u, from[b] + (to[b] - from[b]) * v);
                let mut looks = [0.; 3];
                looks[axis] = side;
                Point { at, looks, uv: [u, v], side: 0. }
            };
            let [p, q, r, s] = [corner(0., 0.), corner(1., 0.), corner(1., 1.), corner(0., 1.)];
            out.extend([[p, q, r], [p, r, s]]);
        }
    }
    out
}

/// A lamp on both sides of its nose or its tail.
fn lamps(x: f32, looks: f32, sides: [f32; 2], up: [f32; 2]) -> Vec<[Point; 3]> {
    [-1., 1.].into_iter().flat_map(|side: f32| {
        let corner = |u: f32, v: f32| Point { at: [x - looks * u * 5., side * (sides[0] + (sides[1] - sides[0]) * u), up[0] + (up[1] - up[0]) * v], looks: unit([looks, side * 0.25 * u, 0.1]), uv: [u * 2. - 1., v * 2. - 1.], side };
        let [p, q, r, s] = [corner(0., 0.), corner(1., 0.), corner(1., 1.), corner(0., 1.)];
        [[p, q, r], [p, r, s]]
    }).collect()
}

/// What is upright and round, out of rings: how high, and how wide there.
fn turned(some: &[[f32; 2]]) -> Vec<[Point; 3]> {
    let rings: Vec<_> = some.iter().map(|[z, wide]| (0..ROUND).map(|n| {
        let (s, c) = (n as f32 / ROUND as f32 * TAU).sin_cos();
        ([c * wide, s * wide, *z], PLAIN, 0.)
    }).collect()).collect();
    skin(&rings, |at| [at[0], at[1], 0.01])
}

/// A box in one plain colour.
fn plain(from: Vector, to: Vector) -> Vec<[Point; 3]> {
    let mut faces = block(from, to);
    faces.iter_mut().flatten().for_each(|point| point.uv = PLAIN);
    faces
}

/// Painted onto the sides of such a box, a little out from it: from where to where on each, as shares of the side (along, up). `on`: which
/// sides, as axis and end.
fn onto(from: Vector, to: Vector, on: &[(usize, bool)], what: &[[f32; 4]]) -> Vec<[Point; 3]> {
    let faces = plain(from, to);
    on.iter().flat_map(|(axis, end)| {
        let at = (axis * 2 + usize::from(*end)) * 2;
        let (one, other) = (faces[at], faces[at + 1]);
        // `block` has the first axis of a side before the second; what is up is always the last one.
        let (p, q, s) = (one[0], one[1], other[2]);
        let (along, up) = if *axis == 0 || *axis == 2 { (q, s) } else { (s, q) };
        what.iter().flat_map(move |[a, b, c, d]| {
            let corner = |u: f32, v: f32| Point { at: plus(plus(plus(p.at, plus(along.at, p.at, -1.), u), plus(up.at, p.at, -1.), v), p.looks, 0.6), ..p };
            let [k, l, m, n] = [corner(*a, *c), corner(*b, *c), corner(*b, *d), corner(*a, *d)];
            [[k, l, m], [k, m, n]]
        }).collect::<Vec<_>>()
    }).collect()
}

fn shapes() -> &'static [Shape; 10] {
    static SHAPES: OnceLock<[Shape; 10]> = OnceLock::new();
    SHAPES.get_or_init(|| {
        let part = |what: f32, more: f32, faces: Vec<[Point; 3]>| Part { what, more, faces };
        let wheels = |x: [f32; 2], y: f32, round: f32| [[x[0], -y, round], [x[0], y, round], [x[1], -y, round], [x[1], y, round]].to_vec();
        let low = [[-229., 74., 44., 78.], [-224., 85., 33., 90.], [-195., 90., 26., 95.], [-100., 92., 23., 95.], [0., 92.5, 23., 93.], [90., 92., 23., 91.], [160., 90., 25., 86.], [208., 86., 29., 77.], [225., 77., 36., 67.]];
        let sedan = || vec![part(PAINT, 0., body(&low)), part(CABIN, 2., cabin(&[[88., -178., 92., 84., 0.], [96., -168., 76., 82., 0.06], [121., -138., 26., 73., 0.60], [136., -112., -4., 65., 0.90], [143., -96., -16., 55., 1.05]])),
            part(LAMPS, 0., lamps(222., 1., [46., 78.], [56., 68.])), part(REAR, 0., lamps(-227., -1., [48., 80.], [66., 80.]))];
        let mut taxi = sedan();
        taxi.push(part(SIGN, 0., block([-64., -26., 142.], [-48., 26., 158.])));
        let suv = [[-238., 78., 46., 92.], [-233., 90., 36., 106.], [-195., 95., 32., 110.], [-60., 97., 30., 110.], [70., 97., 30., 108.], [160., 95., 32., 103.], [214., 91., 36., 95.], [234., 80., 44., 82.]];
        let van = [[-278., 92., 44., 112.], [-273., 99., 36., 120.], [-180., 102., 32., 122.], [0., 102., 32., 122.], [160., 101., 32., 120.], [240., 98., 34., 108.], [272., 88., 42., 90.]];
        let bus = [[-548., 116., 46., 130.], [-542., 122., 36., 136.], [-300., 125., 32., 138.], [0., 125., 32., 138.], [300., 125., 32., 138.], [540., 122., 36., 136.], [548., 114., 46., 130.]];
        [
            Shape { parts: sedan(), wheels: wheels([-142., 140.], 92.5, 33.), round: 33., half: [230., 93.], high: 143. },
            Shape { parts: taxi, wheels: wheels([-142., 140.], 92.5, 33.), round: 33., half: [230., 93.], high: 143. },
            Shape {
                parts: vec![part(PAINT, 0., body(&suv)), part(CABIN, 3., cabin(&[[102., -228., 92., 90., 0.], [112., -224., 78., 88., 0.06], [146., -212., 34., 80., 0.66], [166., -200., 8., 73., 0.92], [174., -186., -8., 62., 1.05]])), part(LAMPS, 0., lamps(231., 1., [50., 84.], [68., 84.])), part(REAR, 0., lamps(-236., -1., [66., 88.], [72., 100.]))],
                wheels: wheels([-146., 146.], 97., 38.), round: 38., half: [238., 97.], high: 174.,
            },
            Shape {
                parts: vec![part(PAINT, 0., body(&van)), part(CABIN, 1., cabin(&[[112., -272., 232., 100., 0.], [124., -271., 216., 99., 0.06], [170., -268., 166., 94., 0.66], [204., -264., 138., 88., 0.94], [214., -252., 118., 76., 1.05]])), part(LAMPS, 0., lamps(268., 1., [56., 92.], [66., 84.])), part(REAR, 0., lamps(-276., -1., [78., 96.], [74., 106.]))],
                wheels: wheels([-176., 184.], 102., 37.), round: 37., half: [278., 102.], high: 214.,
            },
            Shape {
                parts: vec![part(PAINT, 0., body(&bus)), part(CABIN, 8., cabin(&[[128., -544., 544., 123., 0.], [136., -544., 544., 123., 0.05], [236., -542., 540., 121., 0.86], [272., -538., 534., 118., 1.02], [290., -520., 516., 104., 1.1]])), part(LAMPS, 0., lamps(547., 1., [70., 108.], [62., 82.])), part(REAR, 0., lamps(-547., -1., [84., 110.], [70., 104.]))],
                wheels: wheels([-330., 380.], 125., 48.), round: 48., half: [548., 125.], high: 290.,
            },
            // A trash can with its lid, a cone with its white band, a crate with its boards, a newspaper box, a carton with its tape.
            Shape { parts: vec![part(DARK, 1., turned(&[[0., 27.], [7., 27.]])), part(PAINT, 0., turned(&[[7., 27.], [40., 29.], [84., 31.]])), part(DARK, 1., turned(&[[84., 33.], [91., 32.], [98., 20.]]))], wheels: Vec::new(), round: 0., half: [32., 32.], high: 98. },
            Shape { parts: vec![part(DARK, 1., plain([-22., -22., 0.], [22., 22., 4.])), part(PAINT, 0., turned(&[[4., 15.], [30., 10.5]])), part(LAMPS, 0., turned(&[[30., 10.5], [46., 7.6]])), part(PAINT, 0., turned(&[[46., 7.6], [73., 3.]]))], wheels: Vec::new(), round: 0., half: [22., 22.], high: 73. },
            Shape {
                parts: vec![part(PAINT, 0., plain([-41., -41., 0.], [41., 41., 80.])), part(WOOD, 0., onto([-41., -41., 0.], [41., 41., 80.], &ROUNDABOUT, &[[0., 1., 0., 0.13], [0., 1., 0.87, 1.], [0., 0.13, 0.13, 0.87], [0.87, 1., 0.13, 0.87], [0.13, 0.87, 0.45, 0.55]]))],
                wheels: Vec::new(), round: 0., half: [41., 41.], high: 80.,
            },
            Shape {
                parts: vec![part(PAINT, 0., plain([-24., -23., 0.], [24., 23., 114.])), part(DARK, 1., onto([-24., -23., 0.], [24., 23., 114.], &ROUNDABOUT[..4], &[[0., 1., 0., 0.16]])), part(LAMPS, 0., onto([-24., -23., 0.], [24., 23., 114.], &[(0, true)], &[[0.14, 0.86, 0.54, 0.86]])), part(DARK, 1., onto([-24., -23., 0.], [24., 23., 114.], &[(0, true)], &[[0.14, 0.86, 0.42, 0.48]]))],
                wheels: Vec::new(), round: 0., half: [24., 23.], high: 114.,
            },
            Shape { parts: vec![part(PAINT, 0., plain([-29., -24., 0.], [29., 24., 44.])), part(WOOD, 0., onto([-29., -24., 0.], [29., 24., 44.], &[(2, false), (2, true)], &[[0., 1., 0.43, 0.57]])), part(WOOD, 0., onto([-29., -24., 0.], [29., 24., 44.], &[(0, false), (0, true)], &[[0.43, 0.57, 0.7, 1.]]))], wheels: Vec::new(), round: 0., half: [29., 24.], high: 44. },
        ]
    })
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

/// The cars as the camera sees them, as triangles for the graphics card, the farthest first. `day`: how much light there is, 0 to 1.
pub fn shown(camera: &Camera, day: f32) -> Vec<Corner> {
    let Ok(mut all) = ALL.lock() else { return Vec::new() };
    let Some(all) = all.as_mut().filter(|all| now().saturating_sub(all.heard) < FRESH) else { return Vec::new() };
    all.goes_on(now());
    let mut some: Vec<(f32, Car)> = all.cars.values().map(|car| { let from = plus(car.at, camera.at, -1.); (dot(from, from).sqrt(), *car) }).filter(|one| one.0 < FAR.1).collect();
    some.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out = Vec::new();
    for (far, car) in some {
        draws(&car, camera, far, day, &mut out);
    }
    out
}

fn draws(car: &Car, camera: &Camera, far: f32, day: f32, out: &mut Vec<Corner>) {
    let shape = &shapes()[car.kind];
    let there = car.there.min(car.came).min((FAR.1 - far) / (FAR.1 - FAR.0)).clamp(0., 1.) * 0.98;
    let ((s, c), (up, level)) = (car.yaw.sin_cos(), car.climbs.sin_cos());
    let (ahead, side) = ([c * level, s * level, up], [-s, c, 0.]);
    let over = [-c * up, -s * up, level];
    let from = plus(car.at, camera.at, -1.);
    // Rolled over it lies on its side or its roof: turned around its middle, and that as high as it is half wide then.
    let (rs, rc) = car.flung.map_or(0., |flung| flung.roll).sin_cos();
    let half = shape.high / 2.;
    let lifts = half * rc.abs() + shape.half[1] * rs.abs() - half;
    let rolled = |v: Vector, place: bool| if rs == 0. && rc == 1. { v } else {
        let up = if place { v[2] - half } else { v[2] };
        [v[0], v[1] * rc - up * rs, v[1] * rs + up * rc + if place { half + lifts } else { 0. }]
    };
    let turned = |v: Vector| plus(plus(ahead.map(|part| part * v[0]), side, v[1]), over, v[2]);
    // All of it is behind the camera, or beside the picture.
    let middle = plus(from, over, 90.);
    let (deep, reach) = (dot(middle, camera.ahead), shape.half[0] + 140.);
    if there < 0.01 || deep < -reach || [(camera.right, camera.lens[0]), (camera.up, camera.lens[1])].iter().any(|(axis, lens)| dot(middle, *axis).abs() * lens > deep.max(0.) + reach * (lens + 1.)) {
        return;
    }
    let ink = match car.kind {
        1 => [0.72, 0.38, 0.02],
        4 => [[0.52, 0.53, 0.55], [0.05, 0.16, 0.42], [0.45, 0.04, 0.03]][car.paint % 3],
        5 => [[0.03, 0.09, 0.05], [0.10, 0.11, 0.12], [0.02, 0.05, 0.14]][car.paint % 3],
        6 => [0.75, 0.17, 0.02],
        7 => [0.36, 0.22, 0.11],
        8 => [[0.02, 0.07, 0.34], [0.45, 0.03, 0.02], [0.60, 0.36, 0.03], [0.03, 0.18, 0.08]][car.paint % 4],
        9 => [0.42, 0.29, 0.17],
        _ => INKS[car.paint],
    };
    let mut put = |faces: [Point; 3], what: f32, more: f32, both: bool| {
        let (what, ink) = if what == WOOD { (PAINT, ink.map(|part| part * 0.6)) } else { (what, ink) };
        let lies = what == SHADOW || what == SHINES;
        let places = faces.map(|point| plus(from, turned(if lies { point.at } else { rolled(point.at, true) }), 1.));
        let looks = faces.map(|point| turned(if lies { point.looks } else { rolled(point.looks, false) }));
        // Which side of it one sees says the triangle itself: what is round looks past its own edge.
        let flat = cross(plus(places[1], places[0], -1.), plus(places[2], places[0], -1.));
        let flat = if dot(flat, looks[0]) < 0. { flat.map(|part| -part) } else { flat };
        if !both && dot(flat, places[0]) >= 0. {
            return;
        }
        let seen = places.map(|place| [dot(place, camera.right) * camera.lens[0], dot(place, camera.up) * camera.lens[1], dot(place, camera.ahead)]);
        if seen.iter().any(|seen| seen[2] < 25.) || [0, 1].iter().any(|n| seen.iter().all(|seen| seen[*n] > seen[2]) || seen.iter().all(|seen| seen[*n] < -seen[2])) {
            return;
        }
        out.extend(std::array::from_fn::<_, 3, _>(|n| Corner([seen[n][0], seen[n][1], seen[n][2], faces[n].uv[0], faces[n].uv[1], 0., what, more, ink[0], ink[1], ink[2], there, looks[n][0], looks[n][1], looks[n][2], faces[n].side])));
    };
    // What lies on the street: the shadow, and by night the light ahead of it.
    let lies = |x: [f32; 2], y: f32, high: f32| {
        let corner = |u: f32, v: f32| Point { at: [x[0] + (x[1] - x[0]) * u, y * (2. * v - 1.), high], looks: [0., 0., 1.], uv: [2. * u - 1., 2. * v - 1.], side: 0. };
        let [p, q, r, t] = [corner(0., 0.), corner(1., 0.), corner(1., 1.), corner(0., 1.)];
        [[p, q, r], [p, r, t]]
    };
    let [long, wide] = shape.half;
    let soft = if car.kind < THINGS { 45. } else { 14. };
    lies([-long - soft, long + soft], wide + soft, 7.).into_iter().for_each(|faces| put(faces, SHADOW, 0., true));
    if day < 0.6 && car.flung.is_none() && car.kind < THINGS {
        for n in 0..4 {
            // In pieces, so that the one before the camera isn't lost as a whole.
            lies([long + 20. + 250. * n as f32, long + 270. + 250. * n as f32], 190., 9.).into_iter().for_each(|mut faces| {
                faces.iter_mut().for_each(|point| point.uv[0] = (n as f32 + 0.5 + 0.5 * point.uv[0]) / 4.);
                put(faces, SHINES, 1. - day, true);
            });
        }
    }
    let wheel = |at: Vector, put: &mut dyn FnMut([Point; 3], f32, f32, bool), outside: bool| {
        let hand = at[1].signum();
        let rim = |n: usize, y: f32, size: f32, spin: f32| {
            let (s, c) = (n as f32 / ROUND as f32 * TAU).sin_cos();
            let (sr, cr) = (n as f32 / ROUND as f32 * TAU + spin).sin_cos();
            Point { at: [at[0] + size * c, y, at[2] + size * s], looks: [0., hand, 0.], uv: [cr, sr], side: 0. }
        };
        let middle = |y: f32| Point { at: [at[0], y, at[2]], looks: [0., hand, 0.], uv: [0., 0.], side: 0. };
        for n in 0..ROUND {
            if outside {
                // The dark of the arch over it, then the wheel.
                let arch = |n: usize| { let mut point = rim(n, at[1] + hand * 0.6, shape.round + 6., 0.); point.at[2] = point.at[2].max(24.); point };
                put([middle(at[1] + hand * 0.6), arch(n), arch(n + 1)], DARK, 0., false);
            } else {
                let tread = |n: usize, y: f32| { let mut point = rim(n, y, shape.round, 0.); point.looks = unit([point.at[0] - at[0], 0., point.at[2] - at[2]]); point };
                let (inner, outer) = (at[1] - hand * 24., at[1] + hand);
                put([tread(n, inner), tread(n + 1, inner), tread(n + 1, outer)], DARK, 1., false);
                put([tread(n, inner), tread(n + 1, outer), tread(n, outer)], DARK, 1., false);
            }
        }
        if outside {
            for n in 0..ROUND {
                put([middle(at[1] + hand * 1.2), rim(n, at[1] + hand * 1.2, shape.round, car.rolls * -1.), rim(n + 1, at[1] + hand * 1.2, shape.round, car.rolls * -1.)], WHEEL, 0., false);
            }
        }
    };
    shape.wheels.iter().for_each(|at| wheel(*at, &mut put, false));
    // What stands on it is drawn after it, unless one looks at it from below.
    let below = if car.kind >= THINGS {
        // A can or a cone is stacked; on the others something is painted.
        car.kind < THINGS + 2 && dot(plus(from, over, 60.), turned(rolled([0., 0., 1.], false))) > 0.
    } else { rc < 0.2 || (rs != 0. && dot(plus(from, over, 60.), turned(rolled([0., 0., 1.], false))) > 0.) };
    let order: Vec<&Part> = if below { shape.parts.iter().rev().collect() } else { shape.parts.iter().collect() };
    for part in order {
        let more = if part.what == REAR { f32::from(u8::from(car.brakes)) } else { part.more };
        part.faces.iter().for_each(|faces| put(*faces, part.what, more, false));
        if part.what == PAINT {
            shape.wheels.iter().for_each(|at| wheel(*at, &mut put, true));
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

    /// For looking at them without the game: writes what the card would get.
    #[test]
    fn draws_a_picture() {
        let Some(folder) = std::env::var_os("DCUO_CARS") else { return };
        for (name, day) in [("day", 1.), ("night", 0.)] {
            let camera = Camera { at: [-900., -750., 330.], right: unit([0.62, -0.78, 0.]), up: unit([0.18, 0.143, 0.97]), ahead: unit([0.76, 0.604, -0.23]), ..Camera::USUAL };
            let mut out = Vec::new();
            let mut cars: Vec<Car> = (0..9).map(|n| Car { kind: [0, 1, 2, 3, 4, 0, 2, 0, 3][n], paint: [4, 0, 5, 1, 0, 1, 7, 2, 6][n], at: [[-330., -250., 0.], [420., -250., 0.], [-40., 60., 0.], [700., 60., 0.], [1700., 60., 0.], [1100., -250., 0.], [1800., -250., 0.], [-250., 420., 0.], [350., 420., 0.]][n], yaw: if n == 2 || n == 3 || n == 4 { std::f32::consts::PI } else if n > 6 { 2.2 } else { 0. }, climbs: 0., speed: 0., brakes: n % 2 == 0, there: 1., rolls: 0.4, said: ([0.; 3], 0.), came: 1., flung: None }).collect();
            let like = cars[0];
            cars.extend((0..10).map(|n| Car { kind: 5 + n % 5, paint: n, at: [-640. + 95. * (n % 5) as f32, -520. + 110. * (n / 5) as f32, 0.], yaw: n as f32 * 0.7 + 3., came: 1., flung: (n > 6).then_some(Flung { speed: [0.; 3], roll: 1.57, said: 1.57, rolls: 0., spins: 0., hits: 1 }), ..like }));
            let far = |car: &Car| { let from = plus(car.at, camera.at, -1.); dot(from, from).sqrt() };
            cars.sort_by(|a, b| far(b).total_cmp(&far(a)));
            cars.iter().for_each(|car| draws(car, &camera, far(car), day, &mut out));
            let bytes: Vec<u8> = camera.at.iter().chain(&camera.right).chain(&camera.up).chain(&camera.ahead).chain(&camera.lens).chain(out.iter().flat_map(|corner| &corner.0)).flat_map(|number| number.to_le_bytes()).collect();
            std::fs::write(std::path::Path::new(&folder).join(format!("{name}.bin")), bytes).unwrap();
        }
    }

    #[test]
    fn every_kind_is_seen_from_all_sides() {
        let camera = Camera { at: [0., -900., 200.], ..Camera::USUAL };
        for kind in 0..10 {
            let least = if kind < THINGS { 450 } else { 23 };
            for turn in 0..8 {
                let car = Car { kind, paint: 3, at: [0.; 3], yaw: turn as f32 * 0.785, climbs: 0., speed: 0., brakes: false, there: 1., rolls: 0., said: ([0.; 3], 0.), came: 1., flung: None };
                let mut out = Vec::new();
                draws(&car, &camera, 900., 1., &mut out);
                assert!(out.len() > least && out.len() % 3 == 0 && out.len() < 3 * 900, "{kind} {turn}: {}", out.len());
                assert!(out.iter().all(|corner| corner.0.iter().all(|number| number.is_finite())));
            }
            let size = &shapes()[kind].parts.iter().flat_map(|part| part.faces.iter().flatten()).fold([0f32; 3], |most, point| std::array::from_fn(|n| most[n].max(point.at[n].abs())));
            assert!(size[0] < shapes()[kind].half[0] + 2. && size[1] < shapes()[kind].half[1] + 2. && size[2] < 300., "{size:?}");
        }
        let behind = Car { kind: 0, paint: 0, at: [0., -3000., 0.], yaw: 0., climbs: 0., speed: 0., brakes: false, there: 1., rolls: 0., said: ([0.; 3], 0.), came: 1., flung: None };
        let mut out = Vec::new();
        draws(&behind, &camera, 2100., 1., &mut out);
        assert!(out.is_empty());
    }
}
