//! What speed feels like: the world smears as it moves past, air streaks by, the picture shakes and gets wider, and gives a
//! kick when the hero suddenly gets faster. The server says how fast the hero really is (`told`, about ten times a second); `ps_rush` in
//! `shaders/effects.hlsl` draws it. Only while flying, skimming, running fast or gliding, never on foot.
use std::sync::Mutex;
use std::time::Instant;

/// Meters a second at which it begins, and at which it is all there.
const SLOW: f32 = 11.;
const FAST: f32 = 46.;
/// From there on there is still more of it, up to this.
const FASTEST: f32 = 120.;
const MORE: f32 = 0.6;
/// Getting so much faster within a quarter of a second is a boost.
const BOOST: f32 = 11.;
const RING: f32 = 0.7;

/// What the shader gets.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Shown {
    /// 0 to 1.6, more with "Strong", and how much of the kick of a boost is left.
    pub level: f32,
    pub ring: f32,
    /// How far the streaks have come.
    pub way: f32,
    /// The picture's shake: sideways, up, and turned.
    pub shake: [f32; 3],
}

struct Rush {
    /// What the server said last, and when.
    said: (f32, bool),
    heard: Option<Instant>,
    before: f32,
    level: f32,
    ring: f32,
    rough: f32,
    way: f32,
    time: f32,
}

static NOW: Mutex<Rush> = Mutex::new(Rush::NEW);

fn soft(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Rush {
    const NEW: Rush = Rush { said: (0., false), heard: None, before: 0., level: 0., ring: 0., rough: 0., way: 0., time: 0. };

    /// One picture further.
    fn step(&mut self, speed: f32, seconds: f32) {
        let wanted = soft((speed - SLOW) / (FAST - SLOW)) + MORE * soft((speed - FAST) / (FASTEST - FAST));
        // Up at once, down more slowly.
        let pace = if wanted > self.level { 7. } else { 3.2 };
        self.level += (wanted - self.level) * (1. - (-pace * seconds).exp());
        self.before += (speed - self.before) * (1. - (-4. * seconds).exp());
        if speed - self.before > BOOST && self.ring < 0.25 {
            (self.ring, self.rough, self.before) = (1., 1., speed);
        }
        self.ring = (self.ring - seconds / RING).max(0.);
        self.rough *= (-3.4 * seconds).exp();
        // Never back to 0 while it can be seen: the streaks would jump.
        self.way = (self.way + seconds * (0.5 + 1.5 * self.level)) % 1000.;
        self.time = (self.time + seconds) % 1000.;
    }

    fn shown(&self, strength: f32) -> Option<Shown> {
        let quakes = crate::doom::shakes();
        if self.level < 0.01 && self.ring <= 0. && self.rough < 0.03 && quakes <= 0. || strength <= 0. {
            return None;
        }
        let noise = |seed: f32| [(19.7, 1.7, 0.45), (37.3, 2.9, 0.33), (61.9, 4.3, 0.22)].iter().map(|(f, g, h)| (self.time * f + seed * g).sin() * h).sum::<f32>();
        // Short and hard as air is, over a slow sway.
        let much = strength * (0.0026 * self.level * self.level + 0.009 * self.rough + 0.0085 * quakes);
        let sway = |speed: f32, seed: f32| (self.time * speed + seed).sin() * 0.0022 * strength * self.level;
        Some(Shown { level: self.level * strength, ring: self.ring * self.ring * strength.min(1.), way: self.way, shake: [noise(1.) * much + sway(1.9, 0.), noise(2.) * much + sway(2.7, 1.), noise(3.) * much * 1.5 + sway(1.3, 2.) * 2.] })
    }
}

/// How fast the hero is, and whether it is in its own way of moving.
pub fn told(speed: f32, moving: bool) {
    if let Ok(mut now) = NOW.lock() {
        (now.said, now.heard) = ((speed, moving), Some(Instant::now()));
    }
}

/// The hero itself hit the ground, so many meters a second fast.
pub fn crash(speed: f32) {
    if let Ok(mut now) = NOW.lock() {
        now.rough = (speed / 16.).clamp(2., 6.);
        now.ring = 1.;
    }
}

/// Something heavy hit the ground nearby.
pub fn thud() {
    if let Ok(mut now) = NOW.lock() {
        now.rough = 2.2;
    }
    crate::doom::flash();
}

/// Called once a picture.
pub fn tick(seconds: f32) {
    if let Ok(mut now) = NOW.lock() {
        // Nothing heard for a while: another map loads, or the server is gone.
        let fresh = now.heard.is_some_and(|heard| heard.elapsed().as_secs_f32() < 0.8);
        let speed = if fresh && now.said.1 { now.said.0 } else { 0. };
        now.step(speed, seconds);
    }
}

pub fn shown(strength: f32) -> Option<Shown> {
    // For the test program: "level,ring,way".
    static TEST: std::sync::LazyLock<Option<Shown>> = std::sync::LazyLock::new(|| {
        let said = std::env::var("DCUO_RUSH").ok()?;
        let mut three = said.split(',').filter_map(|word| word.parse().ok());
        Some(Shown { level: three.next()?, ring: three.next()?, way: three.next()?, shake: [0.002, -0.001, 0.004] })
    });
    if TEST.is_some() {
        return *TEST;
    }
    NOW.lock().ok()?.shown(strength)
}

/// How fast it looks and sounds, 0 to 1.
pub fn level() -> f32 {
    NOW.lock().map_or(0., |now| now.level.min(1.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_shows_and_a_boost_makes_one_ring() {
        let mut rush = Rush::NEW;
        let mut run = |speed: f32, seconds: f32| {
            let mut rings = 0;
            for _ in 0..(seconds * 60.) as u32 {
                let before = rush.ring;
                rush.step(speed, 1. / 60.);
                rings += u32::from(rush.ring > before);
            }
            (rings, rush.level, rush.shown(1.))
        };
        // Walking and running on foot show nothing.
        assert_eq!(run(7.5, 2.), (0, 0., None));
        // Off with a ring, once; then steady.
        let (rings, level, shown) = run(34., 3.);
        assert!(rings == 1 && level > 0.6 && shown.unwrap().ring == 0., "{rings} {level}");
        assert_eq!(run(35., 2.).0, 0);
        // A boost on top of it: one more.
        let (rings, level, shown) = run(70., 3.);
        assert!(rings == 1 && level > 0.99 && shown.unwrap().shake.iter().all(|some| some.abs() < 0.02), "{rings} {level}");
        // Stopping takes it away.
        assert_eq!((run(0., 3.).0, run(0., 1.).2), (0, None));
    }
}
