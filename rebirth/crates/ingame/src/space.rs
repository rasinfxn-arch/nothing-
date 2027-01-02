//! Over the city, up and up, and out into space: the sky goes dark, the stars come out, and the Earth lies below (`ps_space` in
//! `shaders/effects.hlsl`). The pictures are DCUO's own (`tools/space.py`); without them there are only stars made of numbers.
//!
//! The maps have domes over them that nobody sees: whoever flies gets through (`things`). Where the game's own world ends, which is a
//! bit over five kilometers up, it goes no further. Whoever falls out of a map beside or below it is put back where it stood last.
use crate::inside::{self, put, read, PLACE, SPEED};
use crate::{things, ways};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// Heights in meters: from there on nothing holds the hero; where the sky begins to go dark, and where all of it is space; the end.
const FREE: f32 = 640.;
const DARKENS: f32 = 1100.;
const DARK: f32 = 3200.;
const END: f32 = 5000.;

/// What the shader gets.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shown {
    /// How much of it is space, 0 to 1.
    pub much: f32,
    /// How far the Earth reaches around from straight below, in degrees: from there to the horizon it is 90.
    pub earth: f32,
    pub time: f32,
}

static CITY: AtomicBool = AtomicBool::new(false);
static GHOST: AtomicBool = AtomicBool::new(false);
/// Where the hero stood last.
static STOOD: Mutex<Option<[f32; 3]>> = Mutex::new(None);
/// So many meters below that it has fallen out of the map.
const LOST: f32 = 420.;
/// A ceiling nobody sees: so high over the ground there is none one could see; and for how long it is no hindrance then.
const CEILING: f32 = 90.;
const THROUGH: u64 = 1500;
/// How far above it the hero goes on, in the game's units.
const LIFTS: f32 = 700.;
static TIME: AtomicU32 = AtomicU32::new(0);

/// How high the ground is from which one goes up: the cities' is where the game counts from.
fn ground() -> f32 {
    if CITY.load(Relaxed) { 0. } else { STOOD.lock().ok().and_then(|stood| *stood).map_or(0., |at| at[2] / 100.) }
}

/// Which map the hero is on.
pub fn on(map: &str) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    if let Ok(mut last) = LAST.lock() {
        if *last != map {
            *last = map.to_owned();
            if let Ok(mut stood) = STOOD.lock() {
                *stood = None;
            }
        }
    }
    let map = map.to_uppercase();
    CITY.store(map.starts_with("METROPOLIS") || map.starts_with("GOTHAM"), Relaxed);
}

fn at(height: f32) -> Option<Shown> {
    let share = ((height - DARKENS) / (DARK - DARKENS)).clamp(0., 1.);
    let further = ((height - DARKENS) / (END - DARKENS)).clamp(0., 1.);
    (share > 0.).then(|| Shown { much: share * share * (3. - 2. * share), earth: 88.5 - 34. * further.powf(0.8), time: 0. })
}

pub fn shown() -> Option<Shown> {
    // For the test program: how many meters up.
    static TEST: std::sync::LazyLock<Option<f32>> = std::sync::LazyLock::new(|| std::env::var("DCUO_HIGH").ok()?.parse().ok());
    let height = TEST.or_else(|| Some(inside::place()?[2] / 100. - ground()).filter(|_| CITY.load(Relaxed) || things::has_sky()))?;
    at(height).map(|shown| Shown { time: f32::from_bits(TIME.load(Relaxed)), ..shown })
}

/// Called once a picture.
pub fn tick(seconds: f32) {
    TIME.store(((f32::from_bits(TIME.load(Relaxed)) + seconds) % 7200.).to_bits(), Relaxed);
}

/// Whether something above stopped it: `before` and `now`, how fast it was a moment ago and is.
fn capped(before: [f32; 3], now: [f32; 3]) -> bool {
    before[2] > 700. && now[2].abs() < 1. && (now[0] - before[0]).hypot(now[1] - before[1]) < 0.4 * before[0].hypot(before[1]) + 120.
}

/// Whether it is so high up that it goes no further.
pub fn is_the_end(height: f32) -> bool {
    height > (END - 10.) * 100.
}

/// Once a picture, on the game's own time, for the player's own hero.
pub unsafe fn flies(body: usize, flies: bool) {
    let place: [f32; 3] = read(body, PLACE);
    if crate::solid::in_room() {
        // A room over the city is no place in the sky, and who leaves it hasn't fallen out of the world.
        if let Ok(mut stood) = STOOD.lock() {
            *stood = None;
        }
        if GHOST.swap(false, Relaxed) {
            things::ghost(body, false);
        }
        return;
    }
    if let Ok(mut stood) = STOOD.lock() {
        match read::<u8>(body, inside::PHYSICS) {
            1 => *stood = Some(place),
            2 => {
                if let Some(at) = stood.filter(|at| place[2] < at[2] - LOST * 100.) {
                    ways::log::say(&format!("fell out of the world at {place:?}, back to {at:?}"));
                    things::place_at(body, [at[0], at[1], at[2] + 40.]);
                    put(body, SPEED, [0f32; 3]);
                    return;
                }
            }
            _ => {}
        }
    }
    if flies && place[2] > END * 100. {
        let speed: [f32; 3] = read(body, SPEED);
        put(body, SPEED, [speed[0], speed[1], speed[2].min(0.)]);
    }
    // Going up, and all of that is gone in a moment, while the rest goes on: something flat is in the way, high up in the air.
    static BEFORE: Mutex<([f32; 3], u64)> = Mutex::new(([0.; 3], 0));
    let mut through = false;
    if let Ok(mut before) = BEFORE.lock() {
        let speed: [f32; 3] = read(body, SPEED);
        if flies && (CITY.load(Relaxed) || things::has_sky()) && place[2] / 100. - ground() > CEILING && capped(before.0, speed) {
            before.1 = inside::now() + THROUGH;
            ways::log::say(&format!("a ceiling at {place:?}: through it"));
            // It is no wall, but a height up to which DCUO lets one fly; who is above it is free.
            things::place_at(body, [place[0], place[1], place[2] + LIFTS]);
            put(body, SPEED, before.0);
        } else {
            before.0 = speed;
        }
        through = flies && inside::now() < before.1;
    }
    let free = flies && (through || CITY.load(Relaxed) && place[2] > FREE * 100.);
    if free {
        things::ghost(body, true);
        GHOST.store(true, Relaxed);
    } else if GHOST.swap(false, Relaxed) {
        things::ghost(body, false);
    }
}

/// The two pictures, if they are there: what is around, and what is below.
pub fn files() -> Option<&'static Vec<Vec<u8>>> {
    static FILES: OnceLock<Option<Vec<Vec<u8>>>> = OnceLock::new();
    FILES.get_or_init(|| {
        let content = std::env::var_os("DCUO_CONTENT").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("APPDATA")?).join("dcuo-rebirth").join("content")))?;
        ["SPACE", "EARTH"].iter().map(|name| std::fs::read(content.join("VFX").join(format!("{name}.DDS"))).ok().filter(|file| file.len() > 128 && file.starts_with(b"DDS ") && &file[84..88] == b"DXT5")).collect()
    }).as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ceiling_takes_only_what_goes_up() {
        // As the game had it under the dome of Metropolis.
        assert!(capped([161., -173., 2693.], [200., -216., 0.]) && capped([0., 0., 6400.], [0., 0., 0.]));
        // Braking, flying level, and turning down are none.
        assert!(!capped([161., -173., 2693.], [150., -160., 2100.]) && !capped([5000., 0., 100.], [5000., 0., 0.]) && !capped([0., 0., 2700.], [900., 400., -500.]));
    }

    #[test]
    fn the_higher_the_darker_and_the_smaller_the_earth() {
        assert!(at(0.).is_none() && at(DARKENS).is_none());
        let some: Vec<Shown> = (12..=50).map(|n| at(n as f32 * 100.).unwrap()).collect();
        assert!(some.windows(2).all(|two| two[0].much <= two[1].much && two[0].earth > two[1].earth));
        assert!(some[0].much < 0.02 && some[0].earth > 83. && some[38].much == 1. && (53. ..56.).contains(&some[38].earth), "{:?} {:?}", some[0], some[38]);
        // Every other map is counted from its own ground.
        on("HIDEOUTS/MHDT0120/MHDT0120");
        assert!(!CITY.load(Relaxed));
        on("Gotham/MGOT101/MGOT101");
        assert!(CITY.load(Relaxed));
    }
}
