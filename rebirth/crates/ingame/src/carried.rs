//! A friend holds the hero: over its head, on its shoulder, by the collar (the server's `social` says where that is). The body is out of the
//! game's hands as on a chair, and goes along with the friend in every picture. The server says ten times a second where to; in between
//! it goes on as fast as the friend does.
use crate::inside::{self, now, put, PLACE, SPEED};
use crate::{things, toss, ways};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

/// So many milliseconds without a word and nobody holds it any more; and so long it goes on by itself in between.
const SILENT: u64 = 1500;
const GOES_ON_FOR: f32 = 0.3;
/// How fast it gets to where it belongs.
const PULLS: f32 = 16.;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Carried {
    to: [f32; 3],
    yaw: f32,
    speed: [f32; 3],
    heard: u64,
    /// Where it is now, and whose body that is. None: it has not begun.
    at: Option<([f32; 3], usize)>,
    waits: f32,
}

static NOW: Mutex<Option<Carried>> = Mutex::new(None);
static HELD: AtomicBool = AtomicBool::new(false);

/// `[who, how, where its feet belong, which way it looks, how fast that goes, the friend's name]`, in meters; or nothing.
pub fn told(said: &Value) {
    let Ok(mut carried) = NOW.lock() else { return };
    let three = |value: &Value| -> Option<[f32; 3]> { value.as_array()?.iter().filter_map(Value::as_f64).map(|part| part as f32 * 100.).collect::<Vec<_>>().try_into().ok() };
    let read = || Some((three(&said[2])?, said[3].as_f64()? as f32, three(&said[4])?));
    match read() {
        Some((to, yaw, speed)) => {
            let (at, waits) = carried.map_or((None, 0.), |carried| (carried.at, carried.waits));
            *carried = Some(Carried { to, yaw, speed, heard: now(), at, waits });
            HELD.store(true, Relaxed);
        }
        None => HELD.store(false, Relaxed),
    }
}

/// Nobody steers the hero.
pub fn goes_on() -> bool {
    HELD.load(Relaxed)
}

/// Whoever flies stops that first. From where the game reads its controller.
pub unsafe fn on_the_games_time() {
    if goes_on() && ways::flies() {
        inside::toggle_way();
    }
}

impl Carried {
    /// A picture later.
    fn next(&self, from: [f32; 3], seconds: f32, age: f32) -> [f32; 3] {
        let pull = 1. - (-PULLS * seconds).exp();
        std::array::from_fn(|n| {
            let (goes, to) = (from[n] + self.speed[n] * seconds, self.to[n] + self.speed[n] * age.min(GOES_ON_FOR));
            goes + (to - goes) * pull
        })
    }
}

/// Once a picture, on the game's own time, for the player's own hero.
pub unsafe fn tick(body: usize, seconds: f32) {
    let Ok(mut now_) = NOW.lock() else { return };
    let Some(carried) = now_.as_mut() else { return };
    let silent = now().saturating_sub(carried.heard);
    let other = carried.at.is_some_and(|at| at.1 != body);
    if !goes_on() || silent > SILENT || other {
        // Whoever is thrown is not on its feet yet: that has the body from here on.
        if carried.at.is_some() && !other && !toss::goes_on() {
            things::floats(body, false);
        }
        *now_ = None;
        HELD.store(false, Relaxed);
        return;
    }
    if carried.at.is_none() {
        carried.waits += seconds;
        if ways::flies() && carried.waits < 0.4 {
            return;
        }
    }
    let from = carried.at.map_or_else(|| inside::read(body, PLACE), |at| at.0);
    let at = carried.next(from, seconds.clamp(0., 0.1), silent as f32 / 1000.);
    carried.at = Some((at, body));
    // The game moves a hero more than once in a picture, and each time it would put it back on its feet.
    things::floats(body, true);
    put(body, SPEED, [0f32; 3]);
    things::place_at(body, at);
    things::turn_to(body, [0, (carried.yaw / std::f32::consts::PI * 32768.) as i32, 0]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_along_and_does_not_lag() {
        told(&serde_json::json!([1, 0, [10., 0., 2.], 0.5, [5., 0., 0.], "Friend"]));
        assert!(goes_on());
        let mut carried = NOW.lock().unwrap().take().unwrap();
        assert_eq!((carried.to, carried.speed), ([1000., 0., 200.], [500., 0., 0.]));
        // The friend runs on: after a while the hero is right where the friend has it, not behind.
        let (mut at, mut friend) = ([900., 0., 100.], 1000.);
        for _ in 0..120 {
            friend += 500. / 60.;
            carried.to[0] = friend;
            at = carried.next(at, 1. / 60., 0.);
        }
        assert!((at[0] - friend).abs() < 1. && (at[2] - 200.).abs() < 0.1, "{at:?} {friend}");
        told(&Value::Null);
        assert!(!goes_on());
    }
}
