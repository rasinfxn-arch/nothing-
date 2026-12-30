//! A boss throws the hero across the city (the server's `bosses`): it flies in a wide arc, with nobody steering it, comes down where
//! there is room, and falls to the ground there. The server is told where, for the boss to come after it.
//!
//! The game works out a hero's speed from what it is told to do, takes no other, and puts whoever touches the ground right back on
//! it. So the body is out of the game's hands on its way, as on a chair (`things`), and put a bit further in every picture. What is
//! in the way the server knows: it has a map of how high everything is (`heights`), and tells an arc that is free.
use crate::inside::{self, put, read, PHYSICS, PLACE, SPEED};
use crate::{rush, sprites, things, ways};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

/// So long the hero may take to get to the ground afterwards; and how far above it the arc ends, in the game's units.
const FALLS: f32 = 3.;
const ABOVE: f32 = 40.;

#[derive(Debug, Clone, Copy)]
struct Thrown {
    from: [f32; 3],
    to: [f32; 3],
    /// How much higher than straight on it goes in the middle, and in how many seconds it is there.
    up: f32,
    seconds: f32,
    began: bool,
    /// Whom it threw: after another map, or a way to somewhere else in the menu, there is a new body, and nothing throws that.
    body: usize,
    time: f32,
    /// It came down, then.
    hit: Option<f32>,
}

static NOW: Mutex<Option<Thrown>> = Mutex::new(None);
/// The number of the last throw, and whether one goes on.
static LAST: AtomicU64 = AtomicU64::new(0);
static GOES_ON: AtomicBool = AtomicBool::new(false);
/// Where the hero came down, for the server.
static DOWN: Mutex<Option<[f32; 3]>> = Mutex::new(None);

/// The server throws the hero: which throw it is, where to and how high, in meters, and how long it takes. It says so again and again.
pub fn told(number: u64, to: [f32; 3], up: f32, seconds: f32) {
    if LAST.swap(number, Relaxed) == number {
        return;
    }
    if let Ok(mut now) = NOW.lock() {
        let to = [to[0] * 100., to[1] * 100., to[2] * 100. + ABOVE];
        *now = Some(Thrown { from: [0.; 3], to, up: up * 100., seconds: seconds.clamp(0.5, 8.), began: false, body: 0, time: 0., hit: None });
        GOES_ON.store(true, Relaxed);
    }
}

/// Nobody steers it.
pub fn goes_on() -> bool {
    GOES_ON.load(Relaxed)
}

pub fn down() -> Option<[f32; 3]> {
    DOWN.lock().ok()?.take()
}

/// Whoever flies is thrown out of its flight first. From where the game reads its controller (`inside::toggle_way`).
pub unsafe fn on_the_games_time() {
    if goes_on() && ways::flies() {
        inside::toggle_way();
    }
}

impl Thrown {
    /// Where it is now.
    fn at(&self) -> [f32; 3] {
        let share = (self.time / self.seconds).min(1.);
        std::array::from_fn(|n| self.from[n] + (self.to[n] - self.from[n]) * share + if n == 2 { 4. * self.up * share * (1. - share) } else { 0. })
    }
}

/// Once a picture, on the game's own time, for the player's own hero.
pub unsafe fn tick(body: usize, seconds: f32) {
    if !goes_on() {
        return;
    }
    let Ok(mut now) = NOW.lock() else { return };
    let Some(thrown) = now.as_mut() else { return };
    if thrown.body != 0 && thrown.body != body {
        *now = None;
        GOES_ON.store(false, Relaxed);
        return;
    }
    thrown.body = body;
    thrown.time += seconds.max(0.);
    if !thrown.began {
        // Still flying by itself: that ends in a moment.
        if ways::flies() && thrown.time < 0.4 {
            return;
        }
        (thrown.began, thrown.time, thrown.from) = (true, 0., read(body, PLACE));
        ways::log::say(&format!("thrown from {:?} to {:?}, {} up, {} s", thrown.from, thrown.to, thrown.up, thrown.seconds));
    }
    match thrown.hit {
        None => {
            // The game moves a hero more than once in a picture, and each time it would put it back on its feet.
            things::floats(body, true);
            put(body, SPEED, [0f32; 3]);
            things::place_at(body, thrown.at());
            if thrown.time >= thrown.seconds {
                thrown.hit = Some(thrown.time);
                things::floats(body, false);
                let far = (thrown.to[0] - thrown.from[0]).hypot(thrown.to[1] - thrown.from[1]) / 100.;
                ways::log::say(&format!("down after {far} m at {:?}", read::<[f32; 3]>(body, PLACE)));
                rush::crash(40. + far / 6.);
                sprites::hits(thrown.to, (5. + far / 28.) * 100.);
            }
        }
        Some(when) => {
            if read::<u8>(body, PHYSICS) == 1 || thrown.time - when > FALLS {
                if let Ok(mut down) = DOWN.lock() {
                    *down = Some(read(body, PLACE));
                }
                *now = None;
                GOES_ON.store(false, Relaxed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_over_the_roofs_and_ends_where_it_should() {
        told(7, [100., 200., 3.], 50., 4.);
        assert!(goes_on());
        let mut thrown = NOW.lock().unwrap().take().unwrap();
        GOES_ON.store(false, Relaxed);
        assert_eq!((thrown.at(), thrown.to), ([0.; 3], [10000., 20000., 300. + ABOVE]));
        thrown.time = 2.;
        assert_eq!(thrown.at(), [5000., 10000., 5000. + (300. + ABOVE) / 2.]);
        thrown.time = 9.;
        assert_eq!(thrown.at(), thrown.to);
        // The same throw told again is none.
        told(7, [0.; 3], 1., 1.);
        assert!(!goes_on() && NOW.lock().unwrap().is_none());
    }
}
