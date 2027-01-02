//! What stands on the sidewalks by the road and flies off when it is hit: trash cans, cones, crates, newspaper boxes and cartons. Where they
//! are and how they fly says the server with the cars (`traffic.rs` there, `cars.rs`); here is what they look like.
use crate::shade::Camera;
use crate::sprites::Corner;
use std::f32::consts::TAU;
use std::sync::OnceLock;

type Vector = [f32; 3];

/// What a surface is: painted, white, or dark.
const PAINT: f32 = 0.;
const LAMPS: f32 = 3.;
const DARK: f32 = 7.;
/// Paint again, but darker: the boards of a crate.
const WOOD: f32 = -1.;
/// What the shader calls a thing like these (`ps_car`).
const PLAINLY: f32 = 0.;
/// All sides of a box, as axis and end: the four around it, then below and above.
const ROUNDABOUT: [(usize, bool); 6] = [(0, false), (0, true), (1, false), (1, true), (2, false), (2, true)];
const PLAIN: [f32; 2] = [0., 0.];
const ROUND: usize = 14;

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

fn shapes() -> &'static [Shape; 5] {
    static SHAPES: OnceLock<[Shape; 5]> = OnceLock::new();
    SHAPES.get_or_init(|| {
        let part = |what: f32, more: f32, faces: Vec<[Point; 3]>| Part { what, more, faces };
        [
            // A trash can with its lid, a cone with its white band, a crate with its boards, a newspaper box, a carton with its tape.
            Shape { parts: vec![part(DARK, 1., turned(&[[0., 27.], [7., 27.]])), part(PAINT, 0., turned(&[[7., 27.], [40., 29.], [84., 31.]])), part(DARK, 1., turned(&[[84., 33.], [91., 32.], [98., 20.]]))], half: [32., 32.], high: 98. },
            Shape { parts: vec![part(DARK, 1., plain([-22., -22., 0.], [22., 22., 4.])), part(PAINT, 0., turned(&[[4., 15.], [30., 10.5]])), part(LAMPS, 0., turned(&[[30., 10.5], [46., 7.6]])), part(PAINT, 0., turned(&[[46., 7.6], [73., 3.]]))], half: [22., 22.], high: 73. },
            Shape {
                parts: vec![part(PAINT, 0., plain([-41., -41., 0.], [41., 41., 80.])), part(WOOD, 0., onto([-41., -41., 0.], [41., 41., 80.], &ROUNDABOUT, &[[0., 1., 0., 0.13], [0., 1., 0.87, 1.], [0., 0.13, 0.13, 0.87], [0.87, 1., 0.13, 0.87], [0.13, 0.87, 0.45, 0.55]]))],
                half: [41., 41.], high: 80.,
            },
            Shape {
                parts: vec![part(PAINT, 0., plain([-24., -23., 0.], [24., 23., 114.])), part(DARK, 1., onto([-24., -23., 0.], [24., 23., 114.], &ROUNDABOUT[..4], &[[0., 1., 0., 0.16]])), part(LAMPS, 0., onto([-24., -23., 0.], [24., 23., 114.], &[(0, true)], &[[0.14, 0.86, 0.54, 0.86]])), part(DARK, 1., onto([-24., -23., 0.], [24., 23., 114.], &[(0, true)], &[[0.14, 0.86, 0.42, 0.48]]))],
                half: [24., 23.], high: 114.,
            },
            Shape { parts: vec![part(PAINT, 0., plain([-29., -24., 0.], [29., 24., 44.])), part(WOOD, 0., onto([-29., -24., 0.], [29., 24., 44.], &[(2, false), (2, true)], &[[0., 1., 0.43, 0.57]])), part(WOOD, 0., onto([-29., -24., 0.], [29., 24., 44.], &[(0, false), (0, true)], &[[0.43, 0.57, 0.7, 1.]]))], half: [29., 24.], high: 44. },
        ]
    })
}

/// Half as long and half as wide, and how high.
pub fn size(kind: usize) -> Vector {
    let shape = &shapes()[kind.min(4)];
    [shape.half[0], shape.half[1], shape.high]
}

/// One of them as triangles for the graphics card. `axes`, `at`: how it lies there, and where.
pub fn draws(kind: usize, paint: usize, axes: [Vector; 3], at: Vector, camera: &Camera, there: f32, out: &mut Vec<Corner>) {
    let shape = &shapes()[kind.min(4)];
    let from = plus(at, camera.at, -1.);
    let turned = |v: Vector| plus(plus(axes[0].map(|part| part * v[0]), axes[1], v[1]), axes[2], v[2]);
    let ink = match kind {
        0 => [[0.03, 0.09, 0.05], [0.10, 0.11, 0.12], [0.02, 0.05, 0.14]][paint % 3],
        1 => [0.75, 0.17, 0.02],
        2 => [0.36, 0.22, 0.11],
        3 => [[0.02, 0.07, 0.34], [0.45, 0.03, 0.02], [0.60, 0.36, 0.03], [0.03, 0.18, 0.08]][paint % 4],
        _ => [0.42, 0.29, 0.17],
    };
    let mut put = |faces: &[Point; 3], what: f32, more: f32| {
        let ink = if what == WOOD { ink.map(|part| part * 0.6) } else if what == LAMPS { [0.62, 0.63, 0.64] } else if what == DARK { [0.006 + 0.010 * more; 3] } else { ink };
        let places = faces.map(|point| plus(from, turned(point.at), 1.));
        let looks = faces.map(|point| turned(point.looks));
        // Which side of it one sees says the triangle itself: what is round looks past its own edge.
        let flat = cross(plus(places[1], places[0], -1.), plus(places[2], places[0], -1.));
        let flat = if dot(flat, looks[0]) < 0. { flat.map(|part| -part) } else { flat };
        if dot(flat, places[0]) >= 0. {
            return;
        }
        let seen = places.map(|place| [dot(place, camera.right) * camera.lens[0], dot(place, camera.up) * camera.lens[1], dot(place, camera.ahead)]);
        if seen.iter().any(|seen| seen[2] < 25.) || [0, 1].iter().any(|n| seen.iter().all(|seen| seen[*n] > seen[2]) || seen.iter().all(|seen| seen[*n] < -seen[2])) {
            return;
        }
        out.extend(std::array::from_fn::<_, 3, _>(|n| Corner([seen[n][0], seen[n][1], seen[n][2], faces[n].uv[0], faces[n].uv[1], 0., PLAINLY, 0., ink[0], ink[1], ink[2], there, looks[n][0], looks[n][1], looks[n][2], 0.])));
    };
    // A can or a cone is stacked: seen from below, the lowest comes last. On the others something is painted.
    let below = kind < 2 && dot(from, axes[2]) > 0.;
    let order: Vec<&Part> = if below { shape.parts.iter().rev().collect() } else { shape.parts.iter().collect() };
    order.into_iter().for_each(|part| part.faces.iter().for_each(|faces| put(faces, part.what, part.more)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_thing_is_seen_from_all_sides() {
        let camera = Camera { at: [0., -900., 200.], ..Camera::USUAL };
        for kind in 0..5 {
            for turn in 0..8 {
                let (s, c) = (turn as f32 * 0.785).sin_cos();
                let mut out = Vec::new();
                draws(kind, turn, [[c, s, 0.], [-s, c, 0.], [0., 0., 1.]], [0.; 3], &camera, 1., &mut out);
                assert!(out.len() > 11 && out.len() % 3 == 0 && out.len() < 3 * 900, "{kind} {turn}: {}", out.len());
                assert!(out.iter().all(|corner| corner.0.iter().all(|number| number.is_finite())));
            }
        }
    }
}
