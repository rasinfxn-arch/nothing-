//! Our own houses, rooms and land, solid for every body of the game. DCUO moves its bodies with Havok, which knows nothing of them; so ours stands
//! behind two of Havok's functions: the one that moves a body on (`moved`: no further than our walls, and not through our floors), and the one that
//! says what a body stands on (`stands`). Then walking, landing and running are the game's own there as everywhere else.
use crate::inside::{self, read};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, RwLock};
use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_EXECUTE_READWRITE};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

type Vector = [f32; 3];

/// How large a square of the map of triangles is.
const SQUARE: f32 = 120.;
/// What looks up at least that much is a floor, and as much down a ceiling.
const FLOOR: f32 = 0.6;
/// As high as a step may be, and how wide a body is.
const STEP: f32 = 46.;
const WIDE: f32 = 28.;
/// The middles of the balls a body is made of, over its feet.
const BALLS: [f32; 2] = [STEP + WIDE, 146.];

fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

fn cross(a: Vector, b: Vector) -> Vector {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn spin([x, y, z]: Vector, (s, c): (f32, f32)) -> Vector {
    [x * c - y * s, x * s + y * c, z]
}

/// The place of a triangle that is nearest to there.
fn nearest(p: Vector, [a, b, c]: &[Vector; 3]) -> Vector {
    let (ab, ac, ap) = (plus(*b, *a, -1.), plus(*c, *a, -1.), plus(p, *a, -1.));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0. && d2 <= 0. {
        return *a;
    }
    let bp = plus(p, *b, -1.);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0. && d4 <= d3 {
        return *b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0. && d1 >= 0. && d3 <= 0. {
        return plus(*a, ab, d1 / (d1 - d3));
    }
    let cp = plus(p, *c, -1.);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0. && d5 <= d6 {
        return *c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0. && d2 >= 0. && d6 <= 0. {
        return plus(*a, ac, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0. && d4 - d3 >= 0. && d5 - d6 >= 0. {
        return plus(*b, plus(*c, *b, -1.), (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let all = 1. / (va + vb + vc);
    plus(plus(*a, ab, vb * all), ac, vc * all)
}

/// A ball on its way from there by so much touches a triangle: after which part, where, and which way that looks.
fn touches(from: Vector, by: Vector, wide: f32, three: &[Vector; 3], looks: Vector) -> Option<(f32, Vector, Vector)> {
    if wide <= 0. {
        let (gap, comes) = (dot(plus(from, three[0], -1.), looks), dot(by, looks));
        let part = -gap / comes;
        if !(0. ..=1.).contains(&part) {
            return None;
        }
        let at = plus(from, by, part);
        let on = nearest(at, three);
        let off = plus(at, on, -1.);
        return (dot(off, off) < 0.25).then(|| (part, at, if gap < 0. { looks.map(|part| -part) } else { looks }));
    }
    let long = dot(by, by).sqrt();
    let mut part = 0.;
    for _ in 0..26 {
        let at = plus(from, by, part);
        let on = nearest(at, three);
        let off = plus(at, on, -1.);
        let far = dot(off, off).sqrt();
        let way = if far > 0.01 { off.map(|part| part / far) } else if dot(by, looks) > 0. { looks.map(|part| -part) } else { looks };
        if far - wide < 0.15 {
            // What one only moves along or away from isn't in the way.
            return (dot(by, way) < -0.01 * long).then_some((part, on, way));
        }
        if long < 0.01 {
            return None;
        }
        part += (far - wide) / long;
        if part > 1. {
            return None;
        }
    }
    None
}

/// Triangles, and a map of which are where.
pub struct Solid {
    threes: Vec<([Vector; 3], Vector)>,
    low: Vector,
    top: Vector,
    wide: usize,
    tall: usize,
    first: Vec<u32>,
    list: Vec<u32>,
}

impl Solid {
    pub fn new(all: Vec<[Vector; 3]>) -> Self {
        let threes: Vec<([Vector; 3], Vector)> = all.into_iter().filter_map(|three| {
            let looks = cross(plus(three[1], three[0], -1.), plus(three[2], three[0], -1.));
            let long = dot(looks, looks).sqrt();
            (long > 1e-3 && long.is_finite()).then(|| (three, looks.map(|part| part / long)))
        }).collect();
        let (mut low, mut top) = ([f32::MAX; 3], [f32::MIN; 3]);
        threes.iter().flat_map(|one| one.0).for_each(|at| (0..3).for_each(|n| (low[n], top[n]) = (low[n].min(at[n]), top[n].max(at[n]))));
        if threes.is_empty() {
            (low, top) = ([0.; 3], [0.; 3]);
        }
        let side = |n: usize| ((top[n] - low[n]) / SQUARE) as usize + 1;
        let (wide, tall) = (side(0), side(1));
        let mut squares = vec![Vec::new(); wide * tall];
        for (n, (three, _)) in threes.iter().enumerate() {
            let reach = |k: usize, most: usize| { let (a, b) = three.iter().fold((f32::MAX, f32::MIN), |(a, b), at| (a.min(at[k]), b.max(at[k]))); (((a - low[k]) / SQUARE) as usize)..=(((b - low[k]) / SQUARE) as usize).min(most - 1) };
            for y in reach(1, tall) {
                for x in reach(0, wide) {
                    squares[y * wide + x].push(n as u32);
                }
            }
        }
        let mut first = vec![0];
        let mut list = Vec::new();
        for some in squares {
            list.extend(some);
            first.push(list.len() as u32);
        }
        Self { threes, low, top, wide, tall, first, list }
    }

    pub fn is_empty(&self) -> bool {
        self.threes.is_empty()
    }

    /// What is first in the way of a ball from there by so much. `counts` says by the way it looks whether something counts.
    pub fn first(&self, from: Vector, by: Vector, wide: f32, counts: &dyn Fn(Vector) -> bool) -> Option<(f32, Vector, Vector)> {
        // Only the part of the way that is in here.
        let (mut a, mut b) = (0f32, 1f32);
        for n in 0..3 {
            let (low, top) = (self.low[n] - wide - 1., self.top[n] + wide + 1.);
            if by[n].abs() < 1e-4 {
                if !(low..top).contains(&from[n]) {
                    return None;
                }
                continue;
            }
            let (x, y) = ((low - from[n]) / by[n], (top - from[n]) / by[n]);
            (a, b) = (a.max(x.min(y)), b.min(x.max(y)));
        }
        if a >= b || self.threes.is_empty() {
            return None;
        }
        let flat = by[0].hypot(by[1]) * (b - a);
        let steps = (flat / (SQUARE * 0.5)) as usize + 1;
        let round = wide + SQUARE * 0.26;
        let mut best: Option<(f32, Vector, Vector)> = None;
        let mut before: Option<[usize; 4]> = None;
        for step in 0..=steps {
            let part = a + (b - a) * step as f32 / steps as f32;
            // What comes later than what was found can't be first.
            if best.is_some_and(|best| part - 1.5 / steps as f32 > best.0) {
                break;
            }
            let at = plus(from, by, part);
            let reach = |n: usize, most: usize| [((at[n] - round - self.low[n]) / SQUARE).max(0.) as usize, (((at[n] + round - self.low[n]) / SQUARE).max(0.) as usize).min(most - 1)];
            let ([x0, x1], [y0, y1]) = (reach(0, self.wide), reach(1, self.tall));
            for y in y0..=y1.min(self.tall - 1) {
                for x in x0..=x1 {
                    if before.is_some_and(|[a, b, c, d]| (a..=b).contains(&x) && (c..=d).contains(&y)) {
                        continue;
                    }
                    let square = y * self.wide + x;
                    for n in &self.list[self.first[square] as usize..self.first[square + 1] as usize] {
                        let (three, looks) = &self.threes[*n as usize];
                        if let Some(hit) = touches(from, by, wide, three, *looks).filter(|hit| best.is_none_or(|best| hit.0 < best.0) && counts(hit.2)) {
                            best = Some(hit);
                        }
                    }
                }
            }
            before = Some([x0, x1, y0, y1]);
        }
        best
    }
}

/// What others made stays as it is; a building that breaks has another one after every hit.
#[derive(Clone)]
pub enum Held {
    Of(&'static Solid),
    Own(Arc<Solid>),
}

impl std::ops::Deref for Held {
    type Target = Solid;
    fn deref(&self) -> &Solid {
        match self {
            Held::Of(one) => one,
            Held::Own(one) => one,
        }
    }
}

/// One of them in the world. A room is only there for who went in, or its walls would be in the way of whoever swings by.
#[derive(Clone)]
pub struct Stands {
    pub solid: Held,
    pub at: Vector,
    pub yaw: f32,
    pub size: f32,
    pub room: bool,
    /// Walls around one: the camera stays within them.
    pub shell: bool,
}

impl Stands {
    fn into(&self, at: Vector) -> Vector {
        spin(plus(at, self.at, -1.), (-self.yaw).sin_cos()).map(|part| part / self.size)
    }

}

static HERE: RwLock<Vec<Stands>> = RwLock::new(Vec::new());

/// The buildings that break (`wrecks`).
static BREAK: RwLock<Vec<Stands>> = RwLock::new(Vec::new());

pub fn breaks(all: Vec<Stands>) {
    if let Ok(mut here) = BREAK.write() {
        *here = all;
    }
}

pub fn here(all: Vec<Stands>) {
    if let Ok(mut here) = HERE.write() {
        *here = all;
    }
}

/// What a ball meets first of all our houses. `room`: those one goes into by a door count too.
pub fn cast(from: Vector, to: Vector, wide: f32, room: bool, counts: &dyn Fn(Vector) -> bool) -> Option<(f32, Vector, Vector)> {
    meets(from, to, wide, &|one| room || !one.room, counts)
}

/// Whether anything of ours stands around here.
pub fn any() -> bool {
    HERE.read().is_ok_and(|here| here.iter().any(|one| one.shell)) || BREAK.read().is_ok_and(|here| !here.is_empty())
}

/// How much of the way from the hero to the camera is free of the walls of houses and rooms, 0 to 1.
pub fn behind(from: Vector, to: Vector) -> f32 {
    meets(from, to, 13., &|one| one.shell && (!one.room || in_room()), &|_| true).map_or(1., |hit| hit.0)
}

fn meets(from: Vector, to: Vector, wide: f32, which: &dyn Fn(&Stands) -> bool, counts: &dyn Fn(Vector) -> bool) -> Option<(f32, Vector, Vector)> {
    let by = plus(to, from, -1.);
    let long = dot(by, by);
    let (here, breaks) = (HERE.read().ok()?, BREAK.read().ok()?);
    here.iter().chain(breaks.iter()).filter(|one| which(one)).filter_map(|one| {
        // Does the way come near it at all?
        let reach = one.solid.low.iter().chain(&one.solid.top).fold(0f32, |most, part| most.max(part.abs())) * 1.74 * one.size + wide;
        let to_it = plus(one.at, from, -1.);
        let near = if long > 0. { (dot(to_it, by) / long).clamp(0., 1.) } else { 0. };
        let off = plus(to_it, by, -near);
        if dot(off, off) > reach * reach {
            return None;
        }
        let turn = (-one.yaw).sin_cos();
        let (part, at, looks) = one.solid.first(one.into(from), spin(by, turn).map(|part| part / one.size), wide / one.size, &|looks| counts(looks))?;
        let back = one.yaw.sin_cos();
        Some((part, plus(one.at, spin(at, back), one.size), spin(looks, back)))
    }).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The highest floor of ours there between those heights: houses and land.
pub fn floor(at: Vector, top: f32, low: f32, room: bool) -> Option<f32> {
    let land = crate::land::under(at).filter(|high| (low..=top).contains(high));
    let inner = [[0., 0.], [16., 0.], [-16., 0.], [0., 16.], [0., -16.]].iter().filter_map(|[x, y]| {
        let (x, y) = (at[0] + x, at[1] + y);
        cast([x, y, top], [x, y, low], 0., room, &|looks| looks[2] > FLOOR).map(|hit| hit.1[2])
    }).max_by(f32::total_cmp);
    land.into_iter().chain(inner).max_by(f32::total_cmp)
}

/// A body wanted to go from there to there: where our walls and floors let it, and whether it came down on one of them.
pub fn walks(from: Vector, to: Vector, room: bool) -> (Vector, bool) {
    let (mut at, mut rest) = (from, plus(to, from, -1.));
    for _ in 0..4 {
        let far = dot(rest, rest).sqrt();
        if far < 0.02 {
            break;
        }
        let hit = BALLS.iter().filter_map(|high| cast(plus(at, [0., 0., 1.], *high), plus(plus(at, [0., 0., 1.], *high), rest, 1. + 1. / far), WIDE, room, &|looks| looks[2] < FLOOR)).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((part, _, looks)) = hit else {
            at = plus(at, rest, 1.);
            break;
        };
        let goes = (part * (far + 1.) - 0.5).clamp(0., far) / far;
        at = plus(at, rest, goes);
        rest = rest.map(|part| part * (1. - goes));
        // Along it, and never up it.
        let flat = looks[0].hypot(looks[1]);
        let looks = if looks[2].abs() < FLOOR && flat > 0.1 { [looks[0] / flat, looks[1] / flat, 0.] } else { looks };
        rest = plus(rest, looks, -dot(rest, looks).min(0.));
    }
    // A wall somebody is already a little in pushes out.
    for high in BALLS {
        let middle = plus(at, [0., 0., 1.], high);
        for way in [[1f32, 0., 0.], [-1., 0., 0.], [0., 1., 0.], [0., -1., 0.]] {
            if let Some((part, on, looks)) = cast(middle, plus(middle, way, WIDE - 4.), 0., room, &|looks| looks[2].abs() < FLOOR) {
                let _ = (part, on);
                let deep = WIDE - 4. - dot(plus(middle, on, -1.), looks);
                let flat = [looks[0], looks[1], 0.];
                if deep > 0. {
                    at = plus(at, flat, deep.min(6.));
                }
            }
        }
    }
    let high = at[2].max(from[2]) + STEP;
    match floor(at, high, at[2], room) {
        Some(floor) if floor >= at[2] => ([at[0], at[1], floor], true),
        _ => (at, false),
    }
}

// ---- Havok -------------------------------------------------------------------------------------------------------------------------------------------

type Moves = unsafe extern "system" fn(usize, usize, usize, usize, usize) -> usize;
type Asks = unsafe extern "system" fn(usize, usize, usize, usize) -> usize;
/// Where the two are in the program, and how each begins: nine bytes that can stand anywhere.
const MOVES: usize = 0x141_3e10;
const ASKS: usize = 0x141_1450;
const MOVES_LOOKS: [u8; 9] = [0x48, 0x83, 0xec, 0x38, 0x48, 0x8b, 0x44, 0x24, 0x60];
const ASKS_LOOKS: [u8; 9] = [0x40, 0x57, 0x48, 0x81, 0xec, 0x40, 0x02, 0x00, 0x00];
static MOVES_WAS: AtomicUsize = AtomicUsize::new(0);
static ASKS_WAS: AtomicUsize = AtomicUsize::new(0);
/// The own hero's: not while it sits in a car, and rooms count only if it is in one.
static MINE: AtomicUsize = AtomicUsize::new(0);
static ROOM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// In what moves a body: its speed (meters), and the shape that has its place (meters, the feet).
const SPEED: usize = 0x60;
const GHOST: usize = 0x80;
const PLACE: usize = 0x120;
/// Of the answer what a body stands on: 2 something that holds it; which way that looks, how fast it moves, how far it is.
const HELD: u32 = 2;

pub fn mine(body: usize, room: bool) {
    MINE.store(if body == 0 { 0 } else { unsafe { read::<usize>(body, crate::land::PROXY) } }, Relaxed);
    ROOM.store(room, Relaxed);
}

pub fn in_room() -> bool {
    ROOM.load(Relaxed)
}

pub fn works() -> bool {
    MOVES_WAS.load(Relaxed) != 0 && ASKS_WAS.load(Relaxed) != 0
}

unsafe fn place_of(proxy: usize) -> Option<(usize, Vector)> {
    let ghost = read::<usize>(proxy, GHOST);
    let at: Vector = if ghost == 0 { return None } else { read(ghost, PLACE) };
    at.iter().all(|part| part.is_finite() && part.abs() < 1e5).then(|| (ghost, at.map(|part| part * 100.)))
}

/// Whether ours counts for this body, and whether rooms do.
fn counts(proxy: usize) -> Option<bool> {
    let own = MINE.load(Relaxed) == proxy;
    (!own || !crate::scene::rides()).then(|| !own || in_room())
}

unsafe extern "system" fn moved(proxy: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let original: Moves = std::mem::transmute(MOVES_WAS.load(Relaxed));
    let before = place_of(proxy);
    let said = original(proxy, a, b, c, d);
    if let (Some((_, from)), Some((ghost, to)), Some(room)) = (before, place_of(proxy), counts(proxy)) {
        // Whoever is taken somewhere else isn't walking there.
        if (0..3).any(|n| (to[n] - from[n]).abs() > 1500.) {
            return said;
        }
        let (at, lands) = walks(from, to, room);
        if at != to {
            inside::put(ghost, PLACE, at.map(|part| part / 100.));
        }
        if lands && read::<f32>(proxy, SPEED + 8) < 0. {
            inside::put(proxy, SPEED + 8, 0f32);
        }
    }
    said
}

unsafe extern "system" fn stands(proxy: usize, way: usize, out: usize, more: usize) -> usize {
    let original: Asks = std::mem::transmute(ASKS_WAS.load(Relaxed));
    let said = original(proxy, way, out, more);
    if out != 0 && read::<u32>(out, 0) != HELD && read::<f32>(proxy, SPEED + 8) < 0.5 {
        if let (Some((_, at)), Some(room)) = (place_of(proxy), counts(proxy)) {
            if floor(at, at[2] + STEP, at[2] - 5., room).is_some() {
                inside::put(out, 0x10, [0f32, 0., 1., 0.]);
                inside::put(out, 0x20, [0f32; 4]);
                inside::put(out, 0x30, 0f32);
                inside::put(out, 0, HELD);
            }
        }
    }
    said
}

/// Puts ours before both, if they are what they should be.
pub unsafe fn install(base: usize) {
    for (at, looks, ours, was) in [(MOVES, MOVES_LOOKS, moved as *const () as usize, &MOVES_WAS), (ASKS, ASKS_LOOKS, stands as *const () as usize, &ASKS_WAS)] {
        let there = base + at;
        let fits = read::<[u8; 9]>(there, 0) == looks;
        crate::graphics::note(&format!("our houses are solid ({at:x}): {fits}"));
        let Some(page) = crate::prompts::near(base).filter(|_| fits) else { continue };
        let jump = [&[0x48u8, 0xb8][..], &ours.to_le_bytes(), &[0xff, 0xe0]].concat();
        let back = [&looks[..], &[0xff, 0x25, 0, 0, 0, 0], &(there + 9).to_le_bytes()].concat();
        std::ptr::copy_nonoverlapping(jump.as_ptr(), page, jump.len());
        std::ptr::copy_nonoverlapping(back.as_ptr(), page.add(32), back.len());
        was.store(page as usize + 32, Relaxed);
        let mut old = 0;
        if VirtualProtect(there as *const _, 8, PAGE_EXECUTE_READWRITE, &mut old) != 0 {
            let d = ((page as isize - (there + 5) as isize) as i32).to_le_bytes();
            // All at once: another thread may be on its way in.
            (there as *mut u64).write_unaligned(u64::from_le_bytes([0xe9, d[0], d[1], d[2], d[3], looks[5], looks[6], looks[7]]));
            VirtualProtect(there as *const _, 8, old, &mut old);
            FlushInstructionCache(GetCurrentProcess(), std::ptr::null(), 0);
        } else {
            was.store(0, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad([a, b, c, d]: [Vector; 4]) -> [[Vector; 3]; 2] {
        [[a, b, c], [a, c, d]]
    }

    /// A floor of 20 m, a wall across it at x 500 with a door of 100 in it, stairs behind, and a ceiling over those.
    fn place() -> &'static Solid {
        let mut all = Vec::new();
        all.extend(quad([[-1000., -1000., 0.], [1000., -1000., 0.], [1000., 1000., 0.], [-1000., 1000., 0.]]));
        for (a, b) in [(-1000., -50.), (50., 1000.)] {
            all.extend(quad([[500., a, 0.], [500., b, 0.], [500., b, 300.], [500., a, 300.]]));
        }
        for n in 0..5 {
            let (x, z) = (600. + 30. * n as f32, 20. * n as f32);
            all.extend(quad([[x, -200., z], [x, 200., z], [x, 200., z + 20.], [x, -200., z + 20.]]));
            all.extend(quad([[x, -200., z + 20.], [x + 30., -200., z + 20.], [x + 30., 200., z + 20.], [x, 200., z + 20.]]));
        }
        all.extend(quad([[-1000., 400., 200.], [1000., 400., 200.], [1000., 1000., 200.], [-1000., 1000., 200.]]));
        Box::leak(Box::new(Solid::new(all)))
    }

    #[test]
    fn walls_stop_doors_let_through_stairs_lead_up_and_nobody_falls() {
        here(vec![Stands { solid: Held::Of(place()), at: [5000., 300., 40.], yaw: std::f32::consts::FRAC_PI_2, size: 1., room: false, shell: false }]);
        // (It is turned: its x is the world's y.)
        let world = |x: f32, y: f32, z: f32| [5000. - y, 300. + x, 40. + z];
        let goes = |mut at: Vector, by: Vector, steps: usize| { for _ in 0..steps { at = walks(at, plus(at, by, 1.), false).0; } at };
        let wall = goes(world(0., 300., 0.), [0., 12., -3.], 120);
        assert!((wall[1] - (300. + 500. - WIDE)).abs() < 2. && (wall[2] - 40.).abs() < 0.1, "{wall:?}");
        // However fast.
        let fast = goes(world(0., 300., 0.), [0., 900., 0.], 3);
        assert!(fast[1] < 300. + 500. - WIDE + 1., "{fast:?}");
        // Through the door and up the stairs.
        let up = goes(world(0., 0., 0.), [0., 10., -3.], 74);
        assert!((up[2] - 140.).abs() < 0.1, "{up:?}");
        // Along the wall the rest of the way goes on.
        let along = goes(wall, [6., 6., 0.], 35);
        assert!((along[0] - wall[0]).abs() > 200.&& along[1] < 300. + 500., "{along:?} {wall:?}");
        // Down from high up: on the floor. And up only to the ceiling.
        let down = walks(world(-500., 0., 900.), world(-500., 0., -900.), false);
        assert!(down.1 && (0..3).all(|n| (down.0[n] - world(-500., 0., 0.)[n]).abs() < 0.1), "{down:?}");
        let roof = goes(world(-500., 700., 0.), [0., 0., 20.], 30);
        assert!(roof[2] < 40. + 200. - 174. + 2., "{roof:?}");
        assert_eq!(floor(world(-500., 0., 3.), 90., 35., false), Some(40.));
        assert!(cast(world(0., 300., 100.), world(900., 300., 100.), 0., false, &|_| true).is_some_and(|hit| (hit.1[1] - 800.).abs() < 0.1 && hit.2[1] < -0.99));
        here(vec![]);
    }

    #[test]
    fn a_room_counts_only_for_who_is_in_it() {
        let one = Stands { solid: Held::Of(place()), at: [0.; 3], yaw: 0., size: 2., room: true, shell: true };
        let way = (plus([0.; 3], [0., 0., 1.], 50.), [0., 0., -50.]);
        let hits = |room| { let all = [one.clone()]; all.iter().filter(|one| room || !one.room).any(|one| one.solid.first(one.into(way.0), plus(way.1, way.0, -1.).map(|part| part / 2.), 0., &|_| true).is_some()) };
        assert!(hits(true) && !hits(false));
    }
}
