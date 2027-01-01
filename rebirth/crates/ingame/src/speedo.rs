//! The speedometer: how fast the hero really goes, in miles per hour.
//!
//! It is measured from where the hero is, not from a speed setting, so running, flying, falling, boosts and
//! knockbacks all count, up and down included. 100 of the game's units are one metre (inside.rs divides by the
//! same 100 before it compares with the server's metres).
//!
//! `menu.rs` calls `update` on every picture and `paint` whether the F9 menu is open or not. Without a hero
//! (loading, character screen) the location is `None` and the gauge fades out.
//! Any other feature can read `speedo::current_mph()` from any thread.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};

use egui::{Align2, Color32, Context, FontId, Id, LayerId, Order, Pos2, Shape, Stroke, Vec2};

/// The game's units in one metre.
pub const UNITS_PER_METRE: f32 = 100.0;
/// Miles per hour in one metre per second.
pub const MPH_PER_MPS: f32 = 2.236_936_3;

/// The speed is the way gone over this long, in seconds. Shorter is quicker to answer, longer is calmer.
const WINDOW: f64 = 0.25;
/// Faster than this between two pictures (metres per second), and that for so many metres, is a teleport or a new map, not movement.
const TELEPORT: f32 = 700.0;
const TELEPORTS: f32 = 60.0;
/// No picture for this long (seconds): start measuring anew.
const GAP: f64 = 0.5;

// How it looks. Sizes are in egui points.
const RADIUS: f32 = 38.0;
/// From the bottom right corner of the screen to the edge of the gauge.
const MARGIN: Vec2 = Vec2::new(28.0, 28.0);
/// The ring is full at this speed. The number goes on.
const FULL: f32 = 250.0;
const COOL: Color32 = Color32::from_rgb(64, 196, 255);
const HOT: Color32 = Color32::from_rgb(255, 122, 69);

static CURRENT: AtomicU32 = AtomicU32::new(0);

/// How fast the hero goes right now, in miles per hour. 0 without a hero.
#[allow(dead_code)] // For features to come.
pub fn current_mph() -> f32 {
    f32::from_bits(CURRENT.load(Ordering::Relaxed))
}

/// The game's units per second as miles per hour.
pub fn units_to_mph(units_per_second: f32) -> f32 {
    units_per_second / UNITS_PER_METRE * MPH_PER_MPS
}

#[derive(Default)]
pub struct Speedo {
    /// When and where.
    seen: VecDeque<(f64, [f32; 3])>,
    mph: f32,
    /// What the gauge shows: follows `mph` softly.
    shown: f32,
    visible: f32,
    here: bool,
}

impl Speedo {
    /// Where the hero is (game units), and the time in seconds from any clock that only goes forward.
    pub fn update(&mut self, location: Option<[f32; 3]>, now: f64) {
        let Some(at) = location.filter(|at| at.iter().all(|v| v.is_finite())) else {
            self.seen.clear();
            self.here = false;
            self.set(0.0);
            return;
        };
        self.here = true;
        if let Some(&(time, from)) = self.seen.back() {
            let passed = now - time;
            if passed == 0.0 {
                return;
            }
            let way = (0..3).map(|n| (at[n] as f64 - from[n] as f64).powi(2)).sum::<f64>().sqrt();
            if !(0.0..=GAP).contains(&passed) {
                self.seen.clear();
                self.set(0.0);
            } else if way / passed > (TELEPORT * UNITS_PER_METRE) as f64 && way > (TELEPORTS * UNITS_PER_METRE) as f64 {
                // Keep the last speed for this one picture and measure on from the new place.
                self.seen.clear();
            } else {
                self.seen.push_back((now, at));
            }
        }
        if self.seen.is_empty() {
            self.seen.push_back((now, at));
            return;
        }
        // Keep one from before the window, so that it is always covered whole.
        while self.seen.len() > 2 && now - self.seen[1].0 >= WINDOW {
            self.seen.pop_front();
        }
        let took = now - self.seen[0].0;
        // Too little to go by at first: a tenth of a second is enough.
        if took >= 0.1 {
            // Straight from there to here: forth and back between two pictures is no speed.
            let from = self.seen[0].1;
            let way = (0..3).map(|n| (at[n] as f64 - from[n] as f64).powi(2)).sum::<f64>().sqrt();
            self.set(units_to_mph((way / took) as f32));
        }
    }

    /// The hero runs on the spot, in the Speed Force: as fast as it came in.
    pub fn stays(&mut self) {
        self.seen.clear();
        self.here = true;
    }

    /// The measured speed, in miles per hour.
    #[cfg(test)]
    pub fn mph(&self) -> f32 {
        self.mph
    }

    /// Whether there is anything to draw: also for a moment after the hero is gone, while it fades.
    pub fn shows(&self) -> bool {
        self.here || self.visible >= 0.01
    }

    fn set(&mut self, mph: f32) {
        self.mph = mph;
        CURRENT.store(mph.to_bits(), Ordering::Relaxed);
    }

    /// Draws it in the bottom right corner, under every window. Takes no clicks.
    pub fn paint(&mut self, ctx: &Context) {
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        let soft = |from: f32, to: f32, seconds: f32| from + (to - from) * (1.0 - (-dt / seconds).exp());
        self.shown = soft(self.shown, self.mph, 0.07);
        if (self.shown - self.mph).abs() < 0.3 {
            self.shown = self.mph;
        }
        self.visible = soft(self.visible, if self.here { 1.0 } else { 0.0 }, 0.15);
        if self.visible < 0.01 {
            return;
        }
        let painter = ctx.layer_painter(LayerId::new(Order::Background, Id::unique("speedo")));
        let centre = ctx.content_rect().right_bottom() - MARGIN - Vec2::splat(RADIUS);
        // Standing still it steps back a little.
        let awake = (self.shown / 5.0).clamp(0.0, 1.0);
        let tint = |c: Color32, a: f32| c.gamma_multiply(a * self.visible * (0.6 + 0.4 * awake));

        painter.circle_filled(centre, RADIUS, tint(Color32::from_rgb(8, 12, 20), 0.62));

        // The ring opens at the bottom: 270 degrees, clockwise from bottom left.
        let ring = RADIUS - 5.0;
        let point = |share: f32| -> Pos2 {
            let turn = (135.0 + 270.0 * share).to_radians();
            centre + ring * Vec2::new(turn.cos(), turn.sin())
        };
        let arc = |to: f32| -> Vec<Pos2> {
            let steps = (64.0 * to).ceil().max(1.0) as usize;
            (0..=steps).map(|n| point(to * n as f32 / steps as f32)).collect()
        };
        painter.add(Shape::line(arc(1.0), Stroke::new(3.0, tint(Color32::WHITE, 0.14))));

        // The square root gives walking and running room on the ring too.
        let share = (self.shown / FULL).clamp(0.0, 1.0).sqrt();
        if share > 0.02 {
            let colour = COOL.lerp_to_gamma(HOT, ((share - 0.45) / 0.55).clamp(0.0, 1.0));
            painter.add(Shape::line(arc(share), Stroke::new(8.0, tint(colour, 0.16))));
            painter.add(Shape::line(arc(share), Stroke::new(3.0, tint(colour, 1.0))));
            painter.circle_filled(point(share), 2.8, tint(Color32::WHITE, 0.95));
        }

        let number = format!("{:.0}", self.shown);
        let size = if number.len() > 3 { 20.0 } else { 25.0 };
        painter.text(centre - Vec2::new(0.0, 2.0), Align2::CENTER_CENTER, number, FontId::proportional(size), tint(Color32::WHITE, 1.0));
        painter.text(centre + Vec2::new(0.0, 17.0), Align2::CENTER_CENTER, "MPH", FontId::proportional(9.0), tint(Color32::from_rgb(170, 190, 210), 1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goes at `speed` units per second for two seconds at this many pictures a second.
    fn went(speed: f32, rate: f64, way: [f32; 3]) -> f32 {
        let mut s = Speedo::default();
        for n in 0..(rate * 2.0) as usize {
            let t = n as f64 / rate;
            s.update(Some([0, 1, 2].map(|k| 5000.0 + way[k] * speed * t as f32)), t);
        }
        s.mph()
    }

    #[test]
    fn known_speeds_are_right() {
        // 100 units are a metre, so 44.704 units a second are 1 mph.
        for (speed, mph) in [(44.704, 1.0), (700.0, 15.66), (1690.0, 37.80), (3375.0, 75.50), (17000.0, 380.28)] {
            for rate in [20.0, 30.0, 60.0, 144.0, 240.0] {
                let got = went(speed, rate, [0.6, 0.0, 0.8]);
                assert!((got - mph).abs() < 0.01 * mph + 0.05, "{speed} at {rate}: {got}, not {mph}");
            }
        }
    }

    #[test]
    fn up_and_down_count() {
        assert!((went(1690.0, 60.0, [0.0, 0.0, -1.0]) - 37.8).abs() < 0.1);
    }

    #[test]
    fn uneven_pictures_do_not_matter() {
        let (mut s, mut t) = (Speedo::default(), 0.0);
        for n in 0..300 {
            t += [0.004, 0.03, 0.011, 0.06][n % 4];
            s.update(Some([1690.0 * t as f32, 0.0, 0.0]), t);
            if t > 0.2 {
                assert!((s.mph() - 37.8).abs() < 0.2, "{} at {t}", s.mph());
            }
        }
    }

    #[test]
    fn stops_when_the_hero_stops() {
        let mut s = Speedo::default();
        for n in 0..60 {
            s.update(Some([n as f32 * 28.0, 0.0, 0.0]), n as f64 / 60.0);
        }
        assert!(s.mph() > 30.0);
        for n in 60..80 {
            s.update(Some([59.0 * 28.0, 0.0, 0.0]), n as f64 / 60.0);
        }
        assert_eq!(s.mph(), 0.0);
    }

    #[test]
    fn a_teleport_is_not_speed() {
        let mut s = Speedo::default();
        for n in 0..120 {
            let jump = if n >= 60 { 400_000.0 } else { 0.0 };
            s.update(Some([jump + n as f32 * 10.0, 0.0, 0.0]), n as f64 / 60.0);
            assert!(s.mph() < 14.0, "{}", s.mph());
        }
        assert!((s.mph() - 13.42).abs() < 0.1);
    }

    #[test]
    fn nobody_there_is_zero() {
        let mut s = Speedo::default();
        s.update(Some([0.0; 3]), 0.0);
        s.update(Some([100.0, 0.0, 0.0]), 0.2);
        assert!(s.mph() > 0.0);
        s.update(None, 0.3);
        assert_eq!(s.mph(), 0.0);
    }
}
