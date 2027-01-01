//! Straight through a building: whoever flies into one at full speed comes out of its other side, and leaves a burning hole on both.
//!
//! Buildings are solid for the game, and it stops the hero at the wall. The server has a map of how high everything is (`heights`): it
//! says where the other side is, and until there the hero is out of the world's hands and only goes on. What it looks like is in
//! `sprites`; nothing of the building itself is gone.
use crate::inside::{put, read, PLACE, SPEED};
use crate::{rush, sprites, things, ways};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

type Vector = [f32; 3];

/// So fast it has to be, in the game's units a second, and so much of that the wall takes in one moment.
pub const FAST: f32 = 4000.;
const TAKES: f32 = 0.55;
/// From here on a wall is damaged, though it holds.
pub const HARD: f32 = 1600.;
/// Milliseconds the server's answer is good for, and until it can happen again.
const GOOD: u64 = 900;
const AGAIN: u64 = 350;

struct Goes {
    from: Vector,
    to: Vector,
    /// The other side of it: there the wall breaks.
    out: Vector,
    speed: Vector,
    seconds: f32,
    time: f32,
    broke: bool,
}

struct State {
    /// What it hit, for the server: where, and how fast it was.
    hit: Option<(Vector, Vector)>,
    /// The same until the server answered, and when that was.
    waits: Option<(Vector, Vector, u64)>,
    goes: Option<Goes>,
    last: u64,
}

static STATE: Mutex<State> = Mutex::new(State { hit: None, waits: None, goes: None, last: 0 });
/// The number of the server's last answer.
static ANSWER: AtomicU64 = AtomicU64::new(0);

fn long(v: Vector) -> f32 {
    v.iter().map(|part| part * part).sum::<f32>().sqrt()
}

/// One moment of flying: how fast it was in the last one, and is now. Whether something it can't have wanted stopped it, of whoever
/// was faster than `least`.
pub fn stopped(before: Vector, now: Vector, least: f32) -> bool {
    let fast = long(before);
    let level = before[0].hypot(before[1]);
    fast > least && level > 0.55 * fast && (0..3).map(|n| before[n] * now[n]).sum::<f32>() / fast < (1. - TAKES) * fast
}

/// It flew into something.
pub fn hit(at: Vector, speed: Vector) {
    let now = crate::inside::now();
    if let Ok(mut state) = STATE.lock() {
        if state.goes.is_none() && (state.last == 0 || now > state.last + AGAIN) {
            state.last = now;
            (state.hit, state.waits) = (Some((at, speed)), Some((at, speed, now)));
            ways::log::say(&format!("flew into something at {at:?}, {:.0} m/s", long(speed) / 100.));
        }
    }
}

/// For the server, once: where, and how fast in meters a second.
pub fn told_of() -> Option<(Vector, Vector)> {
    STATE.lock().ok()?.hit.take().map(|(at, speed)| (at.map(|part| part / 100.), speed.map(|part| part / 100.)))
}

/// Whether the hero is on its way through something.
pub fn goes_on() -> bool {
    STATE.lock().is_ok_and(|state| state.goes.is_some())
}

/// The server's answer: its number, whether there was a wall, and if there is another side to it where that is, and where the hero
/// is out in the open again.
pub fn answer(number: u64, wall: bool, out: Option<(Vector, Vector)>) {
    if ANSWER.swap(number, Relaxed) == number {
        return;
    }
    let Ok(mut state) = STATE.lock() else { return };
    let Some((at, speed, when)) = state.waits.take() else { return };
    if !wall || crate::inside::now() > when + GOOD {
        return;
    }
    let fast = long(speed).max(1.);
    if fast < FAST {
        // It holds, and keeps a mark as large as that was fast.
        sprites::dents(at, speed.map(|part| -part / fast), 130. + 0.085 * fast);
        rush::crash(0.8 * fast / 100.);
        return;
    }
    sprites::breaks(at, speed.map(|part| -part / fast), (330. + 0.055 * fast).min(900.));
    rush::crash(fast / 100.);
    // For a check: every wall holds, and one can look at what is left on it.
    static HOLDS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("DCUO_SOLID").is_some());
    if let Some((out, to)) = out.filter(|_| !*HOLDS) {
        let (out, to) = (out.map(|part| part * 100.), to.map(|part| part * 100.));
        let way: Vector = std::array::from_fn(|n| to[n] - at[n]);
        let far = long(way).max(1.);
        ways::log::say(&format!("goes through to {to:?}, {:.0} m", far / 100.));
        state.goes = Some(Goes { from: at, to, out, speed: way.map(|part| part / far * fast), seconds: far / fast, time: 0., broke: false });
    }
}

/// Once a picture, on the game's own time, for the player's own hero.
pub unsafe fn tick(body: usize, seconds: f32) {
    let Ok(mut state) = STATE.lock() else { return };
    let Some(goes) = state.goes.as_mut() else { return };
    goes.time += seconds.max(0.);
    let share = (goes.time / goes.seconds).min(1.);
    let at: Vector = std::array::from_fn(|n| goes.from[n] + (goes.to[n] - goes.from[n]) * share);
    things::ghost(body, true);
    things::place_at(body, at);
    put(body, SPEED, goes.speed);
    let fast = long(goes.speed);
    if !goes.broke && long(std::array::from_fn(|n| at[n] - goes.from[n])) >= long(std::array::from_fn(|n| goes.out[n] - goes.from[n])) {
        // Out of the other side, with everything that was in the way.
        goes.broke = true;
        sprites::breaks(goes.out, goes.speed.map(|part| part / fast), 6.5 * 100.);
        rush::crash(fast / 100.);
    } else if !goes.broke {
        sprites::dust(at, goes.speed.map(|part| part * 0.35));
    }
    if share >= 1. {
        things::ghost(body, false);
        put(body, SPEED, goes.speed);
        ways::log::say(&format!("out again at {:?}", read::<Vector>(body, PLACE)));
        state.goes = None;
        state.last = crate::inside::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_wall_stops_that_suddenly() {
        assert!(stopped([7000., 0., 0.], [0., 0., 0.], FAST) && stopped([5000., 5000., -800.], [200., 900., 0.], FAST) && stopped([6000., 0., 0.], [-900., 0., 0.], FAST));
        // Braking, a turn, flying slowly, and a dive into the ground are something else.
        assert!(!stopped([7000., 0., 0.], [6400., 0., 0.], FAST) && !stopped([6000., 0., 0.], [5000., 3000., 0.], FAST) && !stopped([2500., 0., 0.], [0., 0., 0.], FAST) && !stopped([800., 0., -7000.], [0., 0., 0.], FAST));
    }

    #[test]
    fn it_goes_through_when_the_server_says_so() {
        hit([100., 200., 3000.], [7000., 0., 0.]);
        assert_eq!(told_of(), Some(([1., 2., 30.], [70., 0., 0.])));
        assert!(told_of().is_none());
        answer(3, true, Some(([31., 2., 30.], [36., 2., 30.])));
        let goes = STATE.lock().unwrap().goes.take().unwrap();
        assert!(goes.to == [3600., 200., 3000.] && (goes.seconds - 0.5).abs() < 0.001 && (goes.speed[0] - 7000.).abs() < 1.);
        // The same answer again is none, and one to nothing neither.
        answer(3, true, Some(([31., 2., 30.], [36., 2., 30.])));
        answer(4, true, Some(([31., 2., 30.], [36., 2., 30.])));
        assert!(!goes_on());
    }
}
