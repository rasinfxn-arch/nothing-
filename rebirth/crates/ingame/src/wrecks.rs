//! Buildings that break. They stand on the blocks where Brainiac's bottles were, put together out of pieces that others made and give away
//! (`tools/buildings.py` makes `assets/buildings.bin`; whose they are is written there). Whoever flies or runs into one at speed breaks out
//! what is in the way: first it cracks, then it is gone, and when too much of one storey is missing, all of it comes down.
//!
//! What a hit does is worked out here at once, or a hero would be stopped by a wall that isn't there any more. What everybody has to agree on
//! (`wrecks.rs` in the server) comes back ten times a second.
use crate::models::{Built, Coat, Part, Placed, Runs};
use crate::shade::Camera;
use crate::solid::{self, spin, Held, Solid, Stands};
use crate::{inside, rush, sprites};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

type Vector = [f32; 3];

static FILE: &[u8] = include_bytes!("../assets/buildings.bin");
/// Their pictures are counted from here on, among those of the models.
pub const PICTURES: usize = 100_000;
/// A meter of the game.
const M: f32 = 100.;
/// So fast a hero has to be (meters a second) to crack a wall, and to go through one.
const CRACKS: f32 = 11.;
const BREAKS: f32 = 19.;
/// So much of one storey may be missing, and of all of it. One more hit, and it comes down.
const STOREY: f32 = 0.36;
const WHOLE: f32 = 0.30;
/// Every piece breaks into so many.
const BITS: usize = 4;
/// So many of them fly around at most.
const MOST: usize = 110;
/// How long a building trembles before it goes, in seconds, and how fast it goes then (centimeters a second every second).
const TREMBLES: f32 = 0.7;
const FALLS: f32 = 620.;
/// From so far on nobody is taken along by it, and nothing flies.
const FAR: f32 = 42_000.;

const GOOD: u8 = 0;
const CRACKED: u8 = 1;
const GONE: u8 = 2;

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

fn long(v: Vector) -> f32 {
    v.iter().map(|part| part * part).sum::<f32>().sqrt()
}

/// A part of a building that breaks out as one: a window with the wall around it, a piece of a floor.
struct Chunk {
    storey: u8,
    /// A piece of the outer wall: these hold the house.
    bears: bool,
    low: Vector,
    top: Vector,
    /// What one bumps into.
    boxes: Vec<[f32; 6]>,
    /// Of each of its bits the triangles: part of the model, first number, how many.
    bits: [Vec<(usize, [u32; 2])>; BITS],
}

impl Chunk {
    fn middle(&self) -> Vector {
        std::array::from_fn(|n| (self.low[n] + self.top[n]) * 0.5)
    }

    fn away(&self, at: Vector) -> f32 {
        long(std::array::from_fn(|n| (self.low[n] - at[n]).max(at[n] - self.top[n]).max(0.)))
    }
}

struct Kind {
    name: String,
    built: Built,
    chunks: Vec<Chunk>,
    storeys: usize,
}

struct File {
    pictures: Vec<&'static [u8]>,
    kinds: Vec<Kind>,
    /// Of every map what stands where: kind, place (cm), and how it is turned.
    plots: HashMap<String, Vec<(usize, Vector, f32)>>,
    /// What is left of one.
    rubble: Option<usize>,
}

static READ: OnceLock<File> = OnceLock::new();

/// Puts them together, the first time somebody asks. Until then there are none.
fn file() -> Option<&'static File> {
    static STARTS: std::sync::Once = std::sync::Once::new();
    STARTS.call_once(|| {
        let reads = || {
            let file = read(FILE).unwrap_or(File { pictures: Vec::new(), kinds: Vec::new(), plots: HashMap::new(), rubble: None });
            crate::graphics::note(&format!("{} buildings that break, with {} pictures", file.kinds.len(), file.pictures.len()));
            let _ = READ.set(file);
        };
        if cfg!(test) { reads() } else { std::thread::spawn(reads); }
    });
    READ.get()
}

pub fn picture(n: usize) -> &'static [u8] {
    READ.get().and_then(|file| file.pictures.get(n).copied()).unwrap_or_default()
}

/// "BLD1", how long the list is, the list (what `tools/buildings.py` says about it), and what it speaks of.
fn read(file: &'static [u8]) -> Option<File> {
    let long = u32::from_le_bytes(file.get(4..8)?.try_into().ok()?) as usize;
    let list: Value = serde_json::from_slice(file.get(8..8 + long)?).ok().filter(|_| file.starts_with(b"BLD1"))?;
    let rest = &file[8 + long..];
    let piece = |at: &Value, size: usize| -> Option<&'static [u8]> { let (from, many) = (at[0].as_u64()? as usize, at[1].as_u64()? as usize); rest.get(from..from + many * size) };
    let pictures = list["pictures"].as_array()?.iter().map(|one| piece(one, 1)).collect::<Option<Vec<_>>>()?;
    let pieces = list["pieces"].as_array()?.iter().map(Piece::read(&piece)).collect::<Option<Vec<_>>>()?;
    let kinds = list["kinds"].as_array()?.iter().map(|one| made(one, &pieces)).collect::<Option<Vec<_>>>()?;
    let of = |name: &str| kinds.iter().position(|one| one.name == name);
    let plots = list["plots"].as_object()?.iter().map(|(map, all)| {
        let all = all.as_array()?.iter().map(|one| Some((of(one[0].as_str()?)?, [one[1].as_f64()? as f32 * M, one[2].as_f64()? as f32 * M, one[3].as_f64()? as f32 * M], (one[4].as_f64()? as f32).to_radians()))).collect::<Option<Vec<_>>>()?;
        Some((map.clone(), all))
    }).collect::<Option<_>>()?;
    let rubble = of("rubble");
    Some(File { pictures, kinds, plots, rubble })
}

/// What they are made of: surfaces, corners, numbers.
struct Piece {
    /// Picture, how it feels, what it is, how rough, how much of a metal; and of each of its bits the first number and how many.
    parts: Vec<([i64; 3], [f32; 2], [[u32; 2]; BITS])>,
    corners: &'static [u8],
    numbers: &'static [u8],
}

impl Piece {
    fn read<'a>(piece: &'a dyn Fn(&Value, usize) -> Option<&'static [u8]>) -> impl Fn(&Value) -> Option<Piece> + 'a {
        move |one| {
            let parts = one["parts"].as_array()?.iter().map(|part| Some((serde_json::from_value(part[0].clone()).ok()?, serde_json::from_value(part[1].clone()).ok()?, serde_json::from_value(part[2].clone()).ok()?))).collect::<Option<_>>()?;
            Some(Piece { parts, corners: piece(&one["corners"], crate::models::CORNER)?, numbers: piece(&one["numbers"], 2)? })
        }
    }
}

fn three(one: &Value) -> Option<Vector> {
    serde_json::from_value(one.clone()).ok()
}

/// How something is turned: about its own right, then ahead, then up.
fn turning([yaw, pitch, roll]: Vector) -> impl Fn(Vector) -> Vector {
    let (up, right, ahead) = (yaw.sin_cos(), pitch.sin_cos(), roll.sin_cos());
    move |[x, y, z]| {
        let [y, z] = [y * right.1 - z * right.0, y * right.0 + z * right.1];
        let [z, x] = [z * ahead.1 - x * ahead.0, z * ahead.0 + x * ahead.1];
        spin([x, y, z], up)
    }
}

/// One of them, put together: everything of the same surface goes into one part, piece after piece.
fn made(one: &Value, pieces: &[Piece]) -> Option<Kind> {
    let mut corners: Vec<u8> = Vec::new();
    let mut surfaces: Vec<(Part, Vec<u32>)> = Vec::new();
    let mut chunks = Vec::new();
    for chunk in one["chunks"].as_array()? {
        let (low, top) = (three(&chunk["low"])?, three(&chunk["top"])?);
        let mut bits: [Vec<(usize, [u32; 2])>; BITS] = Default::default();
        let placed = chunk["pieces"].as_array()?.iter().map(|at| {
            let n = at[0].as_u64()? as usize;
            let number = |k: usize| at[k].as_f64().unwrap_or(0.) as f32;
            let (place, turn) = ([number(1), number(2), number(3)], [number(4).to_radians(), number(5).to_radians(), number(6).to_radians()]);
            let size = [at[7].as_f64().unwrap_or(1.) as f32, at[8].as_f64().unwrap_or(1.) as f32, at[9].as_f64().unwrap_or(1.) as f32];
            let piece = pieces.get(n)?;
            let first = (corners.len() / crate::models::CORNER) as u32;
            let turned = turning(turn);
            for corner in piece.corners.chunks_exact(crate::models::CORNER) {
                let at: Vector = std::array::from_fn(|k| f32::from_le_bytes(corner[4 * k..4 * k + 4].try_into().unwrap()) * size[k]);
                let looks = turned(std::array::from_fn(|k| (f32::from(corner[12 + k]) - 127.5) / 127.5));
                plus(place, turned(at), 1.).iter().for_each(|part| corners.extend(part.to_le_bytes()));
                corners.extend(looks.map(|part| (part * 127.5 + 127.5).clamp(0., 255.) as u8));
                corners.extend(&corner[15..]);
            }
            Some((piece, first))
        }).collect::<Option<Vec<_>>>()?;
        for (bit, out) in bits.iter_mut().enumerate() {
            for (piece, first) in &placed {
                for (what, feels, runs) in &piece.parts {
                    let [from, many] = runs[bit];
                    if many == 0 {
                        continue;
                    }
                    let same = |part: &Part| (part.picture, part.feels, part.what, part.rough, part.metal) == (number_of(what[0]), number_of(what[1]), what[2] as u32, feels[0], feels[1]);
                    let n = surfaces.iter().position(|one| same(&one.0)).unwrap_or_else(|| {
                        surfaces.push((Part { picture: number_of(what[0]), feels: number_of(what[1]), what: what[2] as u32, first: 0, many: 0, rough: feels[0], metal: feels[1] }, Vec::new()));
                        surfaces.len() - 1
                    });
                    let all = &mut surfaces[n].1;
                    let begins = all.len() as u32;
                    all.extend(piece.numbers.get(2 * from as usize..2 * (from + many) as usize)?.chunks_exact(2).map(|two| first + u32::from(u16::from_le_bytes([two[0], two[1]]))));
                    match out.last_mut() {
                        Some((same, run)) if *same == n && run[0] + run[1] == begins => run[1] += many,
                        _ => out.push((n, [begins, many])),
                    }
                }
            }
        }
        let boxes = serde_json::from_value(chunk["boxes"].clone()).ok()?;
        chunks.push(Chunk { storey: chunk["storey"].as_u64()? as u8, bears: chunk["bears"].as_bool()?, low, top, boxes, bits });
    }
    // All surfaces behind each other.
    let (mut numbers, mut parts) = (Vec::new(), Vec::new());
    for (mut part, all) in surfaces {
        (part.first, part.many) = ((numbers.len() / 4) as u32, all.len() as u32);
        all.iter().for_each(|one| numbers.extend(one.to_le_bytes()));
        parts.push(part);
    }
    for chunk in &mut chunks {
        chunk.bits.iter_mut().flatten().for_each(|(n, run)| run[0] += parts[*n].first);
    }
    let side = |n: usize, top: bool| chunks.iter().map(|one: &Chunk| if top { one.top[n] } else { one.low[n] }).fold(if top { f32::MIN } else { f32::MAX }, if top { f32::max } else { f32::min });
    let (low, top) = (std::array::from_fn(|n| side(n, false)), std::array::from_fn(|n| side(n, true)));
    let storeys = chunks.iter().map(|one| usize::from(one.storey) + 1).max().unwrap_or(0);
    let name = one["name"].as_str()?.to_owned();
    Some(Kind { built: Built::of(&name, low, top, parts, corners, numbers), name, chunks, storeys })
}

fn number_of(n: i64) -> Option<usize> {
    usize::try_from(n).ok().map(|n| PICTURES + n)
}

impl Kind {
    /// The triangles of some of its pieces, for the card.
    fn runs(&self, which: impl Fn(usize) -> bool) -> Runs {
        let mut out = vec![Vec::new(); self.built.parts.len()];
        for (_, chunk) in self.chunks.iter().enumerate().filter(|one| which(one.0)) {
            for (n, run) in chunk.bits.iter().flatten() {
                join(&mut out[*n], *run);
            }
        }
        // They are sorted by piece and then by bit: what follows each other is drawn at once.
        out.iter_mut().for_each(|all: &mut Vec<[u32; 2]>| {
            all.sort_unstable();
            let some = std::mem::take(all);
            some.into_iter().for_each(|run| join(all, run));
        });
        Arc::new(out)
    }

    fn solid(&self, state: &[u8], size: Vector) -> Solid {
        let boxes = self.chunks.iter().zip(state).filter(|(_, state)| **state != GONE).flat_map(|(chunk, _)| &chunk.boxes);
        Solid::new(boxes.flat_map(|one| faces(std::array::from_fn(|n| one[n] * size[n % 3]))).collect())
    }
}

fn join(all: &mut Vec<[u32; 2]>, run: [u32; 2]) {
    match all.last_mut() {
        Some(last) if last[0] + last[1] == run[0] => last[1] += run[1],
        _ => all.push(run),
    }
}

/// The twelve triangles around a box; all of them look out of it.
fn faces([x0, y0, z0, x1, y1, z1]: [f32; 6]) -> Vec<[Vector; 3]> {
    let four = |a: Vector, b: Vector, c: Vector, d: Vector| [[a, b, c], [a, c, d]];
    [
        four([x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]), four([x0, y1, z0], [x1, y1, z0], [x1, y0, z0], [x0, y0, z0]),
        four([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]), four([x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]),
        four([x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]), four([x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]),
    ].concat()
}

/// What is seen of one as long as nothing changes.
#[derive(Clone)]
struct Seen {
    good: Runs,
    cracked: Option<Runs>,
}

struct House {
    which: u16,
    kind: &'static Kind,
    at: Vector,
    yaw: f32,
    state: Vec<u8>,
    /// Some of it is different from what the server knows, since then: it may not have heard yet.
    told: u64,
    solid: Option<Arc<Solid>>,
    seen: Seen,
    /// For how many seconds it has been coming down, and which way it leans.
    falls: Option<(f32, f32)>,
    /// What is down already, piece by piece.
    down: Vec<bool>,
    /// It stands again: so much of it is there, in storeys.
    rises: Option<f32>,
    /// When one could last hear or feel it break.
    loud: u64,
    /// The hero was in it when it came back: it is let out first.
    within: bool,
}

/// A bit that broke out.
struct Bit {
    kind: &'static Kind,
    only: Runs,
    /// Its middle in the house, and where that is now.
    middle: Vector,
    at: Vector,
    speed: Vector,
    /// How the house is turned, and it in it: about which way, how far, and how fast.
    yaw: f32,
    axis: Vector,
    turn: f32,
    turns: f32,
    size: f32,
    ground: f32,
    age: f32,
    lasts: f32,
}

#[derive(Default)]
struct All {
    map: String,
    houses: Vec<House>,
    bits: Vec<Bit>,
    /// Where the hero was in the last picture, and how fast.
    was: Option<(Vector, Vector)>,
    says: Vec<Value>,
    /// The solid ones have to be put in the world anew.
    anew: bool,
    dice: u32,
}

static ALL: Mutex<Option<All>> = Mutex::new(None);

fn with<T>(does: impl FnOnce(&mut All) -> T) -> Option<T> {
    ALL.lock().ok().map(|mut all| does(all.get_or_insert_with(|| All { dice: 77, ..All::default() })))
}

/// Whether there is anything to draw.
pub fn any() -> bool {
    with(|all| !all.houses.is_empty()).unwrap_or(false)
}

/// For the server, once.
pub fn says() -> Vec<Value> {
    with(|all| std::mem::take(&mut all.says)).unwrap_or_default()
}

/// What the server says: on which map the hero is, and what of these buildings isn't whole there.
pub fn told(said: &Value) {
    let (Some(map), Some(file)) = (said[0].as_str(), file()) else { return };
    let now = inside::now();
    with(|all| {
        if all.map != map {
            *all = All { map: map.to_owned(), dice: all.dice, anew: true, ..All::default() };
            all.houses = file.plots.get(map).into_iter().flatten().enumerate().map(|(n, (kind, at, yaw))| House::new(n as u16, &file.kinds[*kind], *at, *yaw)).collect();
        }
        let list = said[1].as_array().map_or(&[][..], Vec::as_slice);
        let All { houses, bits, anew, dice, was, .. } = all;
        for house in houses.iter_mut() {
            let one = list.iter().find(|one| one[0].as_u64() == Some(u64::from(house.which)));
            let Some(one) = one else {
                // Nothing of it is broken. What was broken here a moment ago the server may not know yet.
                if (house.falls.is_some() || house.state.iter().any(|state| *state != GOOD)) && now > house.told + 2500 {
                    *house = House::new(house.which, house.kind, house.at, house.yaw);
                    house.rises = Some(0.);
                    house.within = was.is_some_and(|was| house.holds(was.0));
                    *anew = true;
                }
                continue;
            };
            if let Some(age) = one[3].as_f64() {
                if house.falls.is_none() {
                    house.falls(age as f32, one[4].as_f64().unwrap_or(0.) as f32);
                    *anew = true;
                }
                continue;
            }
            let numbers = |one: &Value| -> Vec<usize> { one.as_array().into_iter().flatten().filter_map(|n| n.as_u64().map(|n| n as usize)).filter(|n| *n < house.state.len()).collect() };
            let (cracked, gone) = (numbers(&one[1]), numbers(&one[2]));
            let mut new = false;
            for n in cracked {
                if house.state[n] == GOOD {
                    house.state[n] = CRACKED;
                    new = true;
                }
            }
            // What others broke flies out here too.
            let broken: Vec<usize> = gone.into_iter().filter(|n| house.state[*n] != GONE).collect();
            if !broken.is_empty() {
                let near = was.is_some_and(|was| long(plus(was.0, house.at, -1.)) < FAR);
                house.breaks(&broken, None, if near { Some(&mut *bits) } else { None }, dice, now);
                new = true;
            }
            if new {
                house.looks();
                *anew = true;
            }
        }
    });
}

impl House {
    fn new(which: u16, kind: &'static Kind, at: Vector, yaw: f32) -> Self {
        let many = kind.chunks.len();
        Self { which, kind, at, yaw, state: vec![GOOD; many], told: 0, solid: None, seen: Seen { good: kind.runs(|_| true), cracked: None }, falls: None, down: vec![false; many], rises: None, loud: 0, within: false }
    }

    fn inner(&self, at: Vector) -> Vector {
        spin(plus(at, self.at, -1.), (-self.yaw).sin_cos())
    }

    fn out(&self, at: Vector) -> Vector {
        plus(self.at, spin(at, self.yaw.sin_cos()), 1.)
    }

    /// Whether somebody is in it.
    fn holds(&self, at: Vector) -> bool {
        let at = self.inner(at);
        let (low, top) = (self.kind.built.low, self.kind.built.top);
        (0..3).all(|n| (low[n] - 60. ..top[n] + 60.).contains(&at[n]))
    }

    /// What is seen of it now.
    fn looks(&mut self) {
        let of = |which: u8| self.kind.runs(|n| self.state[n] == which && !self.down[n]);
        self.seen = Seen { good: of(GOOD), cracked: self.state.contains(&CRACKED).then(|| of(CRACKED)) };
        self.solid = None;
    }

    /// It comes down, for so long already.
    fn falls(&mut self, age: f32, way: f32) {
        self.falls = Some((age, way));
        self.rises = None;
        // Everything that is left has cracks now.
        self.state.iter_mut().filter(|state| **state == GOOD).for_each(|state| *state = CRACKED);
        self.looks();
    }

    /// What is missing of its walls: of each storey, and of all of it.
    fn missing(&self) -> (Vec<f32>, f32) {
        let mut all = vec![[0f32; 2]; self.kind.storeys];
        for (chunk, state) in self.kind.chunks.iter().zip(&self.state).filter(|one| one.0.bears) {
            let one = &mut all[usize::from(chunk.storey)];
            (one[0], one[1]) = (one[0] + match *state { GONE => 1., CRACKED => 0.12, _ => 0. }, one[1] + 1.);
        }
        let whole = all.iter().fold([0.; 2], |sum, one| [sum[0] + one[0], sum[1] + one[1]]);
        (all.iter().map(|one| one[0] / one[1].max(1.)).collect(), whole[0] / whole[1].max(1.))
    }

    /// Whether it can't stand any more, and which way it leans then: to where the most is missing.
    fn gives_way(&self) -> Option<f32> {
        let (storeys, whole) = self.missing();
        // (Nothing rests on the last one.)
        let last = storeys.len().saturating_sub(1).max(1);
        if whole < WHOLE && storeys[..last.min(storeys.len())].iter().all(|one| *one < STOREY) {
            return None;
        }
        let sum = self.kind.chunks.iter().zip(&self.state).filter(|one| one.0.bears && *one.1 == GONE).fold([0f32; 2], |sum, (chunk, _)| { let at = chunk.middle(); [sum[0] + at[0], sum[1] + at[1]] });
        Some(sum[1].atan2(sum[0]) + self.yaw)
    }

    /// Something hit it there: what cracks and what breaks out of it. `reach`: how far around that everything is gone.
    fn hit(&self, at: Vector, reach: f32, hard: bool) -> (Vec<usize>, Vec<usize>) {
        let (mut cracked, mut gone) = (Vec::new(), Vec::new());
        for (n, chunk) in self.kind.chunks.iter().enumerate().filter(|one| self.state[one.0] != GONE) {
            let away = chunk.away(at);
            if hard && (away < 0.5 * reach || self.state[n] == CRACKED && away < 0.85 * reach) || !hard && self.state[n] == CRACKED && away < 30. {
                gone.push(n);
            } else if away < reach * if hard { 1.35 } else { 1. } && self.state[n] == GOOD {
                cracked.push(n);
            }
        }
        (cracked, gone)
    }

    /// These are gone. `way`: how fast whoever broke them was; otherwise they fall out of it.
    fn breaks(&mut self, which: &[usize], way: Option<Vector>, bits: Option<&mut Vec<Bit>>, dice: &mut u32, now: u64) {
        which.iter().for_each(|n| self.state[*n] = GONE);
        let Some(bits) = bits else { return };
        let middle: Vector = std::array::from_fn(|n| which.iter().map(|one| self.kind.chunks[*one].middle()[n]).sum::<f32>() / which.len().max(1) as f32);
        let out = spin([middle[0], middle[1], 0.], self.yaw.sin_cos());
        let out = out.map(|part| part / long(out).max(1.));
        // With many of them each one comes in larger pieces, or there are too many.
        let each = if which.len() > 14 { 1 } else if which.len() > 7 { 2 } else { BITS };
        for n in which {
            for bit in 0..each {
                let speed = match way {
                    Some(way) => plus(way, std::array::from_fn(|_| sprites::roll(dice) - 0.5), 0.3 * long(way) + 300.).map(|part| part * (0.25 + 0.45 * sprites::roll(dice))),
                    None => plus(out.map(|part| part * (250. + 500. * sprites::roll(dice))), std::array::from_fn(|_| sprites::roll(dice) - 0.5), 400.),
                };
                let some = if each == BITS { bit..bit + 1 } else { bit * BITS / each..(bit + 1) * BITS / each };
                self.flies(*n, some, [0.; 3], speed, bits, dice);
            }
        }
        // All of what broke at once makes one cloud of dust.
        if now > self.loud + 90 {
            self.loud = now;
            let way = way.map_or(out, |way| way.map(|part| part / long(way).max(1.)));
            let size = (160. + 46. * (which.len() as f32).sqrt() * 2.).min(620.);
            sprites::bursts(self.out(middle), way, size);
        }
    }

    /// Some bits of one piece fly off. `off`: how far it has moved already.
    fn flies(&self, n: usize, some: std::ops::Range<usize>, off: Vector, speed: Vector, bits: &mut Vec<Bit>, dice: &mut u32) {
        let chunk = &self.kind.chunks[n];
        let mut only = vec![Vec::new(); self.kind.built.parts.len()];
        chunk.bits[some.clone()].iter().flatten().for_each(|(part, run)| join(&mut only[*part], *run));
        if only.iter().all(Vec::is_empty) {
            return;
        }
        // Where that bit is in its piece: its picture is cut in four the same way (`tools/buildings.py`).
        let (size, middle) = (plus(chunk.top, chunk.low, -1.), chunk.middle());
        let quarter = some.len() == 1;
        let wide = usize::from(size[1] > size[0]);
        let mut middle = middle;
        if quarter {
            middle[wide] += size[wide] * if some.start % 2 == 0 { -0.25 } else { 0.25 };
            middle[2] += size[2] * if some.start < 2 { -0.25 } else { 0.25 };
        }
        let axis: Vector = std::array::from_fn(|_| sprites::roll(dice) - 0.5);
        let axis = axis.map(|part| part / long(axis).max(0.01));
        if bits.len() >= MOST {
            bits.remove(0);
        }
        bits.push(Bit {
            kind: self.kind, only: Arc::new(only), middle, at: plus(self.out(middle), off, 1.), speed, yaw: self.yaw, axis, turn: 0., turns: (sprites::roll(dice) - 0.5) * 9., size: if quarter { 0.96 } else { 0.9 },
            ground: self.at[2] + 25. + 50. * sprites::roll(dice), age: 0., lasts: 4. + 3.5 * sprites::roll(dice),
        });
    }

    /// How far all of it has come down after so many seconds, and how far it leans.
    fn sinks(&self, age: f32) -> (f32, f32) {
        let time = (age - TREMBLES).max(0.);
        (0.5 * FALLS * time * time, (0.022 * time * time).min(0.20) + 0.012 * (age / TREMBLES).min(1.))
    }

    /// Where a place of it is while it comes down: it leans over its foot, and sinks.
    fn sunk(&self, at: Vector, age: f32, way: f32) -> Vector {
        let (sinks, leans) = self.sinks(age);
        let at = self.out(at);
        let (s, c) = leans.sin_cos();
        let (x, y) = (way.cos(), way.sin());
        let from = plus(at, self.at, -1.);
        let along = from[0] * x + from[1] * y;
        let (to, up) = (along * c + from[2] * s, from[2] * c - along * s);
        [at[0] + (to - along) * x, at[1] + (to - along) * y, self.at[2] + up - sinks]
    }

    /// Once a picture while it comes down. Says whether something of it broke up.
    fn goes(&mut self, seconds: f32, near: bool, bits: &mut Vec<Bit>, dice: &mut u32, now: u64) -> bool {
        let Some((age, way)) = self.falls else { return false };
        let before = self.down.iter().filter(|down| **down).count();
        if before == self.down.len() {
            return false;
        }
        self.falls = Some((age + seconds, way));
        let age = age + seconds;
        let ends = self.at[2] + 60.;
        let mut flown = 0;
        for n in 0..self.down.len() {
            if self.down[n] || self.state[n] == GONE {
                self.down[n] = true;
                continue;
            }
            let at = self.sunk(self.kind.chunks[n].middle(), age, way);
            if at[2] < ends || age > 12. {
                self.down[n] = true;
                // What arrives at the ground is pressed out to all sides.
                if near && self.kind.chunks[n].bears && flown < 3 && sprites::roll(dice) < 0.3 {
                    flown += 1;
                    let from = plus(at, self.at, -1.);
                    let flat = from[0].hypot(from[1]).max(1.);
                    let fast = 500. + 1100. * sprites::roll(dice);
                    let speed = [from[0] / flat * fast, from[1] / flat * fast, 250. + 600. * sprites::roll(dice)];
                    let off = plus(at, self.out(self.kind.chunks[n].middle()), -1.);
                    let bit = (sprites::roll(dice) * 3.99) as usize;
                    self.flies(n, bit..bit + 1, off, speed, bits, dice);
                }
            }
        }
        if near && now > self.loud + 130 {
            self.loud = now;
            let (low, top) = (self.kind.built.low, self.kind.built.top);
            // Dust out of its foot, all around it.
            let (x, y) = (sprites::roll(dice), sprites::roll(dice));
            let side = if sprites::roll(dice) > 0.5 { [low[0] + (top[0] - low[0]) * x, if y > 0.5 { top[1] } else { low[1] }, 200.] } else { [if x > 0.5 { top[0] } else { low[0] }, low[1] + (top[1] - low[1]) * y, 200.] };
            let out = spin([side[0], side[1], 0.], self.yaw.sin_cos());
            sprites::billows(self.out(side), out.map(|part| part / long(out).max(1.)), if age < TREMBLES { 380. } else { 950. });
        }
        self.down.iter().filter(|down| **down).count() != before
    }
}

/// What the hero did in one picture: from where to where, and how fast it is.
fn strikes(houses: &mut [House], at: Vector, speed: Vector, bits: &mut Vec<Bit>, dice: &mut u32, now: u64) -> Vec<Value> {
    let fast = long(speed) / M;
    if fast < CRACKS {
        return Vec::new();
    }
    let way = speed.map(|part| part / (fast * M));
    let ahead = (fast * M * 0.09).clamp(110., 1500.);
    let mut says = Vec::new();
    for house in houses.iter_mut().filter(|one| one.falls.is_none() && one.rises.is_none()) {
        if long(plus(house.at, at, -1.)) > house.kind.built.reach + ahead + 200. {
            continue;
        }
        let Some(solid) = house.solid.clone() else { continue };
        let (from, by) = (house.inner(plus(at, [0., 0., 1.], 95.)), spin(way.map(|part| part * ahead), (-house.yaw).sin_cos()));
        let Some((_, met, looks)) = solid.first(from, by, 55., &|_| true) else { continue };
        // Along a wall, or over a roof, it only brushes it.
        let into = -(0..3).map(|n| looks[n] * by[n] / ahead).sum::<f32>();
        if into < 0.25 {
            continue;
        }
        let hard = fast * into.max(0.6) > BREAKS;
        if !hard && now < house.told + 450 {
            continue;
        }
        let reach = if hard { (150. + 2.1 * fast * into).min(800.) } else { 190. };
        let (cracked, gone) = house.hit(met, reach, hard);
        if cracked.is_empty() && gone.is_empty() {
            continue;
        }
        cracked.iter().for_each(|n| house.state[*n] = CRACKED);
        let world = house.out(met);
        if gone.is_empty() {
            sprites::dents(plus(world, [0., 0., 1.], -90.), way.map(|part| -part), 130. + 3. * fast);
        } else {
            house.breaks(&gone, Some(speed), Some(bits), dice, now);
        }
        if now > house.told + 250 {
            rush::crash(if hard { fast } else { 0.6 * fast });
        }
        house.told = now;
        let falls = house.gives_way();
        if let Some(way) = falls {
            house.falls(0., way);
        } else {
            house.looks();
        }
        // What is there now is in the way from now on: in this same picture still.
        says.push(json!({"do": "wreck", "which": house.which, "cracked": cracked, "gone": gone, "at": world.map(|part| part / M), "falls": falls}));
    }
    says
}

/// Once a picture, on the game's own time, for the player's own hero.
pub unsafe fn tick(body: usize, seconds: f32, counts: bool) {
    let at: Vector = inside::read(body, inside::PLACE);
    let own: Vector = inside::read(body, inside::SPEED);
    goes(at, own, seconds, counts);
}

fn goes(at: Vector, own: Vector, seconds: f32, counts: bool) {
    let now = inside::now();
    with(|all| {
        if all.houses.is_empty() {
            all.was = Some((at, own));
            return;
        }
        // Whoever drives has no speed of its own, only its place goes on. And one that was taken somewhere else didn't fly there.
        let moved = all.was.filter(|_| seconds > 1e-4).map_or([0.; 3], |was| plus(at, was.0, -1.).map(|part| part / seconds));
        let speed = if long(moved) < 1.6 * long(own) + 200. || long(own) > 100. || long(moved) > 9000. { own } else { moved };
        // In the picture in which it is stopped it still hits as hard as it came.
        let speed = all.was.map(|was| was.1).filter(|was| long(*was) > long(speed) && long(speed) > 0.3 * long(*was)).unwrap_or(speed);
        all.was = Some((at, own));
        let All { houses, bits, says, anew, dice, .. } = all;
        if counts {
            let new = strikes(houses, at, speed, bits, dice, now);
            *anew |= !new.is_empty();
            says.extend(new);
        }
        for house in houses.iter_mut() {
            let away = long(plus(house.at, at, -1.));
            if house.within && !house.holds(at) {
                house.within = false;
                *anew = true;
            }
            if let Some(rises) = house.rises.as_mut() {
                *rises += seconds * 2.6;
                if *rises > house.kind.storeys as f32 + 1. {
                    house.rises = None;
                }
            }
            if let Some((age, _)) = house.falls {
                let near = away < FAR;
                let begins = age < TREMBLES && age + seconds >= TREMBLES;
                if near && begins {
                    crate::doom::plays("FALL", 1.);
                    crate::doom::plays("BLAST", 1.);
                    crate::doom::plays("CRUMBLE", 1.);
                }
                if near && age + seconds < 5.5 && (age * 3.) as u32 != ((age + seconds) * 3.) as u32 {
                    rush::crash((70. * (1. - away / FAR)).max(8.));
                    if age > TREMBLES {
                        crate::doom::plays("CRUMBLE", 0.9 * (1. - away / FAR));
                    }
                }
                if house.goes(seconds, near, bits, dice, now) {
                    house.looks();
                    *anew = true;
                }
            }
        }
        for bit in bits.iter_mut() {
            bit.age += seconds;
            bit.speed[2] -= 1700. * seconds;
            bit.at = plus(bit.at, bit.speed, seconds);
            bit.turn += bit.turns * seconds;
            if bit.at[2] < bit.ground && bit.speed[2] < 0. {
                bit.at[2] = bit.ground;
                bit.speed = [bit.speed[0] * 0.55, bit.speed[1] * 0.55, if bit.speed[2] < -500. { -0.28 * bit.speed[2] } else { 0. }];
                bit.turns *= 0.45;
            }
        }
        bits.retain(|bit| bit.age < bit.lasts);
        if std::mem::take(anew) {
            puts(houses);
        }
    });
}

/// Something heavy came down there (a hero that dives into the street, a boss that is thrown): what stands near it suffers too.
pub fn blasts(at: Vector, reach: f32) {
    let now = inside::now();
    with(|all| {
        let All { houses, bits, says, anew, dice, .. } = all;
        for house in houses.iter_mut().filter(|one| one.falls.is_none() && one.rises.is_none()) {
            if long(plus(house.at, at, -1.)) > house.kind.built.reach + reach {
                continue;
            }
            let (cracked, gone) = house.hit(house.inner(at), reach, true);
            if cracked.is_empty() && gone.is_empty() {
                continue;
            }
            cracked.iter().for_each(|n| house.state[*n] = CRACKED);
            if !gone.is_empty() {
                house.breaks(&gone, None, Some(bits), dice, now);
            }
            house.told = now;
            let falls = house.gives_way();
            if let Some(way) = falls { house.falls(0., way) } else { house.looks() }
            says.push(json!({"do": "wreck", "which": house.which, "cracked": cracked, "gone": gone, "at": at.map(|part| part / M), "falls": falls}));
            *anew = true;
        }
    });
}

/// Whether one of them stands there: the map of how high everything is still has the bottle in that place.
pub fn near(at: Vector) -> bool {
    with(|all| all.houses.iter().any(|one| long([one.at[0] - at[0], one.at[1] - at[1], 0.]) < one.kind.built.reach + 600.)).unwrap_or(false)
}

/// Puts what is left of them in everybody's way.
fn puts(houses: &mut [House]) {
    let rubble = READ.get().and_then(|file| file.rubble.map(|n| &file.kinds[n]));
    solid::breaks(houses.iter_mut().filter(|one| !one.within).filter_map(|house| {
        let solid = house.solid.get_or_insert_with(|| Arc::new(match (house.falls, rubble) {
            (None, _) => house.kind.solid(&house.state, [1.; 3]),
            (Some(_), Some(rubble)) => rubble.solid(&vec![GOOD; rubble.chunks.len()], heap(house.kind, rubble)),
            _ => Solid::new(Vec::new()),
        })).clone();
        (!solid.is_empty()).then(|| Stands { solid: Held::Own(solid), at: house.at, yaw: house.yaw, size: 1., room: false, shell: house.falls.is_none() })
    }).collect());
}

/// How large what is left of one is, next to how that was made.
fn heap(kind: &Kind, rubble: &Kind) -> Vector {
    let wide = |n: usize| 1.12 * (kind.built.top[n] - kind.built.low[n]) / (rubble.built.top[n] - rubble.built.low[n]).max(1.);
    [wide(0), wide(1), 0.55 + 0.05 * kind.storeys as f32]
}

/// All of it as the camera sees it.
pub fn shown(camera: &Camera, out: &mut Vec<Placed>) {
    let rubble = READ.get().and_then(|file| file.rubble.map(|n| &file.kinds[n]));
    with(|all| {
        for house in &all.houses {
            let built = &house.kind.built;
            let middle = plus(house.at, camera.at, -1.);
            let away = (long(middle) - built.reach).max(0.);
            // Behind the camera, or too far to see.
            if (0..3).map(|n| middle[n] * camera.ahead[n]).sum::<f32>() < -built.reach || away > 260_000. {
                continue;
            }
            let axes = |yaw: f32| { let (s, c) = yaw.sin_cos(); [[c, s, 0.], [-s, c, 0.], [0., 0., 1.]] };
            let one = |built: &'static Built, only: Option<Runs>, hurt: f32, middle: Vector, axes: [Vector; 3], there: f32| placed(camera, built, only, hurt, middle, axes, away, there);
            if let Some((age, way)) = house.falls {
                // It leans over its foot and sinks: where its own foot and ways are then says all of it.
                let foot = house.sunk([0.; 3], age, way);
                let ways: [Vector; 3] = std::array::from_fn(|n| { let mut to = [0.; 3]; to[n] = 1000.; plus(house.sunk(to, age, way), foot, -1.).map(|part| part / 1000.) });
                let shakes = if age < TREMBLES + 0.5 { [(age * 71.).sin() * 5., (age * 83.).cos() * 5., 0.] } else { [0.; 3] };
                if house.down.iter().any(|down| !down) {
                    if let Some(only) = &house.seen.cracked {
                        out.push(one(built, Some(only.clone()), 1., plus(plus(foot, camera.at, -1.), shakes, 1.), ways, 1.));
                    }
                }
                if let Some(rubble) = rubble {
                    let size = heap(house.kind, rubble);
                    let grown = ((age - TREMBLES) / 2.6).clamp(0., 1.);
                    let mut ways = axes(house.yaw);
                    (0..3).for_each(|n| ways[n] = ways[n].map(|part| part * size[n]));
                    let low = [middle[0], middle[1], middle[2] - (1. - grown) * rubble.built.top[2] * size[2]];
                    if grown > 0. {
                        out.push(one(&rubble.built, None, 0.35, low, ways, 1.));
                    }
                }
            } else if let Some(rises) = house.rises {
                for storey in 0..house.kind.storeys {
                    let there = (rises - storey as f32).clamp(0., 1.);
                    if there > 0. {
                        out.push(one(built, Some(house.kind.runs(|n| usize::from(house.kind.chunks[n].storey) == storey)), 0., middle, axes(house.yaw), there));
                    }
                }
            } else {
                let whole = house.seen.cracked.is_none() && !house.state.contains(&GONE);
                out.push(one(built, (!whole).then(|| house.seen.good.clone()), 0., middle, axes(house.yaw), 1.));
                if let Some(only) = &house.seen.cracked {
                    out.push(one(built, Some(only.clone()), 0.8, middle, axes(house.yaw), 1.));
                }
            }
        }
        for bit in &all.bits {
            let (s, c) = bit.turn.sin_cos();
            let [x, y, z] = bit.axis;
            // About its own axis, and then as the house is turned.
            let about = |v: Vector| -> Vector {
                let dot = v[0] * x + v[1] * y + v[2] * z;
                let cross = [y * v[2] - z * v[1], z * v[0] - x * v[2], x * v[1] - y * v[0]];
                std::array::from_fn(|n| v[n] * c + cross[n] * s + bit.axis[n] * dot * (1. - c))
            };
            let axes: [Vector; 3] = std::array::from_fn(|n| { let mut one = [0.; 3]; one[n] = bit.size; spin(about(one), bit.yaw.sin_cos()) });
            let off: Vector = std::array::from_fn(|n| (0..3).map(|k| axes[k][n] * bit.middle[k]).sum());
            let middle = plus(plus(bit.at, camera.at, -1.), off, -1.);
            let there = ((bit.lasts - bit.age) / 0.9).clamp(0., 1.);
            out.push(placed(camera, &bit.kind.built, Some(bit.only.clone()), 0.9, middle, axes, 0., there));
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn placed(camera: &Camera, built: &'static Built, only: Option<Runs>, hurt: f32, middle: Vector, axes: [Vector; 3], away: f32, there: f32) -> Placed {
    let dot = |a: Vector, b: Vector| (0..3).map(|n| a[n] * b[n]).sum::<f32>();
    let row = |way: Vector, lens: f32| [dot(axes[0], way) * lens, dot(axes[1], way) * lens, dot(axes[2], way) * lens, dot(middle, way) * lens];
    Placed {
        only, hurt, built, rows: [row(camera.right, camera.lens[0]), row(camera.up, camera.lens[1]), row(camera.ahead, 1.)], turns: std::array::from_fn(|n| [axes[0][n], axes[1][n], axes[2][n], 0.]),
        bright: 1., indoors: false, away, coat: Coat { there, ..Coat::default() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The buildings themselves come later: without them there is nothing to look at.
    fn none() -> bool {
        file().unwrap().kinds.is_empty()
    }

    fn a_house() -> House {
        let file = file().unwrap();
        let kind = file.kinds.iter().find(|one| one.name != "rubble").unwrap();
        let mut house = House::new(0, kind, [0.; 3], 0.);
        house.solid = Some(Arc::new(kind.solid(&house.state, [1.; 3])));
        house
    }

    #[test]
    fn every_building_is_whole_and_stands_on_the_ground() {
        if none() {
            return;
        }
        let file = file().unwrap();
        assert!(file.kinds.len() > 3 && file.rubble.is_some() && !file.plots.is_empty());
        for kind in &file.kinds {
            assert!(kind.built.low[2] > -150. && kind.built.numbers().len() % 12 == 0, "{}", kind.name);
            // All of its triangles belong to one of its pieces, and only to one.
            let all: u32 = kind.chunks.iter().flat_map(|one| one.bits.iter().flatten()).map(|one| one.1[1]).sum();
            assert_eq!(all as usize, kind.built.numbers().len() / 4, "{}", kind.name);
            let many = (kind.built.corners().len() / crate::models::CORNER) as u32;
            assert!(kind.built.numbers().chunks_exact(4).all(|one| u32::from_le_bytes(one.try_into().unwrap()) < many));
            assert!(kind.runs(|_| true).iter().zip(&kind.built.parts).all(|(runs, part)| runs[..] == [[part.first, part.many]]), "{}", kind.name);
        }
    }

    #[test]
    fn slowly_it_holds_then_it_cracks_and_fast_one_goes_through() {
        if none() {
            return;
        }
        let (mut bits, mut dice) = (Vec::new(), 5);
        let mut houses = vec![a_house()];
        let front = houses[0].kind.built.low[1];
        let at = [0., front - 150., 300.];
        assert!(strikes(&mut houses, at, [0., 800., 0.], &mut bits, &mut dice, 1000).is_empty());
        let says = strikes(&mut houses, at, [0., 1500., 0.], &mut bits, &mut dice, 2000);
        assert!(says[0]["gone"] == json!([]) && !says[0]["cracked"].as_array().unwrap().is_empty() && bits.is_empty());
        // The second time it gives way there.
        houses[0].solid = Some(Arc::new(houses[0].kind.solid(&houses[0].state, [1.; 3])));
        let says = strikes(&mut houses, at, [0., 1500., 0.], &mut bits, &mut dice, 3000);
        assert!(!says[0]["gone"].as_array().unwrap().is_empty() && !bits.is_empty());
        // And fast: nothing is in the way any more where it was.
        let mut houses = vec![a_house()];
        let says = strikes(&mut houses, at, [0., 12_000., 0.], &mut bits, &mut dice, 4000);
        assert!(says[0]["gone"].as_array().unwrap().len() >= 2 && says[0]["falls"].is_null());
        let solid = houses[0].kind.solid(&houses[0].state, [1.; 3]);
        assert!(solid.first([0., front - 150., 395.], [0., 300., 0.], 55., &|_| true).is_none());
        // Past it nothing happens.
        assert!(strikes(&mut houses, [0., front - 150., 300.], [12_000., 0., 0.], &mut bits, &mut dice, 5000).is_empty());
    }

    #[test]
    fn with_a_storey_gone_it_comes_down_to_the_last_piece() {
        if none() {
            return;
        }
        let mut house = a_house();
        assert!(house.gives_way().is_none());
        for n in 0..house.state.len() {
            if house.kind.chunks[n].storey == 0 && house.kind.chunks[n].middle()[0] > 0. {
                house.state[n] = GONE;
            }
        }
        // Everything on one side: to there it leans.
        let way = house.gives_way().unwrap();
        assert!(way.cos() > 0.7, "{way}");
        house.falls(0., way);
        let (mut bits, mut dice, mut time) = (Vec::new(), 9, 0.);
        while house.down.iter().any(|down| !down) {
            house.goes(0.05, true, &mut bits, &mut dice, (time * 1000.) as u64 + 1000);
            time += 0.05;
            assert!(time < 13.);
        }
        assert!(time > 1.5 && time < 9., "{time}");
        assert!(!bits.is_empty() && bits.len() <= MOST);
    }

    #[test]
    fn a_heap_of_it_is_not_in_the_way_for_long() {
        if none() {
            return;
        }
        let file = file().unwrap();
        let rubble = &file.kinds[file.rubble.unwrap()];
        let house = a_house();
        let size = heap(house.kind, rubble);
        assert!(rubble.built.top[2] * size[2] < 700. && size[0] > 0.3);
    }
}
