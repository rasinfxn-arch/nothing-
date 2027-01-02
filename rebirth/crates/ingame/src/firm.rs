//! The ground holds whoever comes down on it fast. In one picture a hero at full speed gets further than a street is thick, and the game then finds
//! it below. So the way it went since the last picture is looked at once more (`walls::cast`, which knows our land too).
//!
//! And where the city was not there yet when it came down, or it got through in another way, it is below everything: nothing is under it anymore,
//! and it is lower than the last ground it was over (`Floor`). Then it goes back to that.
use crate::inside::{self, read, PLACE, SPEED};
use crate::{things, walls, ways};
use std::sync::Mutex;

type Vector = [f32; 3];

/// Slower than that the game does it well itself.
const FAST: f32 = 1200.;
/// The middle of a body, over its feet: with that below it, it is through.
const MIDDLE: f32 = 90.;
/// What looks up at least that much is ground.
const GROUND: f32 = 0.5;
/// Ground is looked for so far down, every so many seconds, and after so many without any it is below everything.
const DEEP: f32 = 60_000.;
const ASKS: f32 = 0.1;
const LOST: f32 = 0.35;

/// The last ground the hero was over.
struct Floor {
    body: usize,
    on: Vector,
    next: f32,
    gone: f32,
}

impl Floor {
    /// `ground`: what is under it, asked for when it is time. Gives back where to put it, if it is below everything.
    fn sees(&mut self, at: Vector, seconds: f32, ground: impl FnOnce() -> Option<f32>) -> Option<Vector> {
        self.next -= seconds;
        if self.next > 0. {
            return None;
        }
        self.next = ASKS;
        if let Some(high) = ground() {
            (self.on, self.gone) = ([at[0], at[1], high], 0.);
            return None;
        }
        self.gone = if at[2] < self.on[2] - 120. { self.gone + ASKS } else { 0. };
        (self.gone > LOST).then(|| {
            self.gone = 0.;
            [self.on[0], self.on[1], self.on[2] + 2.]
        })
    }
}

fn long(v: Vector) -> f32 {
    v.iter().map(|part| part * part).sum::<f32>().sqrt()
}

/// Whether somebody can have flown from there to there in that time, or was put there.
fn flew(from: Vector, to: Vector, fast: f32, seconds: f32) -> bool {
    long(std::array::from_fn(|n| to[n] - from[n])) < 400. + fast * seconds.max(0.02) * 3.
}

/// Once a picture, on the game's own time. `free`: nothing else moves the hero now.
pub unsafe fn tick(body: usize, seconds: f32, free: bool) {
    static BEFORE: Mutex<Option<(usize, Vector, f32)>> = Mutex::new(None);
    static FLOOR: Mutex<Option<Floor>> = Mutex::new(None);
    let Ok(mut before) = BEFORE.lock() else { return };
    let (at, speed): (Vector, Vector) = (read(body, PLACE), read(body, SPEED));
    let was = before.replace((body, at, long(speed)));
    let Some((_, from, fast)) = was.filter(|was| free && was.0 == body) else {
        if let Ok(mut floor) = FLOOR.lock() {
            *floor = None;
        }
        return;
    };
    let fast = fast.max(long(speed));
    if let Ok(mut last) = FLOOR.lock() {
        // Who was put somewhere else didn't fall there.
        if last.as_ref().is_none_or(|last| last.body != body) || !flew(from, at, fast, seconds) {
            *last = walls::under(at, DEEP).map(|high| Floor { body, on: [at[0], at[1], high], next: ASKS, gone: 0. });
        } else if let Some(to) = last.as_mut().and_then(|last| last.sees(at, seconds, || walls::under(at, DEEP))) {
            ways::log::say(&format!("it was below everything at {at:.0?}, back to {to:.0?}"));
            things::place_at(body, to);
            inside::put(body, SPEED, [0f32; 3]);
            *before = Some((body, to, 0.));
            return;
        }
    }
    if fast < FAST || at[2] >= from[2] || !flew(from, at, fast, seconds) {
        return;
    }
    let middle = |at: Vector| [at[0], at[1], at[2] + MIDDLE];
    let Some(hit) = walls::cast(middle(from), middle(at), 0.).filter(|hit| hit.way[2] > GROUND) else { return };
    let to = [hit.at[0], hit.at[1], hit.at[2] + 2.];
    ways::log::say(&format!("the ground held it at {to:.0?}, {:.0} m/s, it was {:.1} m below", fast / 100., (to[2] - at[2]) / 100.));
    things::place_at(body, to);
    inside::put(body, SPEED, [speed[0], speed[1], speed[2].max(0.)]);
    *before = Some((body, to, 0.));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_everything_it_comes_back_to_the_last_ground() {
        let mut floor = Floor { body: 1, on: [0., 0., 50.], next: 0., gone: 0. };
        // Over the street, through it, and on down.
        assert_eq!(floor.sees([900., 0., 300.], 0.2, || Some(55.)), None);
        let back: Vec<Vector> = (0..30).filter_map(|n| floor.sees([1000., 0., -500. - 100. * n as f32], 0.05, || None)).collect();
        assert_eq!(back[0], [900., 0., 57.]);
        // Past the end of the map, but higher than that, and in a cellar.
        let mut floor = Floor { body: 1, on: [0., 0., 50.], next: 0., gone: 0. };
        assert!((0..60).all(|_| floor.sees([1000., 0., 400.], 0.05, || None).is_none()) && (0..60).all(|_| floor.sees([0., 0., -900.], 0.05, || Some(-905.)).is_none()));
    }

    #[test]
    fn who_is_taken_somewhere_did_not_fly_there() {
        assert!(flew([0.; 3], [0., 0., -900.], 20_000., 0.05) && !flew([0.; 3], [0., 0., -60_000.], 20_000., 0.05) && !flew([0.; 3], [0., 0., -900.], 1500., 0.016));
    }
}
