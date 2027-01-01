//! The pictures the energy power is made of (`energy`), drawn here when the game starts: so everybody has them, whatever is in the
//! content folder. One sheet of four by four, white like all of these: how bright a dot is says how hot it is (half: the colour alone;
//! all: white), how thick it is says how much of it there is.
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// The sheet's side in dots, and that of one picture on it.
const SIDE: usize = 2048;
const CELL: usize = SIDE / 4;
/// The smaller copies of it, for what is far away.
const LEVELS: usize = 8;

/// One dot: how hot, and how thick.
type Dot = (f32, f32);

static SHEET: OnceLock<Vec<u8>> = OnceLock::new();

/// Begins to draw, aside of everything else.
pub fn begin() {
    static BEGAN: std::sync::Once = std::sync::Once::new();
    BEGAN.call_once(|| drop(std::thread::Builder::new().name("energy pictures".into()).spawn(|| SHEET.get_or_init(sheet))));
}

/// The sheet as a file of pictures (DDS). None: it isn't drawn yet.
pub fn file() -> Option<&'static Vec<u8>> {
    SHEET.get()
}

// ---- noise

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ seed.wrapping_mul(0xc2b2_ae35);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}

/// Soft hills, 0 to 1. `every`: it comes again after so many across (0: never).
fn hills(x: f32, y: f32, every: i32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * t * (t * (t * 6. - 15.) + 10.);
    let (fx, fy) = (ease(x - x0), ease(y - y0));
    let at = |dx: i32, dy: i32| {
        let x = x0 as i32 + dx;
        hash(if every > 0 { x.rem_euclid(every) } else { x }, y0 as i32 + dy, seed)
    };
    let (a, b) = (at(0, 0) + (at(1, 0) - at(0, 0)) * fx, at(0, 1) + (at(1, 1) - at(0, 1)) * fx);
    a + (b - a) * fy
}

/// Hills on hills.
fn rough(x: f32, y: f32, every: i32, seed: u32, times: u32) -> f32 {
    let (mut sum, mut all, mut much, mut size) = (0., 0., 0.5, 1);
    for n in 0..times {
        sum += much * hills(x * size as f32, y * size as f32, every * size, seed + n * 17);
        all += much;
        (much, size) = (much * 0.55, size * 2);
    }
    sum / all
}

/// Thin bright threads: where the hills cross their middle. 0 to 1.
fn threads(x: f32, y: f32, every: i32, seed: u32, thin: f32) -> f32 {
    let one = |n: u32, size: f32| {
        let much = (rough(x * size, y * size, every * size as i32, seed + 91 * n, 3) - 0.5).abs();
        1. / (1. + (much / thin).powi(2))
    };
    (one(0, 1.) + 0.6 * one(1, 2.)).min(1.)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// A bell: 1 in its middle.
fn bell(x: f32, wide: f32) -> f32 {
    (-(x / wide).powi(2)).exp()
}

/// 0 at the edge of the picture, so that nothing is cut off there.
fn framed(x: f32, y: f32) -> f32 {
    smooth(0., 0.05, 0.97 - x.abs()) * smooth(0., 0.05, 0.97 - y.abs())
}

// ---- lightning: broken lines, drawn into a picture of their own

struct Lines {
    light: Vec<f32>,
}

impl Lines {
    fn new() -> Self {
        Self { light: vec![0.; CELL * CELL] }
    }

    /// A line from one place to another, so thick in dots; where the picture ends it goes on at the other side if it repeats (every half).
    fn line(&mut self, from: [f32; 2], to: [f32; 2], thick: f32, much: f32, repeats: bool) {
        let dots = |at: [f32; 2]| [(at[0] * 0.5 + 0.5) * CELL as f32, (0.5 - at[1] * 0.5) * CELL as f32];
        let (a, b) = (dots(from), dots(to));
        let way = [b[0] - a[0], b[1] - a[1]];
        let long = (way[0] * way[0] + way[1] * way[1]).max(1e-3);
        let glow = thick * 9. + 4.;
        let low = [0, 1].map(|n| (a[n].min(b[n]) - glow).floor() as i32);
        let high = [0, 1].map(|n| (a[n].max(b[n]) + glow).ceil() as i32);
        let half = CELL as i32 / 2;
        for y in low[1].max(0)..=high[1].min(CELL as i32 - 1) {
            for x in low[0]..=high[0] {
                if !repeats && !(0..CELL as i32).contains(&x) {
                    continue;
                }
                let (px, py) = (x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]);
                let t = ((px * way[0] + py * way[1]) / long).clamp(0., 1.);
                let far = ((px - way[0] * t).powi(2) + (py - way[1] * t).powi(2)).sqrt();
                let light = much * (smooth(thick + 0.9, thick - 0.9, far) + 0.30 * (1. - far / glow).max(0.).powi(2));
                if light <= 0. {
                    continue;
                }
                if repeats {
                    for side in 0..2 {
                        let place = &mut self.light[y as usize * CELL + (x.rem_euclid(half) + side * half) as usize];
                        *place = place.max(light);
                    }
                } else {
                    let place = &mut self.light[y as usize * CELL + x as usize];
                    *place = place.max(light);
                }
            }
        }
    }

    /// A bolt with branches.
    #[allow(clippy::too_many_arguments)]
    fn bolt(&mut self, from: [f32; 2], to: [f32; 2], wild: f32, thick: f32, much: f32, branches: u32, seed: u32, repeats: bool) {
        let way = [to[0] - from[0], to[1] - from[1]];
        let far = way[0].hypot(way[1]).max(1e-4);
        let side = [-way[1] / far, way[0] / far];
        let many = (far * 26.).clamp(5., 60.) as i32;
        let mut last = from;
        for n in 1..=many {
            let t = n as f32 / many as f32;
            let off = wild * far * ((rough(t * 4., 0.3, 0, seed, 2) - 0.5) * 1.6 + (hash(n, 3, seed) - 0.5) * 0.34) * (t * (1. - t) * 4.).sqrt();
            let at = [from[0] + way[0] * t + side[0] * off, from[1] + way[1] * t + side[1] * off];
            let thins = 1. - 0.55 * t;
            self.line(last, at, thick * thins, much * (1. - 0.35 * t), repeats);
            if branches > 0 && hash(n, 7, seed) < 0.16 && t < 0.85 {
                let turn = (0.4 + 0.7 * hash(n, 11, seed)) * if hash(n, 13, seed) > 0.5 { 1. } else { -1. };
                let long = 0.42 * (1. - t * 0.6) * (0.4 + hash(n, 17, seed));
                let (s, c) = turn.sin_cos();
                let to = [at[0] + (way[0] * c - way[1] * s) * long, at[1] + (way[0] * s + way[1] * c) * long];
                self.bolt(at, to, wild * 1.2, thick * 0.55 * thins, much * 0.7, branches - 1, seed.wrapping_mul(31).wrapping_add(n as u32), repeats);
            }
            last = at;
        }
    }

    fn at(&self, x: usize, y: usize) -> f32 {
        self.light[y * CELL + x]
    }
}

// ---- the pictures

/// Where a dot of a picture is: to the right and up, both from -1 to 1.
fn place(x: usize, y: usize) -> (f32, f32) {
    ((x as f32 + 0.5) / CELL as f32 * 2. - 1., 1. - (y as f32 + 0.5) / CELL as f32 * 2.)
}

fn each(by: impl Fn(f32, f32, usize, usize) -> Dot) -> Vec<Dot> {
    (0..CELL * CELL).map(|n| {
        let (px, py) = (n % CELL, n / CELL);
        let (x, y) = place(px, py);
        by(x, y, px, py)
    }).collect()
}

/// A blade, its tip up: a hot core that narrows to a point, an edge that burns, and light around it.
fn blade() -> Vec<Dot> {
    each(|x, y, _, _| {
        let up = (y + 0.94) / 1.86;
        let flicker = 0.030 * (rough(x.signum() * 3. + 7., y * 7., 0, 5, 3) - 0.5);
        // Full over the hand, slender, and a long point.
        let wide = (0.235 - 0.075 * up.clamp(0., 1.)) * (1. - up.clamp(0., 1.).powf(5.)).max(0.).sqrt() * smooth(-0.02, 0.06, up) + flicker * smooth(0., 0.2, up);
        let off = x.abs() - wide;
        let body = smooth(0.012, -0.02, off);
        let edge = bell(off, 0.028) * smooth(0., 0.05, up) * smooth(1.03, 0.97, up);
        let core = bell(x, 0.40 * wide.max(0.012)) * smooth(0., 0.08, up) * smooth(1.0, 0.90, up);
        let flows = threads(x * 3. + 2., y * 2.2, 0, 21, 0.05) * body;
        let ends = smooth(1.03, 0.9, y.abs());
        let glow = 0.42 * (-(off.max(0.) / 0.17)).exp() * smooth(-0.05, 0.12, up) * smooth(1.10, 0.86, up);
        let hot = 0.46 + 0.62 * core + 0.42 * edge + 0.22 * flows;
        (hot.min(1.), (glow + 0.50 * body + 0.95 * core + 0.75 * edge + 0.3 * flows).min(1.) * ends * framed(x, 0.))
    })
}

/// Where a blade was: new on the right, old on the left, the tip's way on top.
fn swing() -> Vec<Dot> {
    each(|x, y, _, _| {
        let (new, up) = ((x + 1.) / 2., (y + 1.) / 2.);
        let streaks = rough(new * 1.8, up * 13., 0, 31, 3);
        let fine = rough(new * 3.0, up * 34., 0, 37, 2);
        // It tears from the inside: the way of the tip is there the longest.
        let holds = new.powf(1.5) * (0.35 + 0.65 * up.powf(1.6));
        let torn = smooth(0.62 - 0.72 * holds, 0.95 - 0.55 * holds, streaks * 0.75 + fine * 0.3);
        let rim = bell(up - 0.955, 0.030) * new.powf(0.8);
        let much = (0.55 * new.powf(1.8) * (0.3 + 0.7 * up) + 0.65 * torn * new.powf(1.1) + 1.0 * rim) * smooth(0., 0.04, up) * smooth(1.0, 0.985, up);
        (0.44 + 0.30 * torn * new + 0.62 * rim * new + 0.25 * smooth(0.86, 1., new) * up, much.min(1.))
    })
}

/// A cut that flies on: its edge on the right, both ends drawn out to nothing, and what tears off behind it.
fn crescent() -> Vec<Dot> {
    each(|x, y, _, _| {
        let tall = (y.abs() / 0.95).min(1.);
        let edge = 0.84 - 0.62 * tall * tall;
        let thick = 0.40 * (1. - tall * tall).max(0.).powf(0.8);
        let back = edge - x;
        let front = smooth(-0.02, 0.012, back);
        let into = (back / thick.max(0.01)).max(0.);
        let streaks = rough(x * 1.3 + 3., y * 13., 0, 41, 3);
        let tail = front * (1. - smooth(0.25, 1.0 + 1.6 * streaks, into)) * (0.35 + 0.9 * smooth(0.35, 0.75, streaks));
        let body = front * (1. - smooth(0.05, 0.75, into));
        let rim = bell(back - 0.018, 0.020) * smooth(1., 0.75, tall);
        let glow = 0.25 * bell(back.min(0.).abs(), 0.07) * (1. - tall * tall).max(0.) * if back < 0. { 1. } else { 0. };
        ((0.45 + 0.35 * body + 0.75 * rim).min(1.), (glow + 0.62 * tail + 0.6 * body + rim).min(1.) * framed(x, y))
    })
}

/// A flash: a hot point and rays of all lengths, none of them like the other.
fn star() -> Vec<Dot> {
    each(|x, y, _, _| {
        let (far, turn) = (x.hypot(y), y.atan2(x));
        let core = bell(far, 0.085) * 1.4;
        let glow = 0.34 * (-(far / 0.20)).exp();
        let mut rays = 0f32;
        for n in 0..17 {
            let own = |k: i32| hash(n, k, 51);
            let at = n as f32 * TAU / 17. + (own(1) - 0.5) * 0.35;
            let long = 0.22 + 0.72 * own(2).powi(2);
            let apart = ((turn - at + PI).rem_euclid(TAU) - PI).abs() * far;
            rays = rays.max(bell(apart, 0.006 + 0.012 * (1. - far / long).max(0.)) * (1. - far / long).max(0.).powf(1.2));
        }
        // A long thin one across, as a lens makes it.
        let across = bell(y, 0.010) * (1. - x.abs() / 0.95).max(0.).powi(2) * 0.8;
        let much = (core + glow + rays + across) * framed(x, y);
        (0.44 + 0.56 * smooth(0.25, 0.95, core + 0.75 * rays + 0.6 * across), much.min(1.))
    })
}

/// A ball of plasma: streams that flow over it, brightest at its rim, which frays.
fn plasma(seed: u32) -> Vec<Dot> {
    each(|x, y, _, _| {
        let (far, turn) = (x.hypot(y), y.atan2(x));
        let frays = 0.055 * (rough(turn / TAU * 9. + 20., far * 2., 9, seed + 3, 3) - 0.5);
        let round = far / (0.76 + frays);
        let deep = (1. - round * round).max(0.).sqrt();
        // The picture of a turning ball: what is near its rim is pressed together.
        let (u, v) = (x / (0.55 + 0.6 * deep), y / (0.55 + 0.6 * deep));
        let (wx, wy) = (rough(u * 2.1 + 4., v * 2.1, 0, seed, 3) - 0.5, rough(u * 2.1, v * 2.1 + 9., 0, seed + 7, 3) - 0.5);
        let flows = threads(u * 1.5 + 1.9 * wx + 11., v * 1.5 + 1.9 * wy + 5., 0, seed + 13, 0.045);
        let clouds = smooth(0.32, 0.74, rough(u * 2.6 + 1.5 * wx, v * 2.6 + 1.5 * wy, 0, seed + 19, 4));
        let inside = smooth(1.02, 0.96, round);
        let rim = inside * smooth(0.62, 0.98, round).powi(2);
        let glow = 0.42 * (-((far - 0.76).max(0.) / 0.085)).exp() * (1. - inside);
        // Tongues that lick out of it.
        let tongues = smooth(0.60, 0.80, rough(turn / TAU * 14. + 3., far * 3.2 - 1., 14, seed + 23, 3)) * smooth(0.98, 0.78, far) * (1. - inside) * 0.7;
        let core = bell(far, 0.24);
        let much = inside * (0.30 + 0.42 * clouds + 0.75 * flows + 0.55 * rim + 0.7 * core) + glow + tongues;
        ((0.40 + 0.16 * clouds * inside + 0.42 * flows * inside + 0.20 * rim + 0.5 * core).min(1.), much.min(1.) * framed(x, y))
    })
}

/// A beam, along the picture; both halves of it are the same, so it can go on for ever.
fn beam() -> Vec<Dot> {
    each(|x, y, _, _| {
        let along = (x + 1.).rem_euclid(1.);
        let sways = 0.05 * (rough(along * 3., 1., 3, 61, 2) - 0.5);
        let off = (y - sways).abs();
        // Streams that are drawn out along it, thinner to the outside.
        let streams = rough(along * 3., y * 9., 3, 67, 4);
        let threads = threads(along * 2., y * 3.1 + 5., 2, 71, 0.035);
        let wide = 0.30 + 0.34 * (rough(along * 5., y.signum() * 2. + 3., 5, 73, 3) - 0.3);
        let core = smooth(0.17, 0.06, off + 0.05 * (streams - 0.5));
        let body = smooth(wide + 0.12, wide - 0.16, off);
        let torn = smooth(0.40, 0.72, streams) * smooth(0.74, 0.2, off);
        let glow = 0.26 * (-(off / 0.26)).exp();
        let much = (glow + 0.40 * body + 0.55 * torn + 0.50 * threads * smooth(0.7, 0.3, off) + 1.1 * core) * smooth(0.96, 0.72, y.abs());
        ((0.42 + 0.20 * torn * body + 0.30 * threads * body + 0.75 * core).min(1.), much.min(1.))
    })
}

/// Lightning along the picture, that also goes on.
fn arcs() -> Vec<Dot> {
    let mut lines = Lines::new();
    for n in 0..4u32 {
        // Each closes with itself after half of the picture.
        let own = |k: i32| hash(n as i32, k, 83);
        let many = 15;
        let high = |k: i32| {
            let k = k.rem_euclid(many);
            (0.16 + 0.13 * n as f32) * ((hash(k, n as i32, 89) - 0.5) * 1.3 + 0.7 * (k as f32 / many as f32 * TAU + own(3) * TAU).sin())
        };
        let place = |k: i32| [-1. + k as f32 / many as f32 + if k.rem_euclid(many) == 0 { 0. } else { (hash(k.rem_euclid(many), n as i32, 97) - 0.5) * 0.05 }, high(k)];
        let thick = [2.7, 1.8, 1.3, 1.0][n as usize];
        for k in 0..many {
            lines.line(place(k), place(k + 1), thick, 1. - 0.13 * n as f32, true);
            if hash(k, n as i32, 101) < 0.30 {
                let from = place(k);
                let to = [from[0] + 0.10 + 0.18 * own(k + 40), from[1] + (0.25 + 0.35 * own(k + 60)) * if from[1] > 0. { 1. } else { -1. }];
                lines.bolt(from, to, 0.35, thick * 0.55, 0.75, 1, 700 + 37 * n + k as u32, true);
            }
        }
    }
    each(|_, y, px, py| {
        let light = lines.at(px, py) * smooth(0.96, 0.80, y.abs());
        (0.42 + 0.58 * smooth(0.35, 0.8, light), light.min(1.))
    })
}

/// A wave that runs out: its front is torn, thick here and gone there, with streaks that trail behind it.
fn shock() -> Vec<Dot> {
    each(|x, y, _, _| {
        let (far, turn) = (x.hypot(y), y.atan2(x) / TAU + 0.5);
        let bent = 0.05 * (rough(turn * 7., 2., 7, 103, 3) - 0.5);
        let front = 0.86 + bent - far;
        let gaps = smooth(0.24, 0.62, rough(turn * 5., 5., 5, 107, 3));
        let streaks = rough(turn * 60., far * 1.2, 60, 109, 2) * 0.65 + rough(turn * 22., far * 1.7, 22, 113, 2) * 0.45;
        let ahead = smooth(-0.012, 0.012, front);
        let line = bell(front - 0.018, 0.010 + 0.022 * gaps) * (0.25 + 0.95 * gaps);
        let tail = ahead * (-(front.max(0.) / (0.06 + 0.24 * gaps))).exp() * smooth(0.36, 0.78, streaks);
        let glow = 0.20 * (-(front.abs() / 0.09)).exp() * (0.4 + 0.6 * gaps);
        ((0.42 + 0.55 * line + 0.25 * tail).min(1.), (line + 0.75 * tail + glow).min(1.) * framed(x, y))
    })
}

/// A skin of energy around somebody: nearly nothing in its middle, thick at its rim, with light that runs over it like that on the
/// ground of a pool.
fn dome() -> Vec<Dot> {
    each(|x, y, _, _| {
        let far = x.hypot(y) / 0.93;
        let deep = (1. - far * far).max(0.).sqrt();
        let (u, v) = (x / (0.45 + 0.65 * deep), y / (0.45 + 0.65 * deep));
        let (wx, wy) = (rough(u * 1.8 + 3., v * 1.8, 0, 127, 2) - 0.5, rough(u * 1.8, v * 1.8 + 6., 0, 131, 2) - 0.5);
        // The net of light: borders between the nearest and the next of many places.
        let (gx, gy) = (u * 3.1 + 1.6 * wx + 20., v * 3.1 + 1.6 * wy + 20.);
        let (mut near, mut next) = (9f32, 9f32);
        for n in 0..9 {
            let (cx, cy) = (gx.floor() as i32 + n % 3 - 1, gy.floor() as i32 + n / 3 - 1);
            let away = (cx as f32 + 0.1 + 0.8 * hash(cx, cy, 137) - gx).hypot(cy as f32 + 0.1 + 0.8 * hash(cx, cy, 139) - gy);
            if away < near { (near, next) = (away, near) } else { next = next.min(away) }
        }
        let net = 1. / (1. + ((next - near) / 0.045).powi(2));
        let patches = smooth(0.35, 0.70, rough(u * 1.7 + 8., v * 1.7 + 2., 0, 149, 3));
        let inside = smooth(1.005, 0.985, far);
        let rim = far.min(1.).powi(7);
        let line = bell(far - 0.982, 0.012);
        let glow = 0.38 * (-((far - 1.).max(0.) / 0.03)).exp() * (1. - inside);
        let much = inside * (0.035 + 0.10 * patches + net * (0.16 + 0.55 * patches) + 0.62 * rim) + 0.85 * line + glow;
        ((0.42 + 0.34 * net * patches * inside + 0.22 * rim * inside + 0.5 * line).min(1.), much.min(1.) * framed(x, y))
    })
}

/// The ground that is charged: lightning that runs out from the feet, over a soft light, with a thin torn ring.
fn veins() -> Vec<Dot> {
    let mut lines = Lines::new();
    for n in 0..13 {
        let own = |k: i32| hash(n, k, 151);
        let turn = (n as f32 + 0.8 * (own(1) - 0.5)) * TAU / 13.;
        let (from, to) = (0.07 + 0.05 * own(2), 0.62 + 0.30 * own(3));
        lines.bolt([turn.cos() * from, turn.sin() * from], [(turn + 0.2 * (own(4) - 0.5)).cos() * to, (turn + 0.2 * (own(4) - 0.5)).sin() * to], 0.30, 2.0, 1., 2, 160 + 13 * n as u32, false);
    }
    each(|x, y, px, py| {
        let (far, turn) = (x.hypot(y), y.atan2(x) / TAU + 0.5);
        let light = lines.at(px, py) * smooth(0.97, 0.70, far);
        let gaps = smooth(0.35, 0.6, rough(turn * 9., 1., 9, 163, 3));
        let ring = bell(far - 0.885 - 0.02 * (rough(turn * 12., 3., 12, 167, 2) - 0.5), 0.009) * gaps + 0.5 * bell(far - 0.40, 0.007) * (1. - gaps);
        let mist = 0.30 * (1. - far / 0.95).max(0.) * (0.5 + 0.9 * rough(x * 4. + 9., y * 4., 0, 173, 4));
        ((0.40 + 0.6 * smooth(0.35, 0.85, light) + 0.3 * ring).min(1.), (light + 0.8 * ring + mist).min(1.) * framed(x, y))
    })
}

/// It goes off: jets of all lengths and widths out of a hot heart, frayed, with lightning between them.
fn burst() -> Vec<Dot> {
    let mut lines = Lines::new();
    for n in 0..8 {
        let turn = (n as f32 + 0.7 * hash(n, 1, 181)) * TAU / 8.;
        let to = 0.55 + 0.35 * hash(n, 2, 181);
        lines.bolt([turn.cos() * 0.12, turn.sin() * 0.12], [turn.cos() * to, turn.sin() * to], 0.28, 1.5, 0.95, 2, 190 + 7 * n as u32, false);
    }
    each(|x, y, px, py| {
        let (far, turn) = (x.hypot(y), y.atan2(x) / TAU + 0.5);
        let jets = rough(turn * 23., 0.5, 23, 191, 2);
        let long = 0.18 + 0.75 * smooth(0.30, 0.85, jets).powf(1.4);
        let grain = rough(turn * 90., far * 2.2, 90, 193, 2);
        let jet = (1. - far / long).max(0.).powf(0.8) * (0.45 + 0.9 * grain);
        let core = bell(far, 0.17) * 1.25;
        let light = lines.at(px, py) * smooth(0.95, 0.6, far) * 0.9;
        let much = jet + core + light;
        ((0.42 + 0.58 * smooth(0.5, 1.25, much)).min(1.), much.min(1.) * framed(x, y))
    })
}

/// Something small and fast: its head on the right, and a long tail.
fn streak() -> Vec<Dot> {
    each(|x, y, _, _| {
        let along = (x + 0.95) / 1.72;
        let thin = 0.012 + 0.062 * along.clamp(0., 1.).powi(3);
        let line = bell(y, thin) * smooth(0., 0.9, along).powf(1.2) * smooth(1.06, 0.97, along);
        let head = bell((x - 0.70) / 1.9, 0.055) * bell(y, 0.075);
        let glow = 0.22 * bell(y, 0.20) * along.clamp(0., 1.).powi(3) * smooth(1.13, 0.92, along);
        let much = line + head + glow;
        (0.45 + 0.55 * smooth(0.4, 1.0, line * along + head), much.min(1.) * framed(x, y))
    })
}

fn glow() -> Vec<Dot> {
    each(|x, y, _, _| {
        let far = x.hypot(y);
        let much = 0.62 * bell(far, 0.30) + 0.30 * bell(far, 0.55) - 0.012;
        (0.46 + 0.20 * bell(far, 0.14), much.clamp(0., 1.))
    })
}

/// A wisp of it: smoke that shines from inside.
fn wisp() -> Vec<Dot> {
    each(|x, y, _, _| {
        let far = x.hypot(y);
        let (wx, wy) = (rough(x * 2.2 + 5., y * 2.2, 0, 211, 4) - 0.5, rough(x * 2.2, y * 2.2 + 8., 0, 223, 4) - 0.5);
        let (u, v) = (x + 0.9 * wx, y + 0.9 * wy);
        let shape = smooth(0.92, 0.20, far + 0.55 * (rough(u * 2.4 + 2., v * 2.4, 0, 227, 4) - 0.45));
        let curls = threads(u * 1.7 + 3., v * 1.7 + 1., 0, 229, 0.05);
        let clouds = smooth(0.30, 0.75, rough(u * 4., v * 4. + 3., 0, 233, 4));
        let much = shape * (0.20 + 0.55 * clouds + 0.55 * curls) * smooth(0.96, 0.7, far);
        (0.36 + 0.14 * clouds + 0.38 * curls * shape, much.min(1.))
    })
}

/// A splinter of hard light, long and thin, with a facet.
fn shard() -> Vec<Dot> {
    each(|x, y, _, _| {
        // Its corners, one after the other.
        const EDGE: [[f32; 2]; 5] = [[0.10, 0.92], [0.34, 0.18], [0.12, -0.90], [-0.26, -0.34], [-0.22, 0.30]];
        let mut inside = f32::MAX;
        for n in 0..EDGE.len() {
            let (a, b) = (EDGE[n], EDGE[(n + 1) % EDGE.len()]);
            let way = [b[0] - a[0], b[1] - a[1]];
            let long = way[0].hypot(way[1]);
            inside = inside.min(((a[1] - y) * way[0] - (a[0] - x) * way[1]) / long);
        }
        let facet = bell(x - 0.04 - 0.06 * y, 0.012) * smooth(0., 0.05, inside);
        let body = smooth(0., 0.015, inside) * (0.35 + 0.35 * smooth(-0.3, 0.6, x + 0.3 * y));
        let edge = bell(inside - 0.012, 0.018);
        let glow = 0.4 * (-((-inside).max(0.) / 0.05)).exp() * if inside < 0. { 1. } else { 0. };
        ((0.44 + 0.5 * edge + 0.3 * facet).min(1.), (body + edge + 0.6 * facet + glow).min(1.) * framed(x, y))
    })
}

// ---- the file

fn draws() -> [fn() -> Vec<Dot>; 16] {
    [blade, swing, crescent, star, || plasma(311), || plasma(733), beam, arcs, shock, dome, veins, burst, streak, glow, wisp, shard]
}

/// All of them on one sheet, line by line.
pub fn whole() -> Vec<Dot> {
    let draws = draws();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(vec![Vec::new(); draws.len()]);
    // A few at a time: the game starts at the same moment.
    let hands = std::thread::available_parallelism().map_or(2, |all| (all.get() / 3).clamp(1, 4));
    std::thread::scope(|scope| {
        for _ in 0..hands {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(draw) = draws.get(n) else { break };
                let picture = draw();
                if let Ok(mut done) = done.lock() {
                    done[n] = picture;
                }
            });
        }
    });
    let done = done.into_inner().unwrap_or_default();
    let mut all = vec![(0., 0.); SIDE * SIDE];
    for (n, picture) in done.iter().enumerate().filter(|one| one.1.len() == CELL * CELL) {
        let from = (n / 4) * CELL * SIDE + (n % 4) * CELL;
        for y in 0..CELL {
            all[from + y * SIDE..from + y * SIDE + CELL].copy_from_slice(&picture[y * CELL..(y + 1) * CELL]);
        }
    }
    all
}

/// Four by four dots as the graphics card wants them (DXT5): eight steps of how thick, four of how hot.
fn block(dots: [Dot; 16], out: &mut Vec<u8>) {
    let thick = dots.map(|dot| (dot.1.clamp(0., 1.) * 255.).round() as i32);
    let (low, high) = (*thick.iter().min().unwrap_or(&0), *thick.iter().max().unwrap_or(&0));
    out.extend([high as u8, low as u8]);
    let mut bits = 0u64;
    for (n, dot) in thick.iter().enumerate() {
        // From the most to the least in seven steps, and how the format numbers those.
        let step = if high > low { ((high - dot) * 7 + (high - low) / 2) / (high - low) } else { 0 };
        let number = match step { 0 => 0, 7 => 1, step => step + 1 } as u64;
        bits |= number << (3 * n);
    }
    out.extend(&bits.to_le_bytes()[..6]);
    // What isn't there has no colour of its own.
    let seen = || dots.iter().filter(|dot| dot.1 > 0.004).map(|dot| dot.0.clamp(0., 1.));
    let (cold, hot) = (seen().fold(1f32, f32::min).min(seen().fold(0f32, f32::max)), seen().fold(0f32, f32::max));
    let grey = |much: f32| ((much * 31.).round() as u16) << 11 | ((much * 63.).round() as u16) << 5 | (much * 31.).round() as u16;
    let (a, b) = (grey(hot), grey(cold));
    out.extend(a.to_le_bytes());
    out.extend(b.to_le_bytes());
    let mut bits = 0u32;
    if a > b {
        for (n, dot) in dots.iter().enumerate() {
            let step = (((hot - dot.0) / (hot - cold)).clamp(0., 1.) * 3.).round() as usize;
            bits |= [0u32, 2, 3, 1][step] << (2 * n);
        }
    }
    out.extend(bits.to_le_bytes());
}

/// Half as large. How hot a dot is counts as much as there is of it.
fn smaller(from: &[Dot], side: usize) -> Vec<Dot> {
    let half = side / 2;
    (0..half * half).map(|n| {
        let (x, y) = (n % half * 2, n / half * 2);
        let four = [from[y * side + x], from[y * side + x + 1], from[(y + 1) * side + x], from[(y + 1) * side + x + 1]];
        let thick: f32 = four.iter().map(|dot| dot.1).sum();
        let hot = if thick > 1e-4 { four.iter().map(|dot| dot.0 * dot.1).sum::<f32>() / thick } else { four[0].0 };
        (hot, thick / 4.)
    }).collect()
}

fn sheet() -> Vec<u8> {
    let mut out = vec![0u8; 128];
    let mut puts = |at: usize, what: u32| out[at..at + 4].copy_from_slice(&what.to_le_bytes());
    puts(0, u32::from_le_bytes(*b"DDS "));
    for (at, what) in [(4, 124), (8, 0xa1007), (12, SIDE as u32), (16, SIDE as u32), (20, (SIDE * SIDE) as u32), (28, LEVELS as u32), (76, 32), (80, 4), (84, u32::from_le_bytes(*b"DXT5")), (108, 0x40_1008)] {
        puts(at, what);
    }
    let (mut dots, mut side) = (whole(), SIDE);
    for level in 0..LEVELS {
        if level > 0 {
            (dots, side) = (smaller(&dots, side), side / 2);
        }
        for by in (0..side).step_by(4) {
            for bx in (0..side).step_by(4) {
                block(std::array::from_fn(|n| dots[(by + n / 4) * side + bx + n % 4]), &mut out);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dots of the first level, read back from the file as the graphics card does it.
    fn read(file: &[u8]) -> Vec<Dot> {
        let mut all = vec![(0., 0.); SIDE * SIDE];
        for (n, block) in file[128..].chunks_exact(16).take((SIDE / 4) * (SIDE / 4)).enumerate() {
            let (a, b) = (f32::from(block[0]), f32::from(block[1]));
            let bits = u64::from_le_bytes([block[2], block[3], block[4], block[5], block[6], block[7], 0, 0]);
            let hot = |at: usize| f32::from((u16::from_le_bytes([block[at], block[at + 1]]) >> 5) & 63) / 63.;
            let (hots, which) = ((hot(8), hot(10)), u32::from_le_bytes([block[12], block[13], block[14], block[15]]));
            for k in 0..16 {
                let step = (bits >> (3 * k)) & 7;
                let thick = match step { 0 => a, 1 => b, step => a + (b - a) * (step - 1) as f32 / 7. } / 255.;
                let hot = hots.0 + (hots.1 - hots.0) * [0., 1., 1. / 3., 2. / 3.][(which >> (2 * k) & 3) as usize];
                all[(n / (SIDE / 4) * 4 + k / 4) * SIDE + n % (SIDE / 4) * 4 + k % 4] = (hot, thick);
            }
        }
        all
    }

    #[test]
    fn every_picture_is_there_and_ends_before_its_edge() {
        let began = std::time::Instant::now();
        begin();
        let file = SHEET.get_or_init(sheet);
        println!("energy pictures: {:.2} s, {} bytes", began.elapsed().as_secs_f32(), file.len());
        assert_eq!(file.len(), 128 + (0..LEVELS).map(|level| (SIDE >> level) * (SIDE >> level)).sum::<usize>());
        assert!(file.starts_with(b"DDS ") && &file[84..88] == b"DXT5");
        let dots = read(file);
        for n in 0..16 {
            let at = |x: usize, y: usize| dots[(n / 4 * CELL + y) * SIDE + n % 4 * CELL + x];
            let much = (0..CELL * CELL).map(|k| at(k % CELL, k / CELL).1).sum::<f32>() / (CELL * CELL) as f32;
            let hottest = (0..CELL * CELL).map(|k| at(k % CELL, k / CELL)).filter(|dot| dot.1 > 0.5).map(|dot| dot.0).fold(0., f32::max);
            println!("picture {n:2}: {much:.3} of it, hottest {hottest:.2}");
            assert!((0.01..0.6).contains(&much) && (hottest > 0.7 || n == 13 || n == 14), "picture {n}");
            // Three of them go on where they end: to the sides, or the newest edge of a trail.
            let edges = |k: usize| [at(k, 0), at(k, CELL - 1), at(0, k), at(CELL - 1, k)].map(|dot| dot.1);
            for k in 0..CELL {
                let [top, bottom, left, right] = edges(k);
                assert!(top < 0.05 && bottom < 0.05, "picture {n} is cut off");
                assert!([1, 6, 7].contains(&n) || left < 0.05 && right < 0.05, "picture {n} is cut off at its side");
            }
            // What repeats does so without a seam.
            if n == 6 || n == 7 {
                assert!((0..CELL).all(|y| (0..CELL / 2).step_by(7).all(|x| (at(x, y).1 - at(x + CELL / 2, y).1).abs() < 0.04)), "picture {n} has a seam");
            }
        }
        if let Some(folder) = std::env::var_os("DCUO_ENERGY_FRAMES").map(std::path::PathBuf::from) {
            std::fs::write(folder.join("ENERGY.DDS"), file).unwrap();
        }
    }
}
