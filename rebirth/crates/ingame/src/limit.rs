//! Breaking the limit of super speed, as numbers only: how far past it the hero is while the key is held, how fast that makes it,
//! and when the way into the Speed Force opens. `force` does the rest.

/// The fastest there is, in miles per hour, and in the game's units a second (100 are a metre).
pub const LIMIT_MPH: f32 = 400.;
pub const LIMIT: f32 = LIMIT_MPH * 44.704;
/// Past the limit by so much the way in is offered, and until it is only so much it stays open; and whoever stands before a wall gets
/// none, however long the key is held: so many miles per hour it has to be.
pub const OPENS: f32 = 0.72;
pub const CLOSES: f32 = 0.12;
pub const RUNS_MPH: f32 = 100.;
/// The key kicks: so much of it is there within so many seconds. The rest comes in some more, and all is gone soon after letting go.
const KICK: (f32, f32) = (0.45, 0.30);
const GROWS: f32 = 2.4;
const GOES: f32 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    /// How far past the usual limit, 0 to 1.
    pub broke: f32,
    pub offers: bool,
}

pub fn soft(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Limit {
    pub const NEW: Limit = Limit { broke: 0., offers: false };

    /// One picture. `runs`: the hero runs with super speed; `held`: and the key is down.
    pub fn step(&mut self, runs: bool, held: bool, mph: f32, seconds: f32) {
        let seconds = seconds.clamp(0., 0.1);
        let pace = if !(runs && held) { -1. / GOES } else if self.broke < KICK.0 { KICK.0 / KICK.1 } else { (1. - KICK.0) / GROWS };
        self.broke = (self.broke + pace * seconds).clamp(0., 1.);
        self.offers = runs && mph >= RUNS_MPH && self.broke >= if self.offers { CLOSES } else { OPENS };
    }
}

/// How fast the hero may be: `usual` is what the game would let it, with everything the player set. The game counts in units a second;
/// should it ever be metres, those numbers are far smaller.
pub fn pace(usual: f32, broke: f32) -> f32 {
    let limit = if usual < 200. { LIMIT / 100. } else { LIMIT };
    // Whoever is about as fast already still gets something for it.
    let top = limit.max(usual * 1.15);
    usual + (top - usual) * broke.clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Holds the key for so long. How fast it is then.
    fn held(limit: &mut Limit, usual: f32, seconds: f32) -> f32 {
        let mut speed = pace(usual, limit.broke);
        for _ in 0..(60. * seconds).round() as u32 {
            limit.step(true, true, speed / 44.704, 1. / 60.);
            let new = pace(usual, limit.broke);
            assert!(new >= speed, "it never gets slower while it is held");
            speed = new;
        }
        speed / 44.704
    }

    #[test]
    fn the_key_kicks_then_breaks_the_limit_and_letting_go_ends_it() {
        let mut limit = Limit::NEW;
        let kicked = held(&mut limit, 6400., 0.4);
        assert!(kicked > 250. && !limit.offers, "{kicked}");
        held(&mut limit, 6400., 1.4);
        assert!(limit.offers);
        let top = held(&mut limit, 6400., 1.2);
        assert!((top - LIMIT_MPH).abs() < 1., "{top}");
        // There is still time to go in after letting go.
        (0..50).for_each(|_| limit.step(true, false, 300., 1. / 60.));
        assert!(limit.offers);
        (0..120).for_each(|_| limit.step(true, false, 144., 1. / 60.));
        assert_eq!(limit, Limit::NEW);
        assert_eq!(pace(6400., 0.), 6400.);
    }

    #[test]
    fn nothing_without_super_speed_nor_before_a_wall() {
        let mut limit = Limit::NEW;
        limit.step(false, true, 390., 1.);
        assert_eq!(limit, Limit::NEW);
        (0..300).for_each(|_| limit.step(true, true, 3., 1. / 60.));
        assert!(limit.broke == 1. && !limit.offers);
    }

    #[test]
    fn metres_or_units_the_player_who_is_fast_already_keeps_that() {
        assert!((pace(64., 1.) - LIMIT / 100.).abs() < 0.01);
        assert!(pace(20_000., 1.) > 20_000.);
    }
}
