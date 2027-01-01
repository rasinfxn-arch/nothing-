//! What really stands in the way: houses, streets, bridges, all that holds a hero. The game keeps that apart from its own things (it is
//! Havok's), so `FastTrace` and moving a body on (`things::shift`) pass through every house. The function that DCUO's own camera and
//! `Actor.Trace` end in asks the right ones: it sends a ball from one place to another.
use crate::inside::read;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

type Vector = [f32; 3];

/// Where that function is in the program, and how it begins.
const CAST: usize = 0xcb_bdc0;
const LOOKS: u128 = 0x5741_5641_5541_5441_5756_5518_245c_8948;
/// From the program to what it asks: the world, what of it is solid, and Havok's own.
const WORLD: [usize; 3] = [0x216_2c30, 0x1e8, 0x88];
/// (where it hit, which way that looks, to, from, things that move too, how big the ball is, more about it, flags) -> what it was
type Cast = unsafe extern "system" fn(*mut Vector, *mut Vector, *const Vector, *const Vector, u8, *const Vector, *mut u8, i32) -> usize;

/// The balls a standing body is made of: how high the middle of each is over the feet, and how wide they are.
const BALLS: [f32; 3] = [WIDE + SKIN, 96., 150.];
const WIDE: f32 = 40.;
/// So far it stays away from what it touches.
const SKIN: f32 = 2.;
/// What looks up more than that is ground, and down more than that a ceiling.
const GROUND: f32 = 0.64;
const ROOF: f32 = -0.6;

/// Where something was hit, and which way it looks there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub at: Vector,
    pub way: Vector,
}

/// What somebody met on the way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Met {
    pub ground: bool,
    pub roof: bool,
    /// Which way the wall looks.
    pub wall: Option<Vector>,
}

fn dot(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| a[n] * b[n]).sum()
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

unsafe fn function() -> Option<Cast> {
    static THERE: AtomicUsize = AtomicUsize::new(1);
    if THERE.load(Relaxed) == 1 {
        let base = if cfg!(test) { 0 } else { GetModuleHandleW(std::ptr::null()) as usize };
        let found = base != 0 && read::<u128>(base, CAST) == LOOKS;
        crate::graphics::note(&format!("walls can be asked for: {found}"));
        if found {
            crate::land::install(base, base + CAST);
        }
        THERE.store(if found { base + CAST } else { 0 }, Relaxed);
    }
    let there = THERE.load(Relaxed);
    (there != 0).then(|| std::mem::transmute::<usize, Cast>(there))
}

/// Whether the game can be asked at all.
pub fn known() -> bool {
    unsafe { function().is_some() }
}

/// Sends a ball (0: a line) from there to there: what it touches first. Only on the game's own time.
pub unsafe fn cast(from: Vector, to: Vector, wide: f32) -> Option<Hit> {
    let ask = function()?;
    // While a map comes there is nothing to ask yet.
    let world = WORLD.iter().fold(ask as usize - CAST, |at, next| if at == 0 { 0 } else { read::<usize>(at, *next) });
    if world == 0 {
        return None;
    }
    if from.iter().chain(&to).any(|part| !part.is_finite()) || from == to {
        return None;
    }
    let (mut at, mut way, size) = ([f32::NAN; 3], [0f32; 3], [wide, 0., 0.]);
    ask(&mut at, &mut way, &to, &from, 0, &size, std::ptr::null_mut(), 0);
    let long = dot(way, way).sqrt();
    (at.iter().all(|part| part.is_finite()) && long > 0.5).then(|| Hit { at, way: way.map(|part| part / long) })
}

/// What is under a place, no further down than that.
pub unsafe fn under(at: Vector, deep: f32) -> Option<f32> {
    cast([at[0], at[1], at[2] + 60.], [at[0], at[1], at[2] - deep], 0.).map(|hit| hit.at[2])
}

/// A body goes from there (its feet) by so much: where it is then, and what was in its way. It slides along that. `asks` is `cast`.
pub fn slides(from: Vector, by: Vector, asks: impl Fn(Vector, Vector, f32) -> Option<Hit>) -> (Vector, Met) {
    let (mut at, mut rest, mut met) = (from, by, Met::default());
    let mut before: Option<Vector> = None;
    for _ in 0..4 {
        let far = dot(rest, rest).sqrt();
        if far < 0.5 {
            break;
        }
        let way = rest.map(|part| part / far);
        let first = BALLS.iter().filter_map(|high| {
            let middle = plus(at, [0., 0., 1.], *high);
            let hit = asks(middle, plus(middle, way, far + SKIN), WIDE)?;
            let against = dot(way, hit.way);
            // Out of something it always gets.
            (against < -0.01).then(|| {
                let gap = dot(plus(middle, hit.at, -1.), hit.way) - WIDE - SKIN;
                ((gap / -against).clamp(0., far), hit.way, gap)
            })
        }).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((goes, looks, gap)) = first.filter(|first| first.0 < far) else {
            at = plus(at, rest, 1.);
            break;
        };
        at = plus(at, way, goes);
        if gap < 0. {
            at = plus(at, looks, (-gap).min(6.));
        }
        if looks[2] > GROUND {
            met.ground = true;
        } else if looks[2] < ROOF {
            met.roof = true;
        } else {
            met.wall = Some(looks);
        }
        rest = plus(rest, way, -goes);
        rest = plus(rest, looks, -dot(rest, looks));
        // Into a corner: no further.
        if before.is_some_and(|before| dot(rest, before) < -0.01) {
            break;
        }
        before = Some(looks);
    }
    (at, met)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat things: a place on each and which way it looks. What a ball touches of them.
    fn room(things: &[(Vector, Vector)]) -> impl Fn(Vector, Vector, f32) -> Option<Hit> + '_ {
        move |from, to, wide| {
            let goes = plus(to, from, -1.);
            things.iter().filter_map(|(on, way)| {
                let (gap, comes) = (dot(plus(from, *on, -1.), *way) - wide, -dot(goes, *way));
                (comes > 0. && gap <= comes).then(|| (gap / comes, Hit { at: plus(plus(from, goes, (gap / comes).max(0.)), *way, -wide), way: *way }))
            }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|one| one.1)
        }
    }

    #[test]
    fn a_wall_stops_and_lets_slide() {
        let things = [([500., 0., 0.], [-1., 0., 0.]), ([0., 0., 0.], [0., 0., 1.])];
        // Straight into it, however fast.
        let (at, met) = slides([0., 0., 300.], [5000., 0., 0.], room(&things));
        assert!((at[0] - 458.).abs() < 1. && met.wall == Some([-1., 0., 0.]) && !met.ground, "{at:?} {met:?}");
        // Along it the rest of the way goes on; and once it is there nothing holds it back.
        let (at, _) = slides(at, [300., 400., 0.], room(&things));
        assert!((at[0] - 458.).abs() < 1. && (at[1] - 400.).abs() < 1., "{at:?}");
        assert!(slides(at, [-300., 0., 0.], room(&things)).0[0] < 160.);
        // Down on the ground, and into the corner of both.
        let (at, met) = slides([0., 0., 300.], [900., 0., -900.], room(&things));
        assert!(met.ground && met.wall.is_some() && at[2] > -1. && at[0] < 459., "{at:?} {met:?}");
    }

    #[test]
    fn with_nothing_there_it_just_goes() {
        assert_eq!(slides([1., 2., 3.], [10., 20., 30.], room(&[])), ([11., 22., 33.], Met::default()));
    }
}
