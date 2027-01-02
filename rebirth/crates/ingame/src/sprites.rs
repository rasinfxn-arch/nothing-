//! What burns, smokes, strikes and flies about around a boss: flames in the streets and on the roofs, with pillars of smoke over
//! them; lightning; and with every blow dust, stones, a ring and a ball of fire. Whoever dives into the ground makes the same.
//!
//! The pictures are the player's own (`tools/boss_vfx.py`, the folder `VFX` of the content); without them there is nothing of this.
//! Everything here is a flat picture that stands in the world and looks at the camera, or lies on the ground. `shade` draws them
//! into the game's picture, behind whatever is nearer.
use crate::doom;
use crate::shade::Camera;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

type Vector = [f32; 3];

/// The sheets, in the order they are kept in.
pub const SHEETS: [&str; 6] = ["FLAMES", "BURST", "PARTS", "BOLTS", "CRACKS", "SHOTS"];
const FLAMES: usize = 0;
const BURST: usize = 1;
pub const PARTS: usize = 2;
pub const BOLTS: usize = 3;
const CRACKS: usize = 4;
/// It came later: whoever hasn't got it sees everything else.
pub const SHOTS: usize = 5;
/// What is on the third of them, four beside each other.
pub const SMOKE: u8 = 0;
const DUST: u8 = 1;
pub const ASHES: u8 = 3;
pub const LIGHT: u8 = 4;
const RING: u8 = 5;
pub const GLOW: u8 = 6;
pub const THICK: u8 = 7;
const LEAF: u8 = 8;
const STONE: u8 = 12;
/// Seconds a crack in the ground is there.
const CRACKED: f32 = 10.;
/// And a hole in a wall, with what burns in it.
const HOLED: f32 = 24.;
const WALL: f32 = 100.;

/// A meter in the game's units.
pub const M: f32 = 100.;
const ORANGE: Vector = [1., 0.46, 0.12];
/// So many bits fly about at most.
const MOST: usize = 420;

/// One corner of a picture as the card gets it: where (across and up in the picture, both times how far away it is; and that), where
/// on the sheet, how far things may be from it until it is gone, how much it is painted, how much it only adds light; its colour. For what lies on
/// the ground also its middle, as seen from the camera, and how it is turned.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Corner(pub [f32; 16]);

/// Something flat: which sheet, and its two triangles.
pub struct Flat {
    pub sheet: usize,
    /// It is laid over the ground, whatever that is like.
    pub lies: bool,
    /// The hero hides it only where the hero really is in front of it. Everything else never comes over the hero.
    pub over: bool,
    far: f32,
    pub corners: [Corner; 6],
}

/// How something flat stands in the world.
#[derive(Clone, Copy, PartialEq)]
pub enum Stands {
    /// It faces the camera, turned that much.
    Faces(f32),
    /// It stands upright on its place, and only turns around to the camera.
    Upright,
    /// It lies on the ground, turned that much; or on a wall, with a hundred more than the way that looks.
    Lies(f32),
    /// It goes along a line, half as long as that and in its middle, and turns its flat side to the camera.
    Along(Vector),
    /// The same, but it stands upright on it, like a fence.
    Fence(Vector),
    /// It lies in the air between these two ways, each as long as one: a sheet, whoever looks at it. Where the first way begins it is only
    /// so much as wide as where it ends.
    Sheet(Vector, Vector, f32),
}

#[derive(Clone, Copy)]
pub struct Look {
    pub sheet: usize,
    /// Its place on the sheet: left, top, right, bottom.
    pub part: [f32; 4],
    pub at: Vector,
    /// Half its width and height.
    pub size: [f32; 2],
    pub stands: Stands,
    pub colour: [f32; 4],
    pub paint: f32,
    pub adds: f32,
    pub soft: f32,
}

/// Something that flies about for a moment.
#[derive(Clone, Copy)]
pub struct Bit {
    pub thing: u8,
    /// A ball of fire instead: all moments of it, one after the other. Or a crack in the ground: one of two, or the glow in it.
    pub burst: bool,
    pub crack: Option<u8>,
    pub at: Vector,
    pub speed: Vector,
    pub pulls: f32,
    pub slows: f32,
    pub age: f32,
    pub lasts: f32,
    pub size: [f32; 2],
    pub roll: f32,
    pub turns: f32,
    pub colour: [f32; 4],
    pub paint: f32,
    pub adds: f32,
    pub lies: bool,
    /// Below this it doesn't fall.
    pub ground: f32,
}

struct Bolt {
    at: Vector,
    age: f32,
    which: u8,
    high: f32,
}

struct All {
    /// Where it burns: a place, how high the flames are, all in the game's units.
    fires: Vec<[f32; 4]>,
    /// How much of it burns now, 0 to 1; in which way and colour.
    how: f32,
    kind: u8,
    colour: Vector,
    bits: Vec<Bit>,
    /// What stays longer: cracks and holes; and flames in them: where, how high, since when, for how long.
    marks: Vec<Bit>,
    blazes: Vec<(Vector, f32, f32, f32)>,
    bolts: Vec<Bolt>,
    time: f32,
    next_bolt: f32,
    /// The last blow the server told of.
    blow: u64,
    dice: u32,
}

static ALL: Mutex<All> = Mutex::new(All { fires: Vec::new(), how: 0., kind: 0, colour: ORANGE, bits: Vec::new(), marks: Vec::new(), blazes: Vec::new(), bolts: Vec::new(), time: 0., next_bolt: 2., blow: 0, dice: 1 });

/// The sheets of this computer, as files, and which of those that not everybody has are there. None: there are none, or not all of them.
fn found() -> Option<&'static (Vec<Vec<u8>>, [bool; 2])> {
    static FILES: OnceLock<Option<(Vec<Vec<u8>>, [bool; 2])>> = OnceLock::new();
    FILES.get_or_init(|| {
        let content = std::env::var_os("DCUO_CONTENT").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("APPDATA")?).join("dcuo-rebirth").join("content")))?;
        let read = |name: &&str| std::fs::read(content.join("VFX").join(format!("{name}.DDS"))).ok().filter(|file| file.len() > 128 && file.starts_with(b"DDS ") && &file[84..88] == b"DXT5");
        let mut all = SHEETS[..SHOTS].iter().map(read).collect::<Option<Vec<_>>>()?;
        // Not everybody has the others. In the place of one that isn't there is another, so that each keeps its number; nobody draws with it.
        let more: Vec<_> = SHEETS[SHOTS..].iter().chain(&crate::force::ART).map(read).collect();
        let there = [more[0].is_some(), more[1..].iter().all(Option::is_some)];
        for file in more {
            let file = file.unwrap_or_else(|| all[BOLTS].clone());
            all.push(file);
        }
        Some((all, there))
    }).as_ref()
}

pub fn files() -> Option<&'static Vec<Vec<u8>>> {
    found().map(|found| &found.0)
}

/// Whether there is the sheet for what is shot.
fn has_shots() -> bool {
    found().is_some_and(|found| found.1[0])
}

/// Whether there are the sheets of `force`.
pub fn has_lightning() -> bool {
    found().is_some_and(|found| found.1[1])
}

// ---- for `force`: flat things between two places, before the camera, and on the ground

/// Which part of a sheet each corner of a band shows: at its beginning on both sides, and at its end.
pub type Corners = [[f32; 2]; 4];

pub trait Part {
    fn corners(self) -> Corners;
}
impl Part for [f32; 4] {
    /// As it stands: the top of the picture is the end.
    fn corners(self) -> Corners {
        let [left, top, right, bottom] = self;
        [[left, bottom], [right, bottom], [left, top], [right, top]]
    }
}
impl Part for Corners {
    fn corners(self) -> Corners {
        self
    }
}

/// Turned, so that what goes to the right in the picture goes from the beginning to the end.
pub fn lying([left, top, right, bottom]: [f32; 4]) -> Corners {
    [[left, top], [left, bottom], [right, top], [right, bottom]]
}

/// Mirrored or not.
pub fn turned([left, top, right, bottom]: [f32; 4], yes: bool) -> [f32; 4] {
    if yes { [right, top, left, bottom] } else { [left, top, right, bottom] }
}

/// A soft line: the glow, cut through its middle.
pub fn line() -> Corners {
    let [left, top, right, bottom] = cell(GLOW);
    let middle = (top + bottom) / 2.;
    [[left, middle], [right, middle], [left, middle], [right, middle]]
}

/// Light from one place to another, half as wide as said, turned to the camera.
#[allow(clippy::too_many_arguments)]
pub fn band(camera: &Camera, from: Vector, to: Vector, wide: f32, part: impl Part, sheet: usize, colour: [f32; 4], soft: f32) -> Option<Flat> {
    let way = plus(to, from, -1.);
    let middle: Vector = std::array::from_fn(|n| (from[n] + to[n]) / 2. - camera.at[n]);
    let side = [way[1] * middle[2] - way[2] * middle[1], way[2] * middle[0] - way[0] * middle[2], way[0] * middle[1] - way[1] * middle[0]];
    let long = side.iter().map(|part| part * part).sum::<f32>().sqrt();
    let far = (0..3).map(|n| middle[n] * camera.ahead[n]).sum::<f32>();
    // Right before one's eyes it would be all there is.
    let alpha = colour[3] * ((far - 90.) / 260.).clamp(0., 1.);
    if long < 1e-3 || !long.is_finite() || alpha < 0.006 {
        return None;
    }
    let side = side.map(|part| part / long * wide);
    let part = part.corners();
    let corner = |at: Vector, sign: f32, uv: [f32; 2]| {
        let at: Vector = std::array::from_fn(|n| at[n] + side[n] * sign - camera.at[n]);
        let along = |axis: Vector| (0..3).map(|n| at[n] * axis[n]).sum::<f32>();
        Corner([along(camera.right) * camera.lens[0], along(camera.up) * camera.lens[1], along(camera.ahead), uv[0], uv[1], soft, 0., 1., colour[0], colour[1], colour[2], alpha, 0., 0., 0., 0.])
    };
    let [a, b, c, d] = [corner(from, -1., part[0]), corner(from, 1., part[1]), corner(to, -1., part[2]), corner(to, 1., part[3])];
    Some(Flat { sheet, lies: false, over: false, far, corners: [a, b, c, b, d, c] })
}

/// Light that stands across a way, like a hoop one runs through.
pub fn across(camera: &Camera, at: Vector, way: Vector, size: f32, which: u8, sheet: usize, colour: [f32; 4]) -> Option<Flat> {
    let flat = way[0].hypot(way[1]);
    if flat < 0.05 {
        return None;
    }
    let side = [-way[1] / flat, way[0] / flat, 0.];
    let up = [-way[2] * way[0] / flat, -way[2] * way[1] / flat, flat];
    let far = (0..3).map(|n| (at[n] - camera.at[n]) * camera.ahead[n]).sum::<f32>();
    let alpha = colour[3] * ((far - 90.) / 260.).clamp(0., 1.);
    if alpha < 0.006 {
        return None;
    }
    let part = cell(which).corners();
    let corner = |right: f32, high: f32, uv: [f32; 2]| {
        let at: Vector = std::array::from_fn(|n| at[n] + (side[n] * right + up[n] * high) * size - camera.at[n]);
        let along = |axis: Vector| (0..3).map(|n| at[n] * axis[n]).sum::<f32>();
        Corner([along(camera.right) * camera.lens[0], along(camera.up) * camera.lens[1], along(camera.ahead), uv[0], uv[1], 60., 0., 1., colour[0], colour[1], colour[2], alpha, 0., 0., 0., 0.])
    };
    let [a, b, c, d] = [corner(-1., -1., part[0]), corner(1., -1., part[1]), corner(-1., 1., part[2]), corner(1., 1., part[3])];
    Some(Flat { sheet, lies: false, over: false, far, corners: [a, b, c, b, d, c] })
}

/// Light that faces the camera, half as large as said.
#[allow(clippy::too_many_arguments)]
pub fn faces(camera: &Camera, at: Vector, size: f32, roll: f32, which: u8, sheet: usize, colour: [f32; 4], soft: f32) -> Option<Flat> {
    Look { sheet, part: cell(which), at, size: [size; 2], stands: Stands::Faces(roll), colour, paint: 0., adds: 1., soft }.flat(camera)
}

pub fn ground(camera: &Camera, at: Vector, size: f32, which: u8, sheet: usize, colour: [f32; 4]) -> Option<Flat> {
    Look { sheet, part: cell(which), at, size: [size; 2], stands: Stands::Lies(0.), colour, paint: 0., adds: 1., soft: 80. }.flat(camera)
}

// ---- for `energy`: the same, painted in a colour, white where it is hottest

/// Light that faces the camera. `adds`: how much of it only adds light; the rest hides what is behind it.
#[allow(clippy::too_many_arguments)]
pub fn lit(camera: &Camera, at: Vector, size: f32, roll: f32, which: u8, sheet: usize, colour: [f32; 4], adds: f32, soft: f32) -> Option<Flat> {
    Look { sheet, part: cell(which), at, size: [size; 2], stands: Stands::Faces(roll), colour, paint: 1., adds, soft }.flat(camera)
}

/// The same on the ground, turned that much.
#[allow(clippy::too_many_arguments)]
pub fn laid(camera: &Camera, at: Vector, size: f32, turn: f32, which: u8, sheet: usize, colour: [f32; 4], adds: f32) -> Option<Flat> {
    Look { sheet, part: cell(which), at, size: [size; 2], stands: Stands::Lies(turn), colour, paint: 1., adds, soft: 80. }.flat(camera)
}

/// A picture between any four places: its beginning on both sides, and its end. A thickness for each of them.
#[allow(clippy::too_many_arguments)]
pub fn patch(camera: &Camera, places: [Vector; 4], part: impl Part, sheet: usize, colour: Vector, thick: [f32; 4], adds: f32, soft: f32) -> Option<Flat> {
    let along = |at: &Vector, axis: Vector| (0..3).map(|n| (at[n] - camera.at[n]) * axis[n]).sum::<f32>();
    let far = places.map(|at| along(&at, camera.ahead));
    // Right before one's eyes it would be all there is.
    let near = ((far.iter().copied().fold(f32::MAX, f32::min) - 60.) / 160.).clamp(0., 1.);
    if near <= 0. || thick.iter().all(|part| *part < 0.006) || !places.iter().flatten().all(|part| part.is_finite()) {
        return None;
    }
    let part = part.corners();
    let corner = |n: usize| Corner([along(&places[n], camera.right) * camera.lens[0], along(&places[n], camera.up) * camera.lens[1], far[n], part[n][0], part[n][1], soft, 1., adds, colour[0], colour[1], colour[2], thick[n] * near, 0., 0., 0., 0.]);
    let [a, b, c, d] = [corner(0), corner(1), corner(2), corner(3)];
    Some(Flat { sheet, lies: false, over: false, far: far.iter().sum::<f32>() / 4., corners: [a, b, c, b, d, c] })
}

/// The two sides of something so wide that goes from one place to another and is turned to the camera.
pub fn sides(camera: &Camera, from: Vector, to: Vector, wide: [f32; 2]) -> Option<[Vector; 4]> {
    let way = plus(to, from, -1.);
    let middle: Vector = std::array::from_fn(|n| (from[n] + to[n]) / 2. - camera.at[n]);
    let side = [way[1] * middle[2] - way[2] * middle[1], way[2] * middle[0] - way[0] * middle[2], way[0] * middle[1] - way[1] * middle[0]];
    let long = side.iter().map(|part| part * part).sum::<f32>().sqrt();
    if long < 1e-3 || !long.is_finite() {
        return None;
    }
    let side = side.map(|part| part / long);
    Some([plus(from, side, -wide[0]), plus(from, side, wide[0]), plus(to, side, -wide[1]), plus(to, side, wide[1])])
}

impl Flat {
    /// The hero is no more than anything else in the world to it.
    pub fn over(mut self) -> Self {
        self.over = true;
        self
    }

    /// The same in the picture, but so much nearer that nothing of the world hides it: only the hero does.
    pub fn before(mut self, share: f32) -> Self {
        for corner in &mut self.corners {
            corner.0[..3].iter_mut().for_each(|part| *part *= share);
        }
        self
    }
}

pub fn cell(n: u8) -> [f32; 4] {
    let (x, y) = (f32::from(n % 4) / 4., f32::from(n / 4) / 4.);
    [x + 0.002, y + 0.002, x + 0.248, y + 0.248]
}

/// One of eight by eight moments.
fn moment(n: u32) -> [f32; 4] {
    let (x, y) = ((n % 8) as f32 / 8., (n / 8 % 8) as f32 / 8.);
    [x + 0.001, y + 0.001, x + 0.124, y + 0.124]
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

/// The way from one place to another.
pub fn moved(from: Vector, to: Vector) -> Vector {
    std::array::from_fn(|n| to[n] - from[n])
}

fn seed(n: usize) -> f32 {
    (n as f32 * 0.618_034 + 0.13).fract()
}

impl Look {
    /// Its two triangles, if the camera can see any of it.
    pub fn flat(&self, camera: &Camera) -> Option<Flat> {
        let [w, h] = self.size;
        let (right, up) = match self.stands {
            Stands::Faces(roll) => {
                let (s, c) = roll.sin_cos();
                (plus(camera.right.map(|x| x * c), camera.up, s), plus(camera.up.map(|x| x * c), camera.right, -s))
            }
            Stands::Upright => {
                let (x, y) = (camera.right[0], camera.right[1]);
                let long = x.hypot(y).max(0.01);
                ([x / long, y / long, 0.], [0., 0., 1.])
            }
            Stands::Lies(_) => (camera.right, camera.up),
            Stands::Sheet(along, aside, _) => (along, aside),
            Stands::Fence(half) => {
                let long = half.iter().map(|part| part * part).sum::<f32>().sqrt().max(0.01);
                (half.map(|part| part / long), [0., 0., 1.])
            }
            Stands::Along(half) => {
                let long = |v: Vector| v.iter().map(|part| part * part).sum::<f32>().sqrt().max(0.01);
                let (axis, to) = (half.map(|part| part / long(half)), moved(camera.at, self.at));
                let across = [axis[1] * to[2] - axis[2] * to[1], axis[2] * to[0] - axis[0] * to[2], axis[0] * to[1] - axis[1] * to[0]];
                (axis, across.map(|part| part / long(across)))
            }
        };
        // Upright ones stand on their place, others have it in their middle.
        let low = if self.stands == Stands::Upright { 0. } else { -h };
        let way = |at: Vector| {
            let from: Vector = std::array::from_fn(|n| at[n] - camera.at[n]);
            let along = |axis: Vector| (0..3).map(|n| from[n] * axis[n]).sum::<f32>();
            [along(camera.right) * camera.lens[0], along(camera.up) * camera.lens[1], along(camera.ahead)]
        };
        let middle = way(self.at);
        let reach = w.max(h) * 2.;
        if let Stands::Lies(turn) = self.stands {
            return self.lies(camera, middle, turn);
        }
        // Behind the camera, or far beside what it sees.
        if middle[2] < 40. || [0, 1].iter().any(|n| middle[*n].abs() > middle[2].max(0.) + reach * camera.lens[*n]) {
            return None;
        }
        // Right before one's eyes it would be all there is.
        let near = ((middle[2] - 60.) / (0.8 * w + 120.)).clamp(0., 1.);
        let colour = [self.colour[0], self.colour[1], self.colour[2], self.colour[3] * near];
        if colour[3] < 0.004 {
            return None;
        }
        let [left, top, right_, bottom] = self.part;
        let begins = if let Stands::Sheet(_, _, begins) = self.stands { begins } else { 1. };
        let corner = |x: f32, y: f32| {
            let at = way(plus(plus(self.at, right, x * w), up, if y > 0. { h } else { low } * if x < 0. { begins } else { 1. }));
            Corner([at[0], at[1], at[2], if x < 0. { left } else { right_ }, if y > 0. { top } else { bottom }, self.soft, self.paint, self.adds, colour[0], colour[1], colour[2], colour[3], 0., 0., 0., 0.])
        };
        let [a, b, c, d] = [corner(-1., 1.), corner(1., 1.), corner(1., -1.), corner(-1., -1.)];
        Some(Flat { sheet: self.sheet, lies: false, over: false, far: middle[2], corners: [a, b, c, a, c, d] })
    }

    /// Something on the ground: drawn over every part of the picture where it could be.
    fn lies(&self, camera: &Camera, middle: Vector, turn: f32) -> Option<Flat> {
        let (half, colour) = (self.size[0].max(1.), self.colour);
        let reach = 1.5 * half;
        if middle[2] < -reach || colour[3] < 0.004 || middle[2] > 40_000. {
            return None;
        }
        // From within it is everywhere.
        let (away, box_) = if middle[2] < reach * 1.2 + 60. {
            (100., [-1., 1., 1., -1.])
        } else {
            let near = middle[2] - reach;
            let [x, y] = [0, 1].map(|n| [(middle[n] - reach * camera.lens[n]) / if middle[n] < reach * camera.lens[n] { near } else { middle[2] + reach }, (middle[n] + reach * camera.lens[n]) / if middle[n] > -reach * camera.lens[n] { near } else { middle[2] + reach }]);
            (100., [x[0].max(-1.), y[1].min(1.), x[1].min(1.), y[0].max(-1.)])
        };
        if box_[0] >= box_[2] || box_[3] >= box_[1] {
            return None;
        }
        let from: Vector = std::array::from_fn(|n| self.at[n] - camera.at[n]);
        // Where it is on the sheet in thousandths, with whether that is a quarter or half of it in what is left of the number.
        let part = if self.sheet == CRACKS { 0.5 } else { 0.25 };
        let place = [self.part[0], self.part[1]].map(|at| ((at / part).floor() * part * 1000. + if part > 0.4 { 0.5 } else { 0.1 }) / 1000.);
        let corner = |x: f32, y: f32| Corner([x * away, y * away, away, place[0], place[1], half, self.paint, self.adds, colour[0], colour[1], colour[2], colour[3], from[0], from[1], from[2], turn]);
        let [left, top, right, bottom] = box_;
        let [a, b, c, d] = [corner(left, top), corner(right, top), corner(right, bottom), corner(left, bottom)];
        Some(Flat { sheet: self.sheet, lies: true, over: false, far: middle[2] + half, corners: [a, b, c, a, c, d] })
    }
}

impl Bit {
    fn look(&self) -> Look {
        let share = (self.age / self.lasts).clamp(0., 1.);
        let size = self.size[0] + (self.size[1] - self.size[0]) * share.sqrt();
        // It comes up quickly, and fades.
        let there = if self.thing >= STONE && !self.burst { ((1. - share) * 6.).min(1.) } else { (share * 14.).min(1.) * (1. - share).powf(if self.adds > 0.5 { 1.4 } else { 0.8 }) };
        let part = match self.crack {
            // The black in a hole is the shape of a glow, without its light.
            Some(4) => cell(GLOW),
            Some(n) => [f32::from(n % 2) * 0.5, f32::from(n / 2) * 0.5, 0., 0.],
            None if self.burst => moment((share * 63.) as u32),
            None => cell(self.thing),
        };
        // A crack is there at once, and goes at its end; the glow in it dies down before.
        let there = match self.crack {
            Some(0 | 1 | 4) => ((self.lasts - self.age) / 0.8).clamp(0., 1.),
            Some(_) => (1. - share).powf(1.6),
            None => there,
        };
        let size = if self.crack.is_some() { self.size[1] * (0.55 + 0.45 * (self.age * 7.).min(1.)) } else { size };
        let stands = if self.lies { Stands::Lies(self.roll) } else { Stands::Faces(self.roll) };
        Look {
            sheet: if self.crack.is_some_and(|n| n < 4) { CRACKS } else if self.burst { BURST } else { PARTS }, part, at: self.at, size: [size, size], stands,
            colour: [self.colour[0], self.colour[1], self.colour[2], self.colour[3] * if self.burst { (4. * (1. - share)).min(1.) } else { there }],
            paint: self.paint, adds: self.adds, soft: (size * 0.5).clamp(15., 260.),
        }
    }
}

/// 0 to 1, another one every time.
pub fn roll(dice: &mut u32) -> f32 {
    *dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*dice >> 8) as f32 / 16_777_216.
}

impl All {

    /// The colour flames have with this one, and how much they are painted with it.
    fn flame(&self) -> (Vector, f32) {
        // Fire, falling stars and blood burn as fire does, others in their own light.
        if matches!(self.kind, 0 | 3 | 5 | 6) { (ORANGE, 0.) } else { (self.colour.map(|part| 0.12 + 0.95 * part), 1.) }
    }

    /// Something heavy hits the ground there, and that far around.
    fn hits(&mut self, at: Vector, reach: f32, fire: bool) {
        let size = reach.clamp(3. * M, 24. * M);
        let ((light, paint), ground, how, colour) = (self.flame(), at[2], self.how, self.colour);
        let Self { bits, marks, dice, .. } = self;
        let blank = Bit {
            thing: LIGHT, burst: false, crack: None, at: plus(at, [0., 0., 1.], 0.12 * size), speed: [0.; 3], pulls: 0., slows: 0., age: 0., lasts: 0.28, size: [0.5 * size, 1.5 * size], roll: 6.3 * roll(dice), turns: 0.,
            colour: [light[0], light[1], light[2], 0.9], paint: 0., adds: 1., lies: false, ground: f32::MIN,
        };
        bits.push(blank);
        bits.push(Bit { thing: RING, at: plus(at, [0., 0., 1.], 25.), size: [0.15 * size, 1.7 * size], lasts: 0.9, lies: true, colour: [light[0], light[1], light[2], 0.8], ..blank });
        bits.push(Bit { thing: GLOW, at: plus(at, [0., 0., 1.], 20.), size: [size, 1.4 * size], lasts: 3.5, lies: true, colour: [light[0], light[1], light[2], 0.55], ..blank });
        if fire {
            bits.push(Bit { burst: true, at: plus(at, [0., 0., 1.], 0.42 * size), size: [0.55 * size, 1.05 * size], lasts: 1.9, colour: if paint > 0. { [light[0], light[1], light[2], 1.] } else { [1.3, 1.2, 1.1, 1.] }, paint, adds: 0.35, ..blank });
        }
        // The ground breaks open, and closes again after some seconds.
        let (which, turned, wide) = (u8::from(roll(dice) > 0.5), 6.3 * roll(dice), 0.95 * size);
        let crack = Bit { crack: Some(which), size: [wide, wide], lasts: CRACKED, lies: true, roll: turned, colour: [1., 1., 1., 0.97], adds: 0., at, ..blank };
        marks.push(crack);
        marks.push(Bit { crack: Some(which + 2), lasts: 0.7 * CRACKED, colour: [light[0], light[1], light[2], 0.8], paint: 1., adds: 1., ..crack });
        // Dust rolls out over the ground, and hangs there.
        let earth = std::array::from_fn::<f32, 3, _>(|n| [0.46, 0.41, 0.36][n] * (0.55 + 0.45 * if how > 0.1 { colour[n] } else { 1. }));
        for n in 0..16 {
            let (turn, fast) = ((n as f32 + roll(dice)) * std::f32::consts::TAU / 16., (0.7 + 0.8 * roll(dice)) * size);
            bits.push(Bit {
                thing: if n % 3 == 0 { THICK } else { [SMOKE, DUST][n % 2] }, at: plus(at, [turn.cos(), turn.sin(), 0.7], 0.12 * size), speed: [turn.cos() * fast, turn.sin() * fast, (0.10 + 0.30 * roll(dice)) * size], slows: 1.9, lasts: 3.4 + 3. * roll(dice),
                size: [0.12 * size, (0.50 + 0.32 * roll(dice)) * size], roll: 6.3 * roll(dice), turns: roll(dice) - 0.5, colour: [earth[0], earth[1], earth[2], 0.62], adds: 0., ..blank
            });
        }
        // And stones fly up.
        for n in 0..34 {
            let (turn, out, up) = (6.3 * roll(dice), (0.15 + 0.75 * roll(dice)) * size.min(14. * M), (9. + 15. * roll(dice)) * M * (0.6 + size / (30. * M)));
            let (large, dark) = ((0.08 + 0.45 * roll(dice).powi(3)) * (0.7 + size / (14. * M)) * M, 0.30 + 0.30 * roll(dice));
            let (turned, turns) = (6.3 * roll(dice), 9. * (roll(dice) - 0.5));
            bits.push(Bit {
                thing: STONE + n % 4, at: plus(at, [turn.cos(), turn.sin(), 0.5], 0.10 * size), speed: [turn.cos() * out, turn.sin() * out, up], pulls: 24. * M, lasts: 5. + 4. * roll(dice),
                size: [large, large], roll: turned, turns, colour: [dark, dark * 0.95, dark * 0.9, 1.], adds: 0., ground: ground + large * 0.5, ..blank
            });
        }
        for _ in 0..3 {
            let (turned, up) = (6.3 * roll(dice), (0.3 + 0.4 * roll(dice)) * size);
            bits.push(Bit { thing: ASHES, at: plus(at, [0., 0., 1.], 0.3 * size), speed: [0., 0., up], slows: 1., lasts: 2.6, size: [0.5 * size, 1.7 * size], roll: turned, colour: [light[0], light[1], light[2], 0.9], ..blank });
        }
        self.tidy();
    }

    /// The hero got hold of somebody at full speed: a flash, the air bursts, and dust goes on that way.
    fn grabs(&mut self, at: Vector, way: Vector, fire: bool) {
        let Self { bits, dice, .. } = self;
        let at = plus(at, [0., 0., 1.], M);
        let blank = Bit {
            thing: LIGHT, burst: false, crack: None, at, speed: [0.; 3], pulls: 0., slows: 0., age: 0., lasts: 0.22, size: [1.5 * M, 6. * M], roll: 6.3 * roll(dice), turns: 0.,
            colour: [1., 0.86, 0.62, 1.], paint: 0., adds: 1., lies: false, ground: f32::MIN,
        };
        bits.push(blank);
        bits.push(Bit { thing: RING, lasts: 0.45, size: [0.8 * M, 9. * M], colour: [1., 0.95, 0.85, 0.85], ..blank });
        bits.push(Bit { thing: RING, at: plus(at, way, 1.5 * M), lasts: 0.6, size: [0.4 * M, 5.5 * M], colour: [1., 0.7, 0.4, 0.6], ..blank });
        if fire {
            bits.push(Bit { burst: true, speed: way.map(|part| part * 9. * M), slows: 2., lasts: 0.9, size: [1.4 * M, 4. * M], colour: [1.3, 1.2, 1.1, 1.], adds: 0.35, ..blank });
        }
        for n in 0..12 {
            let speed: Vector = std::array::from_fn(|k| way[k] * (6. + 16. * roll(dice)) * M + (roll(dice) - 0.5) * 11. * M);
            let grey = 0.55 + 0.2 * roll(dice);
            bits.push(Bit { thing: [SMOKE, DUST][n % 2], speed, slows: 3., lasts: 0.7 + 0.6 * roll(dice), size: [0.5 * M, (1.8 + 1.6 * roll(dice)) * M], roll: 6.3 * roll(dice), turns: roll(dice) - 0.5, colour: [grey, grey * 0.96, grey * 0.9, 0.5], adds: 0., ..blank });
        }
        self.tidy();
    }

    /// A slab of the street is pushed up out of the ground there, stands, and is gone after a while.
    fn slab(bits: &mut Vec<Bit>, dice: &mut u32, at: Vector, high: f32, lasts: f32) {
        let dark = 0.26 + 0.20 * roll(dice);
        let slows = 9.;
        bits.push(Bit {
            thing: STONE + (roll(dice) * 3.99) as u8, burst: false, crack: None, at: plus(at, [0., 0., 1.], -0.85 * high),
            // It comes to rest with a good part of it still in the ground.
            speed: [0., 0., 1.15 * high * slows], pulls: 0., slows, age: 0., lasts, size: [high, high], roll: 6.3 * roll(dice), turns: 0.,
            colour: [dark, dark * 0.95, dark * 0.9, 1.], paint: 0., adds: 0., lies: false, ground: f32::MIN,
        });
    }

    /// The street breaks open where somebody is plowed through it: both edges go up, stones and dust to the sides and behind.
    fn plows(&mut self, at: Vector, way: Vector, fast: f32) {
        let Self { bits, marks, dice, .. } = self;
        let aside = [-way[1], way[0], 0.];
        let blank = Bit {
            thing: GLOW, burst: false, crack: None, at: plus(at, [0., 0., 1.], 20.), speed: [0.; 3], pulls: 0., slows: 0., age: 0., lasts: 1.6, size: [1.6 * M, 2.4 * M], roll: 0., turns: 0.,
            colour: [ORANGE[0], ORANGE[1], ORANGE[2], 0.55], paint: 0., adds: 1., lies: true, ground: f32::MIN,
        };
        bits.push(blank);
        let (which, turned) = (u8::from(roll(dice) > 0.5), 6.3 * roll(dice));
        let crack = Bit { crack: Some(which), at, size: [(2.4 + roll(dice)) * M; 2], lasts: 0.8 * CRACKED, roll: turned, colour: [1., 1., 1., 0.97], adds: 0., ..blank };
        marks.push(crack);
        if roll(dice) > 0.5 {
            marks.push(Bit { crack: Some(which + 2), lasts: 0.35 * CRACKED, colour: [ORANGE[0], ORANGE[1], ORANGE[2], 0.9], paint: 1., adds: 1., ..crack });
        }
        for side in [-1., 1.] {
            let edge = plus(plus(at, aside, side * (1.3 + 0.5 * roll(dice)) * M), way, (roll(dice) - 0.5) * 1.2 * M);
            let high = (0.35 + 0.45 * roll(dice)) * M;
            let lasts = 5. + 2. * roll(dice);
            Self::slab(bits, dice, edge, high, lasts);
            let out: Vector = std::array::from_fn(|k| aside[k] * side * (2.5 + 5. * roll(dice)) * M - way[k] * 0.12 * fast);
            let (large, dark) = ((0.08 + 0.26 * roll(dice).powi(2)) * M, 0.30 + 0.30 * roll(dice));
            bits.push(Bit { thing: STONE + (roll(dice) * 3.99) as u8, at: plus(edge, [0., 0., 1.], 30.), speed: [out[0], out[1], (6. + 8. * roll(dice)) * M], pulls: 24. * M, lasts: 2.5 + 2. * roll(dice), size: [large, large], roll: 6.3 * roll(dice), turns: 9. * (roll(dice) - 0.5), colour: [dark, dark * 0.95, dark * 0.9, 1.], adds: 0., lies: false, ground: at[2] + 0.5 * large, ..blank });
            bits.push(Bit { thing: if roll(dice) > 0.6 { THICK } else { DUST }, at: plus(edge, [0., 0., 1.], 40.), speed: [out[0] * 0.8, out[1] * 0.8, (1.5 + 2. * roll(dice)) * M], slows: 2., lasts: 1.8 + 1.2 * roll(dice), size: [0.6 * M, (2.2 + 1.4 * roll(dice)) * M], roll: 6.3 * roll(dice), turns: roll(dice) - 0.5, colour: [0.40, 0.36, 0.32, 0.55], adds: 0., lies: false, ..blank });
        }
        self.tidy();
    }

    /// Somebody is smashed into the ground: all that a blow does, and the street comes up in two rings around it.
    fn slams(&mut self, at: Vector, reach: f32, fire: bool) {
        self.hits(at, reach, fire);
        let Self { bits, dice, .. } = self;
        let first = 6.3 * roll(dice);
        for (many, far, high) in [(11, 0.30, 0.085), (15, 0.52, 0.125)] {
            for n in 0..many {
                let turn = first + (n as f32 + 0.6 * roll(dice)) * std::f32::consts::TAU / many as f32;
                let far = far * reach * (0.9 + 0.2 * roll(dice));
                let high = (high * reach * (0.7 + 0.7 * roll(dice))).clamp(0.5 * M, 2.4 * M);
                let lasts = 6.5 + 2. * roll(dice);
                Self::slab(bits, dice, [at[0] + turn.cos() * far, at[1] + turn.sin() * far, at[2]], high, lasts);
            }
        }
        self.tidy();
    }

    /// A wall breaks there, and everything flies that way: out of it.
    fn breaks(&mut self, at: Vector, way: Vector, size: f32) {
        self.holes(at, way, size, true);
    }

    /// `burns`: it goes through; otherwise the wall is only dented, and nothing of it burns.
    fn holes(&mut self, at: Vector, way: Vector, size: f32, burns: bool) {
        let Self { bits, marks, blazes, dice, .. } = self;
        let level = way[0].hypot(way[1]).max(0.01);
        let (out, aside) = ([way[0] / level, way[1] / level, 0.], [-way[1] / level, way[0] / level, 0.]);
        let light = ORANGE;
        let blank = Bit {
            thing: LIGHT, burst: false, crack: None, at: plus(at, out, 0.3 * size), speed: [0.; 3], pulls: 0., slows: 0., age: 0., lasts: 0.3, size: [0.7 * size, 2.2 * size], roll: 6.3 * roll(dice), turns: 0.,
            colour: [light[0], light[1], light[2], 0.95], paint: 0., adds: 1., lies: false, ground: f32::MIN,
        };
        if burns {
            bits.push(blank);
            bits.push(Bit { burst: true, at: plus(at, out, 0.5 * size), speed: out.map(|part| part * 2.2 * size), slows: 2.5, size: [0.8 * size, 1.5 * size], lasts: 1.25, colour: [1.3, 1.2, 1.1, 1.], adds: 0.35, ..blank });
        }
        // The hole: black in its middle, cracks around it, and embers in those for a while.
        let wall = WALL + out[1].atan2(out[0]);
        let which = u8::from(roll(dice) > 0.5);
        let hole = Bit { crack: Some(which), at, size: [1.35 * size; 2], lasts: HOLED, lies: true, roll: wall, colour: [1., 1., 1., 0.97], adds: 0., ..blank };
        marks.push(hole);
        // One that holds is only hollow in its middle.
        marks.push(Bit { crack: Some(4), size: [if burns { 0.95 } else { 0.5 } * size; 2], colour: [0.012, 0.010, 0.009, if burns { 0.97 } else { 0.6 }], ..hole });
        if burns {
            marks.push(Bit { crack: Some(which + 2), lasts: 0.7 * HOLED, colour: [light[0], light[1], light[2], 0.95], paint: 1., adds: 1., ..hole });
        }
        for n in 0..if burns { 4 } else { 0 } {
            let (x, z) = ([-0.42, 0.05, 0.40, -0.12][n] * size, [-0.34, -0.42, -0.26, 0.05][n] * size);
            blazes.push((plus([at[0], at[1], at[2] + z], plus(aside.map(|part| part * x), out, 0.12 * size), 1.), (0.42 + 0.25 * roll(dice)) * size, 0., HOLED * (0.75 + 0.25 * roll(dice))));
        }
        for n in 0..if burns { 15 } else { 9 } {
            let (turn, fast) = (6.3 * roll(dice), (1. + 2.6 * roll(dice)) * size);
            let spread = 0.75 * roll(dice);
            let speed: Vector = std::array::from_fn(|k| out[k] * fast + (aside[k] * turn.cos() + if k == 2 { turn.sin() } else { 0. }) * spread * fast);
            bits.push(Bit { thing: if n % 3 == 0 { THICK } else { [SMOKE, DUST][n % 2] }, at: plus(at, out, 0.15 * size), speed, slows: 2.1, lasts: 3. + 2.6 * roll(dice), size: [0.25 * size, (0.9 + 0.6 * roll(dice)) * size], roll: turn, turns: roll(dice) - 0.5, colour: [0.40, 0.37, 0.34, 0.66], adds: 0., ..blank });
        }
        for n in 0..if burns { 34 } else { 14 } {
            let (turn, fast, spread) = (6.3 * roll(dice), (5. + if burns { 24. } else { 9. } * roll(dice)) * M, 0.7 * roll(dice));
            let speed: Vector = std::array::from_fn(|k| out[k] * fast + (aside[k] * turn.cos() + if k == 2 { turn.sin() + 0.25 } else { 0. }) * spread * fast);
            let (large, dark) = ((0.10 + 0.75 * roll(dice).powi(3)) * M, 0.28 + 0.34 * roll(dice));
            bits.push(Bit { thing: STONE + n % 4, at: plus(plus(at, aside, turn.cos() * 0.4 * size), [0., 0., 1.], turn.sin() * 0.4 * size), speed, pulls: 24. * M, lasts: 2. + 1.6 * roll(dice), size: [large, large], roll: turn, turns: 10. * (roll(dice) - 0.5), colour: [dark, dark * 0.95, dark * 0.9, 1.], adds: 0., ..blank });
        }
        for _ in 0..if burns { 3 } else { 0 } {
            let turned = 6.3 * roll(dice);
            bits.push(Bit { thing: ASHES, speed: out.map(|part| part * 2.5 * size), slows: 1.4, lasts: 1.5, size: [0.6 * size, 2.4 * size], roll: turned, ..blank });
        }
        self.tidy();
    }

    /// A car is hit there and goes off that way, so many meters a second hard: sparks, glass and dust, and pieces of it.
    fn crash(&mut self, at: Vector, speed: Vector, hard: f32) {
        let Self { bits, dice, .. } = self;
        let much = (hard / 35.).clamp(0.3, 1.);
        let blank = Bit {
            thing: LIGHT, burst: false, crack: None, at, speed: [0.; 3], pulls: 0., slows: 0., age: 0., lasts: 0.16, size: [1. * M, (2. + 3. * much) * M], roll: 6.3 * roll(dice), turns: 0.,
            colour: [1., 0.84, 0.6, 0.9], paint: 0., adds: 1., lies: false, ground: f32::MIN,
        };
        bits.push(blank);
        if hard > 25. {
            bits.push(Bit { thing: RING, lasts: 0.35, size: [0.8 * M, 7. * M * much], colour: [1., 0.95, 0.88, 0.5], ..blank });
        }
        let some = |dice: &mut u32, wide: f32, up: f32| -> Vector { std::array::from_fn(|k| speed[k] * (0.3 + 0.6 * roll(dice)) + ((roll(dice) - 0.5) * 2. * wide + if k == 2 { up } else { 0. }) * M) };
        for _ in 0..(10. + 22. * much) as usize {
            bits.push(Bit { speed: some(dice, 9., 3.), pulls: 14. * M, lasts: 0.35 + 0.6 * roll(dice), size: [0.07 * M, 0.03 * M], colour: [1., 0.66, 0.28, 1.], ..blank });
        }
        for n in 0..(8. + 20. * much) as usize {
            // Glass is small and light, what breaks off dark.
            let glass = n % 3 != 0;
            let (size, grey) = if glass { ((0.04 + 0.05 * roll(dice)) * M, 0.75) } else { ((0.08 + 0.22 * roll(dice)) * M, 0.06 + 0.1 * roll(dice)) };
            bits.push(Bit { thing: STONE + (n % 4) as u8, speed: some(dice, 6., 3.5), pulls: 17. * M, lasts: 1.2 + roll(dice), size: [size; 2], roll: 6.3 * roll(dice), turns: 14. * (roll(dice) - 0.5), colour: [grey * 0.94, grey, grey * 1.04, 1.], adds: 0., ..blank });
        }
        for n in 0..(4. + 6. * much) as usize {
            let grey = 0.42 + 0.12 * roll(dice);
            bits.push(Bit { thing: [SMOKE, DUST][n % 2], speed: some(dice, 3., 1.), slows: 2.6, lasts: 0.9 + 0.9 * roll(dice), size: [0.6 * M, (1.8 + 2. * roll(dice)) * M], roll: 6.3 * roll(dice), turns: roll(dice) - 0.5, colour: [grey, grey, grey * 0.97, 0.42], adds: 0., ..blank });
        }
        self.tidy();
    }

    /// Never too much of it: the oldest goes first.
    fn tidy(&mut self) {
        for (some, most) in [(&mut self.bits, MOST), (&mut self.marks, 30)] {
            let many = some.len();
            some.drain(..many.saturating_sub(most));
        }
        let many = self.blazes.len();
        self.blazes.drain(..many.saturating_sub(32));
    }

    fn step(&mut self, seconds: f32, how: f32, near: Option<Vector>) {
        self.time = (self.time + seconds) % 4096.;
        self.how += (how - self.how) * (1. - (-1.2 * seconds).exp());
        if how == 0. && self.how < 0.01 {
            self.fires.clear();
        }
        for bit in &mut self.bits {
            bit.age += seconds;
            let slower = (-bit.slows * seconds).exp();
            bit.speed = bit.speed.map(|part| part * slower);
            bit.speed[2] -= bit.pulls * seconds;
            bit.at = plus(bit.at, bit.speed, seconds);
            bit.roll += bit.turns * seconds;
            if bit.at[2] < bit.ground {
                // A stone jumps once or twice, and lies.
                bit.at[2] = bit.ground;
                bit.speed = [bit.speed[0] * 0.45, bit.speed[1] * 0.45, if bit.speed[2] < -3. * M { bit.speed[2] * -0.32 } else { 0. }];
                bit.turns *= 0.4;
            }
        }
        self.bits.retain(|bit| bit.age < bit.lasts);
        self.marks.iter_mut().for_each(|mark| mark.age += seconds);
        self.marks.retain(|mark| mark.age < mark.lasts);
        self.blazes.iter_mut().for_each(|blaze| blaze.2 += seconds);
        self.blazes.retain(|blaze| blaze.2 < blaze.3);
        self.bolts.iter_mut().for_each(|bolt| bolt.age += seconds);
        self.bolts.retain(|bolt| bolt.age < 0.42);
        // Lightning: again and again with those who bring storms, with all the others only towards the end.
        let often = if matches!(self.kind, 1 | 2) { self.how } else { (self.how - 0.62) * 0.9 };
        self.next_bolt -= seconds;
        if often > 0.05 && self.next_bolt <= 0. && !self.fires.is_empty() {
            self.next_bolt = 0.35 + (0.6 + 2.6 * roll(&mut self.dice)) * (1.25 - often);
            let n = (roll(&mut self.dice) * self.fires.len() as f32) as usize;
            let fire = self.fires[n.min(self.fires.len() - 1)];
            let which = (roll(&mut self.dice) * 4.) as u8;
            let aside = (6.3 * roll(&mut self.dice)).sin_cos();
            let at = [fire[0] + aside.0 * 3. * M, fire[1] + aside.1 * 3. * M, fire[2]];
            self.bolts.push(Bolt { at, age: 0., which: which.min(3), high: (90. + 60. * roll(&mut self.dice)) * M });
            if near.is_some_and(|hero| (hero[0] - at[0]).hypot(hero[1] - at[1]) < 70. * M) {
                self.hits(at, 5. * M, false);
            }
        }
    }

    /// Everything flat there is now, the farthest first.
    fn list(&self, camera: &Camera) -> Vec<Flat> {
        let mut out: Vec<Flat> = Vec::new();
        let (light, paint) = self.flame();
        let burning = (self.fires.len() as f32 * (0.35 + 0.65 * self.how)) as usize;
        let fires = self.fires.iter().take(burning).map(|fire| ([fire[0], fire[1], fire[2]], fire[3], (self.how * 4.).min(1.), light, paint));
        let blazes = self.blazes.iter().map(|(at, high, age, lasts)| (*at, *high, (age * 3.).min((lasts - age) / 4.).clamp(0., 1.), ORANGE, 0.));
        for (n, (at, high, alive, light, paint)) in fires.chain(blazes).enumerate() {
            let own = seed(n);
            let now = ((self.time * (22. + 6. * own)) as u32 + (own * 64.) as u32) % 64;
            let sway = 1. + 0.08 * (self.time * 2.3 + own * 40.).sin();
            for (side, large) in [(0., 1.), (0.55, 0.62), (-0.5, 0.72)] {
                let place = plus(at, camera.right, side * high * 0.55);
                let part = moment((now + (large * 37.) as u32) % 64);
                out.extend(Look { sheet: FLAMES, part, at: [place[0], place[1], at[2] - 0.06 * high], size: [0.5 * high * large, high * large * sway], stands: Stands::Upright, colour: [light[0], light[1], light[2], alive], paint: 1., adds: 0.85, soft: 0.3 * high }.flat(camera));
            }
            // Its light on the ground, and what goes up from it.
            out.extend(Look { sheet: PARTS, part: cell(GLOW), at: plus(at, [0., 0., 1.], 15.), size: [2.3 * high; 2], stands: Stands::Lies(0.), colour: [light[0], light[1], light[2], 0.38 * alive * sway], paint: 0., adds: 1., soft: 80. }.flat(camera));
            out.extend(Look { sheet: PARTS, part: cell(GLOW), at: plus(at, [0., 0., 1.], 0.5 * high), size: [1.7 * high; 2], stands: Stands::Faces(0.), colour: [light[0], light[1], light[2], 0.22 * alive * sway], paint: 0., adds: 1., soft: 0.6 * high }.flat(camera));
            let puffs = if high > 6. * M { 7 } else { 2 };
            for k in 0..puffs {
                let age = (self.time / (4.5 + 2.5 * own) + (k as f32 + own) / puffs as f32).fract();
                let up = age * high * if puffs > 2 { 5.5 } else { 3. };
                let drift = [0.45 * up * (1. + age), 0.2 * up, 0.8 * high + up];
                let grey = 0.035 + 0.05 * age;
                let dark: Vector = std::array::from_fn(|n| grey + 0.16 * (1. - age).powi(3) * light[n] * (0.4 + 0.6 * paint) + 0.03 * self.colour[n]);
                out.extend(Look { sheet: PARTS, part: cell(if k % 2 == 0 { THICK } else { SMOKE }), at: plus(at, drift, 1.), size: [(0.45 + 1.5 * age) * high; 2], stands: Stands::Faces(own * 6.3 + k as f32 + age * 1.3), colour: [dark[0], dark[1], dark[2], 0.72 * alive * (age * 6.).min(1.) * (1. - age)], paint: 0., adds: 0., soft: 0.5 * high }.flat(camera));
            }
        }
        // High winds: leaves and grit come past the camera.
        if self.how > 0.15 {
            let blows: Vector = [900. + 1300. * self.how, 420., 40.];
            for n in 0..46usize {
                let own: Vector = std::array::from_fn(|k| seed(n * 3 + k * 17));
                let room = [32. * M, 32. * M, 13. * M];
                let gust = 0.7 + 0.6 * seed(n * 5);
                let at: Vector = std::array::from_fn(|k| {
                    let free = own[k] * room[k] + blows[k] * gust * self.time + 90. * (self.time * (1.3 + own[(k + 1) % 3]) + own[k] * 30.).sin();
                    camera.at[k] + (free - camera.at[k]).rem_euclid(room[k]) - room[k] / 2.
                });
                let size = (0.07 + 0.09 * own[1]) * M;
                let wave = (self.time * (3. + 6. * own[0]) + own[1] * 9.).sin().abs() * 0.8 + 0.2;
                out.extend(Look { sheet: PARTS, part: cell(LEAF + (n % 4) as u8), at, size: [size * wave, size], stands: Stands::Faces(self.time * (2. + 5. * own[2]) + own[0] * 6.), colour: [0.55, 0.5, 0.45, 0.95 * ((self.how - 0.15) * 5.).min(1.)], paint: 0., adds: 0., soft: 20. }.flat(camera));
            }
        }
        out.extend(self.marks.iter().chain(&self.bits).filter_map(|bit| bit.look().flat(camera)));
        for bolt in &self.bolts {
            // It flickers: twice bright, and gone.
            let bright = (1. - bolt.age / 0.42) * if (0.09..0.14).contains(&bolt.age) { 0.25 } else { 1. };
            let (x, tint) = (f32::from(bolt.which) / 4., self.colour.map(|part| 0.35 + 0.65 * part));
            out.extend(Look { sheet: BOLTS, part: [x + 0.004, 0.004, x + 0.246, 0.996], at: bolt.at, size: [0.13 * bolt.high, bolt.high], stands: Stands::Upright, colour: [tint[0], tint[1], tint[2], bright], paint: 1., adds: 1., soft: 200. }.flat(camera));
            out.extend(Look { sheet: PARTS, part: cell(LIGHT), at: plus(bolt.at, [0., 0., 1.], 1. * M), size: [9. * M * bright; 2], stands: Stands::Faces(bolt.age * 3.), colour: [tint[0], tint[1], tint[2], bright], paint: 0., adds: 1., soft: 300. }.flat(camera));
        }
        if has_shots() {
            crate::shots::list(camera, &mut out);
        }
        out.sort_by(|a, b| b.far.total_cmp(&a.far));
        out
    }
}

/// The server says where it burns, and what hit the ground since.
pub fn told(said: &serde_json::Value) {
    let Ok(mut all) = ALL.lock() else { return };
    if let Ok(fires) = serde_json::from_value::<Vec<[f32; 4]>>(said["burns"].clone()) {
        if !fires.is_empty() {
            all.fires = fires.into_iter().map(|one| one.map(|part| part * M)).collect();
        }
    }
    let Ok(blows) = serde_json::from_value::<Vec<(u64, Vector, f32, bool)>>(said["blows"].clone()) else { return };
    // The first word from a server is about what was before.
    let last = blows.iter().map(|blow| blow.0).max().unwrap_or(all.blow);
    if all.blow != 0 || last < 3 {
        let before = if last < all.blow { 0 } else { all.blow };
        for (_, at, reach, fire) in blows.into_iter().filter(|blow| blow.0 > before) {
            all.hits(at.map(|part| part * M), reach * M, fire);
            doom::plays(if fire { "BLAST" } else { "FALL" }, 0.6);
        }
    }
    all.blow = last;
}

/// The hero itself hits the ground there; in the game's units.
pub fn hits(at: Vector, reach: f32) {
    if let Ok(mut all) = ALL.lock() {
        all.hits(at, reach, false);
    }
    doom::plays("BLAST", 0.9);
}

/// The hero flew into somebody and takes it along (`ram`).
pub fn grabs(at: Vector, way: Vector, fire: bool) {
    if let Ok(mut all) = ALL.lock() {
        all.grabs(at, way, fire);
    }
    doom::plays("BLAST", 0.7);
}

/// It is plowed through the street there.
pub fn plows(at: Vector, way: Vector, fast: f32) {
    if let Ok(mut all) = ALL.lock() {
        all.plows(at, way, fast);
    }
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = crate::inside::now();
    if now > LAST.load(std::sync::atomic::Ordering::Relaxed) + 450 {
        LAST.store(now, std::sync::atomic::Ordering::Relaxed);
        doom::plays("CRUMBLE", 0.9);
    }
}

/// And smashed into it.
pub fn slams(at: Vector, reach: f32, fire: bool) {
    if let Ok(mut all) = ALL.lock() {
        all.slams(at, reach, fire);
    }
    doom::plays("BLAST", 1.);
    doom::plays("FALL", 0.9);
}

/// The hero flies into a wall there, or out of one: what breaks off flies that way.
pub fn breaks(at: Vector, way: Vector, size: f32) {
    if let Ok(mut all) = ALL.lock() {
        // Its middle, not its feet.
        all.breaks([at[0], at[1], at[2] + 90.], way, size);
    }
    doom::plays("CRUMBLE", 1.);
    doom::plays("BLAST", 0.8);
}

/// A car is hit (`cars`).
pub fn crash(at: Vector, speed: Vector, hard: f32) {
    if let Ok(mut all) = ALL.lock() {
        all.crash(at, speed, hard);
    }
}

/// A wall that holds: cracks, dust and stones, no hole and no fire.
pub fn dents(at: Vector, way: Vector, size: f32) {
    if let Ok(mut all) = ALL.lock() {
        all.holes([at[0], at[1], at[2] + 90.], way, size, false);
    }
    doom::plays("CRUMBLE", (size / 450.).clamp(0.35, 0.9));
}

/// A foot or a wheel comes down in water: drops fly up around it.
pub fn splashes(at: Vector, large: f32, hard: f32) {
    if let Ok(mut all) = ALL.lock() {
        let All { bits, dice, .. } = &mut *all;
        for _ in 0..(4. + 7. * hard) as usize {
            let (turn, out) = (6.3 * roll(dice), (0.4 + 0.6 * roll(dice)) * (60. + 70. * hard));
            bits.push(Bit {
                thing: GLOW, burst: false, crack: None, at: [at[0] + turn.cos() * large * 0.6, at[1] + turn.sin() * large * 0.6, at[2] + 3.], speed: [turn.cos() * out, turn.sin() * out, (0.5 + 0.7 * roll(dice)) * (110. + 70. * hard)], pulls: 980., slows: 0.6,
                age: 0., lasts: 0.28 + 0.22 * roll(dice), size: [2.2 + 2.4 * roll(dice), 1.2], roll: 0., turns: 0., colour: [0.62, 0.72, 0.84, 0.34], paint: 0.25, adds: 0.35, lies: false, ground: at[2],
            });
        }
        all.tidy();
    }
}

/// A piece of a building breaks out there and flies that way: dust and stones, no fire (`wrecks`).
pub fn bursts(at: Vector, way: Vector, size: f32) {
    if let Ok(mut all) = ALL.lock() {
        let All { bits, dice, .. } = &mut *all;
        let blank = Bit {
            thing: THICK, burst: false, crack: None, at, speed: [0.; 3], pulls: 0., slows: 2., age: 0., lasts: 2., size: [0.3 * size, size], roll: 0., turns: 0., colour: [0.44, 0.38, 0.34, 0.7], paint: 0., adds: 0., lies: false, ground: f32::MIN,
        };
        for n in 0..9 {
            let (fast, grey) = ((0.6 + 2.6 * roll(dice)) * size, 0.34 + 0.16 * roll(dice));
            let speed: Vector = std::array::from_fn(|k| way[k] * fast + (roll(dice) - 0.5) * 1.5 * size);
            bits.push(Bit { thing: if n % 3 == 0 { THICK } else { [SMOKE, DUST][n % 2] }, at: std::array::from_fn(|k| at[k] + (roll(dice) - 0.5) * 0.7 * size), speed, lasts: 1.6 + 2.2 * roll(dice), size: [0.3 * size, (0.8 + 0.7 * roll(dice)) * size], roll: 6.3 * roll(dice), turns: roll(dice) - 0.5, colour: [grey * 1.06, grey * 0.96, grey * 0.88, 0.68], ..blank });
        }
        for n in 0..22 {
            let (fast, large, dark) = ((3. + 15. * roll(dice)) * M, (0.06 + 0.42 * roll(dice).powi(3)) * M, 0.26 + 0.3 * roll(dice));
            let speed: Vector = std::array::from_fn(|k| way[k] * fast + (roll(dice) - 0.5 + if k == 2 { 0.3 } else { 0. }) * fast);
            // Every third of them is brick.
            let tint = if n % 3 == 0 { [1.35, 0.72, 0.55] } else { [1., 0.95, 0.9] };
            bits.push(Bit { thing: STONE + n % 4, at: std::array::from_fn(|k| at[k] + (roll(dice) - 0.5) * 0.8 * size), speed, pulls: 24. * M, slows: 0., lasts: 1.6 + 1.6 * roll(dice), size: [large; 2], roll: 6.3 * roll(dice), turns: 10. * (roll(dice) - 0.5), colour: [dark * tint[0], dark * tint[1], dark * tint[2], 1.], ..blank });
        }
        all.tidy();
    }
    doom::plays("CRUMBLE", (size / 420.).clamp(0.45, 1.));
    if size > 330. {
        doom::plays("BLAST", 0.55);
    }
}

/// A cloud rolls out of the foot of a building that comes down.
pub fn billows(at: Vector, way: Vector, size: f32) {
    if let Ok(mut all) = ALL.lock() {
        let All { bits, dice, .. } = &mut *all;
        for n in 0..5 {
            let (fast, grey) = ((0.5 + 1.5 * roll(dice)) * size, 0.36 + 0.14 * roll(dice));
            bits.push(Bit {
                thing: if n % 2 == 0 { THICK } else { DUST }, burst: false, crack: None, at: std::array::from_fn(|k| at[k] + (roll(dice) - 0.5) * 0.5 * size), speed: [way[0] * fast + (roll(dice) - 0.5) * size, way[1] * fast + (roll(dice) - 0.5) * size, (0.1 + 0.35 * roll(dice)) * size],
                pulls: 0., slows: 0.9, age: 0., lasts: 3.5 + 3. * roll(dice), size: [0.45 * size, (1.2 + 0.9 * roll(dice)) * size], roll: 6.3 * roll(dice), turns: 0.5 * (roll(dice) - 0.5), colour: [grey * 1.05, grey * 0.97, grey * 0.9, 0.8], paint: 0., adds: 0., lies: false, ground: f32::MIN,
            });
        }
        all.tidy();
    }
}

/// Inside of it there is nothing but dust.
pub fn dust(at: Vector, speed: Vector) {
    if let Ok(mut all) = ALL.lock() {
        let turn = 6.3 * roll(&mut all.dice);
        all.bits.push(Bit {
            thing: THICK, burst: false, crack: None, at: [at[0], at[1], at[2] + 90.], speed, pulls: 0., slows: 1.5, age: 0., lasts: 0.7, size: [120., 420.], roll: turn, turns: 0.6, colour: [0.24, 0.21, 0.19, 0.8], paint: 0., adds: 0., lies: false, ground: f32::MIN,
        });
        all.tidy();
    }
}

/// Called once a picture. `hero`: where it is.
pub fn tick(seconds: f32, hero: Option<Vector>) {
    // For the test program: "x,y,z,wx,wy,size;x,y,z,reach;seconds": what broke how long ago. There it stays like that.
    static TEST: OnceLock<bool> = OnceLock::new();
    if *TEST.get_or_init(|| {
        let Ok(said) = std::env::var("DCUO_BROKE") else { return false };
        if let Ok(mut all) = ALL.lock() {
            for part in said.split(';') {
                match part.split(',').filter_map(|word| word.parse::<f32>().ok()).collect::<Vec<f32>>()[..] {
                    [x, y, z, wx, wy, size] => all.breaks([x, y, z], [wx, wy, 0.], size),
                    [x, y, z, reach] => all.hits([x, y, z], reach, false),
                    [seconds] => (0..(seconds * 60.) as usize).for_each(|_| all.step(1. / 60., 0., None)),
                    _ => {}
                }
            }
        }
        true
    }) {
        return;
    }
    let shown = doom::shown();
    if let Ok(mut all) = ALL.lock() {
        if let Some(shown) = shown {
            (all.kind, all.colour) = (shown.kind as u8, shown.colour);
        }
        all.step(seconds.min(0.1), shown.map_or(0., |shown| shown.how), hero);
        if has_shots() {
            crate::shots::step(seconds.min(0.1), &mut all.bits);
            all.tidy();
        }
    }
}

/// Whether there is anything to draw.
pub fn any() -> bool {
    files().is_some() && ALL.lock().is_ok_and(|all| !all.bits.is_empty() || !all.marks.is_empty() || !all.blazes.is_empty() || !all.bolts.is_empty() || all.how > 0.01 || crate::shots::any())
}

pub fn shown(camera: &Camera) -> Vec<Flat> {
    if files().is_none() {
        return Vec::new();
    }
    ALL.lock().map(|all| all.list(camera)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With DCUO_CONTENT set to somebody's content folder: what is in there is used, and what isn't there isn't missed.
    #[test]
    fn it_uses_the_sheets_that_are_there() {
        let Some(folder) = std::env::var_os("DCUO_CONTENT").map(|content| PathBuf::from(content).join("VFX")) else { return };
        let is = |name: &str| folder.join(format!("{name}.DDS")).is_file();
        assert!(SHEETS[..SHOTS].iter().all(|name| is(name)), "not a content folder");
        assert_eq!([has_shots(), has_lightning()], [is("SHOTS"), is("FLASH") && is("TRAIL")]);
        assert_eq!(files().unwrap().len(), SHEETS.len() + crate::force::ART.len());
        println!("shots, lightning: {:?}", [has_shots(), has_lightning()]);
    }

    fn all() -> All {
        All { fires: vec![[0., 3000., 0., 400.], [0., 20000., 1500., 1500.], [0., -5000., 0., 400.]], how: 1., kind: 1, colour: [0.4, 0.6, 1.], bits: Vec::new(), marks: Vec::new(), blazes: Vec::new(), bolts: Vec::new(), time: 5., next_bolt: 0., blow: 0, dice: 7 }
    }

    #[test]
    fn a_blow_comes_and_goes() {
        let (mut all, camera) = (all(), Camera { at: [0., 0., 170.], ..Camera::USUAL });
        all.fires.clear();
        all.hits([0., 1500., 0.], 1000., true);
        let many = all.bits.len();
        all.step(0.05, 0., None);
        assert!(many > 40 && all.list(&camera).len() > 40, "{many} {}", all.list(&camera).len());
        // Stones go up and come down again, and none falls through the ground.
        (0..30).for_each(|_| all.step(1. / 60., 0., None));
        assert!(all.bits.iter().filter(|bit| bit.thing >= STONE).any(|bit| bit.at[2] > 300.));
        (0..60).for_each(|_| all.step(1. / 60., 0., None));
        assert!(all.bits.iter().filter(|bit| bit.thing >= STONE).all(|bit| bit.at[2] >= 0.));
        // The dust settles and the stones lie about; the crack is there for its ten seconds, and then nothing of it.
        (0..470).for_each(|_| all.step(1. / 60., 0., None));
        assert!(all.bits.is_empty() && all.marks.len() == 1 && all.marks[0].crack.is_some() && !all.list(&camera).is_empty(), "{} {}", all.bits.len(), all.marks.len());
        (0..50).for_each(|_| all.step(1. / 60., 0., None));
        assert!(all.marks.is_empty() && all.list(&camera).is_empty());
        // However many there are, there are never too many.
        (0..20).for_each(|_| all.hits([0.; 3], 2000., true));
        assert!(all.bits.len() <= MOST);
    }

    #[test]
    fn the_street_comes_up_around_a_ram() {
        let mut all = all();
        all.fires.clear();
        (0..30).for_each(|n| all.plows([n as f32 * 210., 0., 0.], [1., 0., 0.], 5000.));
        all.slams([6300., 0., 0.], 1200., true);
        assert!(all.bits.len() <= MOST && all.marks.len() <= 30);
        // After a moment the slabs stand, partly in the ground, and stay there.
        let slabs = |all: &All| all.bits.iter().filter(|bit| bit.thing >= STONE && bit.pulls == 0.).map(|bit| (bit.at[2], bit.size[0])).collect::<Vec<_>>();
        (0..60).for_each(|_| all.step(1. / 60., 0., None));
        let now = slabs(&all);
        assert!(now.len() > 40 && now.iter().all(|(at, high)| *at > 0. && at < high), "{now:?}");
        (0..600).for_each(|_| all.step(1. / 60., 0., None));
        assert!(slabs(&all).is_empty());
    }

    #[test]
    fn a_wall_that_holds_is_only_dented() {
        let mut all = all();
        all.holes([0., 2500., 400.], [0., -1., 0.], 250., false);
        assert!(all.blazes.is_empty() && all.marks.len() == 2 && all.bits.iter().all(|bit| !bit.burst && bit.adds == 0.));
    }

    #[test]
    fn a_wall_keeps_its_hole_for_a_while() {
        let (mut all, camera) = (all(), Camera { at: [0., 0., 170.], ..Camera::USUAL });
        all.fires.clear();
        all.breaks([0., 2500., 400.], [0., -1., 0.], 550.);
        assert!(all.blazes.len() == 4 && all.marks.len() == 3);
        // On the wall, which looks at whoever flew into it; the stones come that way.
        let lies: Vec<Flat> = all.list(&camera).into_iter().filter(|flat| flat.lies).collect();
        assert!(lies.iter().filter(|flat| (flat.corners[0].0[15] - (WALL - std::f32::consts::FRAC_PI_2)).abs() < 0.01).count() == 3);
        assert!(all.bits.iter().filter(|bit| bit.thing >= STONE).all(|bit| bit.speed[1] < 0.));
        (0..900).for_each(|_| all.step(1. / 60., 0., None));
        assert!(all.blazes.len() == 4 && all.marks.len() >= 2 && all.bits.is_empty());
        (0..620).for_each(|_| all.step(1. / 60., 0., None));
        assert!(all.blazes.is_empty() && all.marks.is_empty());
    }

    #[test]
    fn it_burns_before_the_camera_and_not_behind_it() {
        let (mut all, camera) = (all(), Camera { at: [0., 0., 170.], ..Camera::USUAL });
        all.step(0.016, 1., Some([0., 0., 0.]));
        assert!(all.bolts.len() == 1, "no lightning");
        let list = all.list(&camera);
        let flames: Vec<&Flat> = list.iter().filter(|flat| flat.sheet == FLAMES).collect();
        assert_eq!(flames.len(), 6);
        // The farthest is drawn first, and every corner is as far away as the camera sees it.
        assert!(list.windows(2).all(|two| two[0].far >= two[1].far));
        let corner = flames[5].corners[0].0;
        assert!((corner[2] - 3000.).abs() < 300. && corner[0] < 0. && corner[4] < 1., "{corner:?}");
        // Nothing about: nothing is drawn.
        (0..900).for_each(|_| all.step(1. / 60., 0., None));
        assert!(all.fires.is_empty() && all.list(&camera).is_empty());
    }
}
