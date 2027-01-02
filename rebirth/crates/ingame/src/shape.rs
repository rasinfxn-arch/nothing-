//! Stretches heroes: wider, narrower, higher, lower, as their players picked it on the Wardrobe's page "Body". DCUO has sizes, but none of that.
//! The engine has it, though: everything that stands on a map has a size for each direction, and a function of the game's scripts that sets it. With
//! it goes all a hero wears and holds, and its shadow. Each player's game does it for everybody it shows (the server says how: `tint::dyes`).
//!
//! It is stretched from its feet, so they stay on the ground: nothing else has to move (seen in the game; moving the point it turns around lifted it).
use crate::inside::{self, read, PLACE};
use crate::{graphics, peers, things, tint};
use std::sync::Mutex;

/// In everything on a map, behind its place and its turn: how large it is, and that for each direction.
const SIZE: usize = 0xe8;
const SIZES: usize = 0xec;
/// Another player's body is looked for this often, in milliseconds, and is no longer that one's when it is this far from where that one is.
const AGAIN: u64 = 700;
const AWAY: f32 = 5000.;
/// So long what the player pulls at counts, before the server says the same.
const TRIES: u64 = 2500;

type Vector = [f32; 3];

/// A body that is stretched, or was: whose, its number and place, how large it was made, and how large it was made here.
struct Body {
    who: u8,
    body: (usize, usize),
    was: Vector,
    now: Vector,
}

static BODIES: Mutex<(Vec<Body>, u64)> = Mutex::new((Vec::new(), 0));
/// What the player here is just trying.
static MINE: Mutex<Option<([f32; 2], u64)>> = Mutex::new(None);

/// The player pulls at the sliders: the hero here is like that at once.
pub fn tries(shape: [f32; 2]) {
    if let Ok(mut mine) = MINE.lock() {
        *mine = Some((shape, inside::now()));
    }
}

fn like(a: Vector, b: Vector) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.002)
}

unsafe fn sets(object: usize, size: Vector) {
    static SET: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let Some(function) = *SET.get_or_init(|| {
        let found = things::native("intAActorexecSetDrawScale3D");
        graphics::note(&format!("stretching heroes: {found:x?}"));
        found
    }) else { return };
    // As the game's scripts say a place or a size: a word for that, and three numbers.
    let mut told = vec![0x23];
    size.iter().for_each(|part| told.extend(part.to_le_bytes()));
    things::call(function, object, &told);
}

/// How large that body is, if it is as the engine makes them.
unsafe fn sizes(object: usize) -> Option<Vector> {
    let (size, sizes): (f32, Vector) = (read(object, SIZE), read(object, SIZES));
    let fine = |one: f32| (0.05..20.).contains(&one);
    (fine(size) && sizes.iter().all(|one| fine(*one))).then_some(sizes)
}

/// Before every picture, on the game's own time. `own`: the hero here.
pub unsafe fn tick(own: usize) {
    if own == 0 {
        return;
    }
    let now = inside::now();
    let mut wanted = tint::shapes();
    if let Some((shape, _)) = MINE.lock().ok().and_then(|mine| *mine).filter(|mine| now < mine.1 + TRIES) {
        wanted.retain(|one| one.0 != 0);
        wanted.push((0, shape));
    }
    let Ok(mut all) = BODIES.lock() else { return };
    let (bodies, again) = &mut *all;
    if bodies.is_empty() && wanted.iter().all(|one| one.1 == [1.; 2]) {
        return;
    }
    // Whoever is not that body any more: the game made another one, or gave this one to somebody else.
    bodies.retain(|one| {
        let object = one.body.1;
        if !things::is_there(one.body) {
            return false;
        }
        let same = if one.who == 0 { object == own } else {
            let at: Vector = read(object, PLACE);
            peers::place_of(u64::from(one.who)).is_some_and(|place| (0..3).map(|n| (at[n] - place[n]).powi(2)).sum::<f32>() < AWAY * AWAY)
        };
        if !same && sizes(object).is_some_and(|size| like(size, one.now)) {
            sets(object, one.was);
        }
        same
    });
    for (who, [wide, high]) in wanted {
        let n = match bodies.iter().position(|one| one.who == who) {
            Some(n) => n,
            None if [wide, high] == [1.; 2] || now < *again => continue,
            None => {
                // Looking through everything there is takes a moment.
                *again = now + AGAIN;
                let taken: Vec<usize> = bodies.iter().map(|one| one.body.1).chain([own]).collect();
                let body = if who == 0 { things::numbered().into_iter().find(|one| one.1 == own) } else { peers::place_of(u64::from(who)).and_then(|at| crate::follow::body_of(own, at, &taken)) };
                let Some((body, was)) = body.and_then(|body| Some((body, sizes(body.1)?))) else { continue };
                graphics::note(&format!("stretching heroes: player {who} is {was:?}, wants {wide:.2} by {high:.2}"));
                bodies.push(Body { who, body, was, now: was });
                bodies.len() - 1
            }
        };
        let one = &mut bodies[n];
        let Some(is) = sizes(one.body.1) else { continue };
        let to = [one.was[0] * wide, one.was[1] * wide, one.was[2] * high];
        if like(is, to) {
            continue;
        }
        sets(one.body.1, to);
        one.now = to;
    }
}
