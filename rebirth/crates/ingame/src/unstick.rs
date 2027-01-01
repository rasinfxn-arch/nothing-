//! Nobody stays stuck. The cities have walls nobody sees, low things that hold whoever flies over the street, corners one doesn't get out
//! of, and holes one falls through for ever. Here it is seen that the hero wants to go on and doesn't; the server has the map of how
//! high everything is (`heights::past`), and says where it goes on. What stands on that map, a house or a tree, holds as before.
use crate::inside::{put, read, PHYSICS, PLACE, SPEED};
use crate::things;
use serde_json::{json, Value};
use std::sync::Mutex;

type Vector = [f32; 3];

/// Slower than that, in the game's units a second, one doesn't get on. And for so many seconds: one that flies, one on foot.
const HELD: f32 = 70.;
const PATIENCE: (f32, f32) = (0.3, 0.9);
/// Seconds until it is asked for again, and milliseconds an answer is good for.
const AGAIN: f32 = 1.;
const GOOD: u64 = 700;
/// So long it tries, in so many of the eight directions, without getting so far away: it is stuck, and goes back to where it was fine.
const TRIES: f32 = 3.5;
const SLOW: f32 = 250.;
const WAYS: u32 = 3;
const ROOM: f32 = 120.;
const BACK: f32 = 300.;
/// Falling that fast for that long: whether there still is a ground below.
const FALLS: (f32, f32) = (2500., 2.5);
/// So fast it is brought past something.
const GOES: f32 = 900.;

struct Goes {
    from: Vector,
    to: Vector,
    seconds: f32,
    time: f32,
    walks: bool,
}

#[derive(Default)]
struct State {
    before: Option<Vector>,
    held: f32,
    fell: f32,
    asked: f32,
    /// What the server is asked, until that is sent; when that was; and the number of its last answer.
    asks: Option<Value>,
    when: u64,
    answer: u64,
    to: Option<(Vector, bool)>,
    goes: Option<Goes>,
    /// Where it began to try, for how long, and in which directions.
    tries: Option<(Vector, f32, u8)>,
    /// Where it was fine, every second of them, and since when the last one is.
    fine: Vec<Vector>,
    since: f32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn apart(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt()
}

/// For the server, once.
pub fn asks() -> Option<Value> {
    STATE.lock().ok()?.as_mut()?.asks.take()
}

/// Its answer: the number of it, where the hero goes on, and whether it is brought there at once.
pub fn told(said: &Value) {
    let Ok((number, to, at_once)) = serde_json::from_value::<(u64, Option<Vector>, bool)>(said.clone()) else { return };
    let Ok(mut state) = STATE.lock() else { return };
    let Some(state) = state.as_mut() else { return };
    if std::mem::replace(&mut state.answer, number) != number && crate::inside::now() < state.when + GOOD {
        state.to = to.map(|to| (to.map(|part| part * 100.), at_once));
    }
}

impl State {
    /// One moment of wanting to go on (`to`, one long) and getting on so fast in all. True: it is held by something.
    fn is_held(&mut self, to: Option<Vector>, fast: f32, flies: bool, seconds: f32) -> bool {
        // Whoever presses down on the street is where it wants to be.
        let held = to.is_some_and(|to| to[0].hypot(to[1]) > 0.5) && fast < HELD;
        self.held = if held { self.held + seconds } else { 0. };
        self.asked = (self.asked - seconds).max(0.);
        self.held > if flies { PATIENCE.0 } else { PATIENCE.1 }
    }

    /// It tried that way at that place. True: it tried enough.
    fn is_stuck(&mut self, at: Vector, to: Option<Vector>, seconds: f32) -> bool {
        let Some((from, time, ways)) = self.tries.filter(|tries| apart(tries.0, at) < ROOM) else {
            self.tries = Some((at, 0., 0));
            return false;
        };
        let Some(to) = to else { return false };
        let way = (to[1].atan2(to[0]) / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.) as u8;
        let (time, ways) = (time + seconds, ways | 1 << way);
        self.tries = Some((from, time, ways));
        time > TRIES && ways.count_ones() >= WAYS
    }

    /// Where it was fine last, well away from there.
    fn back(&mut self, at: Vector) -> Option<Vector> {
        while let Some(last) = self.fine.pop() {
            if apart(last, at) > BACK {
                return Some(last);
            }
        }
        None
    }
}

/// Once a picture, on the game's own time, for the player's own hero. `busy`: something else moves it, or it isn't to move.
pub unsafe fn tick(body: usize, flies: bool, busy: bool, seconds: f32) {
    let Ok(mut guard) = STATE.lock() else { return };
    let state = guard.get_or_insert_with(State::default);
    if seconds < 0.002 {
        return;
    }
    let at: Vector = read(body, PLACE);
    if let Some(goes) = state.goes.as_mut() {
        goes.time += seconds;
        let share = (goes.time / goes.seconds).min(1.);
        let here: Vector = std::array::from_fn(|n| goes.from[n] + (goes.to[n] - goes.from[n]) * share);
        if goes.walks { things::floats(body, true) } else { things::ghost(body, true) }
        things::place_at(body, here);
        if share >= 1. || busy {
            if goes.walks { things::floats(body, false) } else { things::ghost(body, false) }
            let way: Vector = std::array::from_fn(|n| (goes.to[n] - goes.from[n]) / goes.seconds);
            put(body, SPEED, if goes.walks { [0f32; 3] } else { way });
            (state.goes, state.before, state.held, state.tries) = (None, None, 0., None);
        }
        return;
    }
    let before = state.before.replace(at);
    let fast = before.map_or(f32::MAX, |before| apart(before, at) / seconds);
    if busy || fast > 60_000. {
        (state.held, state.fell, state.to, state.tries) = (0., 0., None, None);
        return;
    }
    let to = things::wants_to(body, flies);
    let stands = read::<u8>(body, PHYSICS) == 1;
    // Where it gets on well it is fine.
    state.since += seconds;
    if state.since > 1. && (stands || flies) && (200. ..20_000.).contains(&fast) && state.fine.last().is_none_or(|last| apart(*last, at) > BACK) {
        state.since = 0.;
        state.fine.push(at);
        let much = state.fine.len().saturating_sub(12);
        state.fine.drain(..much);
    }
    let speed: Vector = read(body, SPEED);
    state.fell = if !flies && !stands && speed[2] < -FALLS.0 { state.fell + seconds } else { 0. };
    let (held, falls) = (state.is_held(to, fast, flies, seconds), state.fell > FALLS.1);
    // What players put there, and the walls of our own rooms, hold.
    if held && crate::scene::holds(at) {
        (state.held, state.to, state.tries) = (0., None, None);
        return;
    }
    if let Some((to, at_once)) = state.to.take() {
        if at_once {
            crate::graphics::note(&format!("unstick: fell out of the world at {at:.0?}: back to {to:.0?}"));
            put(body, SPEED, [0f32; 3]);
            things::place_at(body, to);
            state.fell = 0.;
        } else if held && !crate::scene::holds(to) {
            crate::graphics::note(&format!("unstick: something holds it at {at:.0?} that isn't on the map: past it, to {to:.0?}"));
            state.goes = Some(Goes { from: at, to, seconds: (apart(at, to) / GOES).max(0.12), time: 0., walks: !flies });
        }
        return;
    }
    if (held || falls) && state.asked <= 0. {
        (state.asked, state.when) = (AGAIN, crate::inside::now());
        state.asks = Some(json!({"do": "stuck", "at": at.map(|part| part / 100.), "way": to.unwrap_or_default(), "flies": flies, "falls": falls}));
    }
    if state.is_stuck(at, to.filter(|_| fast < SLOW), seconds) {
        state.tries = None;
        if let Some(back) = state.back(at) {
            crate::graphics::note(&format!("unstick: stuck at {at:.0?}: back to {back:.0?}"));
            things::place_at(body, back);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_gets_on_is_not_held() {
        let (mut state, ahead) = (State::default(), Some([1., 0., 0.]));
        assert!(!(0..30).any(|_| state.is_held(ahead, 400., true, 0.02)) && !(0..30).any(|_| state.is_held(None, 0., true, 0.02)) && !(0..30).any(|_| state.is_held(Some([0., 0.2, -0.98]), 0., true, 0.02)));
        assert!(!(0..14).any(|_| state.is_held(ahead, 5., true, 0.02)) && (0..4).any(|_| state.is_held(ahead, 5., true, 0.02)));
        // On foot one leans on a wall for longer.
        state.held = 0.;
        assert!(!(0..40).any(|_| state.is_held(ahead, 5., false, 0.02)) && (0..10).any(|_| state.is_held(ahead, 5., false, 0.02)));
    }

    #[test]
    fn it_is_stuck_once_it_tried_several_ways() {
        let mut state = State { fine: vec![[0., 900., 0.], [0., 100., 0.]], ..State::default() };
        let (here, ways) = ([0.; 3], [[1., 0., 0.], [0., 1., 0.], [-1., 0., 0.]]);
        // Against one wall for ever: no. In three directions: yes, and back to the last place that is far enough away.
        assert!(!(0..500).any(|_| state.is_stuck(here, Some(ways[0]), 0.02)));
        state.tries = None;
        assert!((0..600).any(|n| state.is_stuck(here, Some(ways[n / 70 % 3]), 0.02)));
        assert_eq!((state.back(here), state.back(here)), (Some([0., 900., 0.]), None));
        // Whoever moves away begins anew.
        state.tries = Some((here, 9., 255));
        assert!(!state.is_stuck([0., 500., 0.], Some(ways[0]), 0.02));
    }
}
