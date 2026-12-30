//! What a power does to where an enemy stands: it is pulled to the hero, or knocked away and stays down for a while.
//! Until that is over it neither walks nor hits. The game server writes it down as the cast lands, as rows of Rage's
//! `rage_status`; the area's server, which moves the enemies, reads it there.
//!
//! No recording shows what the official server sends for this. So an enemy that is down slides back and then only
//! stands there: the game is not told to play a fall.
use crate::rage::Lasting;
use crate::store::Store;
use crate::world_dist::flat;
use rusqlite::params;
use std::collections::HashMap;

const PULLED: &str = "pulled";
const KNOCKED: &str = "knocked";
/// Metres a second towards the hero, and how near to it a pull ends.
const PULL_SPEED: f64 = 22.;
const PULL_ENDS: f64 = 2.2;
/// How a knock throws: metres a second away from the hero, and seconds until it lies.
const PUSH_SPEED: f64 = 9.;
const PUSH_TIME: f64 = 0.35;
/// Metres up or down from which somebody is on another floor and can't be pulled.
const OTHER_FLOOR: f64 = 6.;
/// On uneven ground a pulled one also comes to the hero's height, when it is no further off than this.
const SLOPE: f64 = 2.5;

/// What has hold of an enemy right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    Pulled,
    Pushed,
    Down,
}

fn keep(store: &Store, slot: i64, kind: &str, instead_of: &str, actor: i64, until: f64, amount: i64, ability: u32) {
    store.run("DELETE FROM rage_status WHERE slot=? AND kind=? AND actor=?", params![slot, instead_of, actor]);
    Lasting { kind, actor, until, amount, ability, next: 0. }.keep(store, slot);
}

/// Inside the cast's `all`: `actor` is pulled to the hero for at most so many seconds. It gets up for that.
pub fn pull(store: &Store, slot: i64, actor: i64, now: f64, seconds: f64, ability: u32) {
    keep(store, slot, PULLED, KNOCKED, actor, now + seconds, 1, ability);
}

/// Inside the cast's `all`: `actor` is thrown away from the hero and is out of the fight for so many seconds.
pub fn knock(store: &Store, slot: i64, actor: i64, now: f64, seconds: f64, ability: u32) {
    // What is kept is how much of the time is left when it stops sliding, in thousandths of a second.
    let lies = ((seconds - PUSH_TIME).max(0.) * 1000.) as i64;
    keep(store, slot, KNOCKED, PULLED, actor, now + seconds, lies, ability);
}

/// Inside the cast's `all`: `actor` stays where it is and is out of the fight for so many seconds.
pub fn hold(store: &Store, slot: i64, actor: i64, now: f64, seconds: f64, ability: u32) {
    keep(store, slot, KNOCKED, PULLED, actor, now + seconds, (seconds * 1000.) as i64 + 1, ability);
}

/// Everybody a power has hold of.
pub fn held(store: &Store, now: f64) -> HashMap<i64, Held> {
    let rows = store.rows::<(String, i64, f64, i64)>("SELECT kind,actor,expires,amount FROM rage_status WHERE slot=? AND kind IN ('pulled','knocked') AND expires>?", params![store.slot(), now]);
    rows.into_iter().map(|(kind, actor, until, lies)| {
        let how = if kind == PULLED { Held::Pulled } else if (until - now) * 1000. > lies as f64 { Held::Pushed } else { Held::Down };
        (actor, how)
    }).collect()
}

impl Held {
    /// Where somebody at `at` is after `passed` seconds, and how fast it goes on from there.
    pub fn carry(self, at: [f64; 3], hero: [f64; 3], passed: f64, uneven: bool) -> ([f64; 3], [f64; 3]) {
        let gap = flat(at, hero);
        let still = (at, [0.; 3]);
        // Away from the hero. Whoever stands right on it goes any way.
        let (ux, uy) = if gap > 0.1 { ((at[0] - hero[0]) / gap, (at[1] - hero[1]) / gap) } else { (1., 0.) };
        match self {
            Held::Down => still,
            Held::Pushed => {
                let step = PUSH_SPEED * passed;
                ([at[0] + ux * step, at[1] + uy * step, at[2]], [ux * PUSH_SPEED, uy * PUSH_SPEED, 0.])
            }
            Held::Pulled => {
                let (way, up) = (gap - PULL_ENDS, hero[2] - at[2]);
                if way <= 0.05 || up.abs() > OTHER_FLOOR {
                    return still;
                }
                let step = (PULL_SPEED * passed).min(way);
                let z = if uneven && up.abs() < SLOPE { at[2] + up * step / way } else { at[2] };
                ([at[0] - ux * step, at[1] - uy * step, z], [-ux * PULL_SPEED, -uy * PULL_SPEED, 0.])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERO: [f64; 3] = [10., 20., 5.];

    /// Ten looks a second, as the area's server does it.
    fn play(how: Held, mut at: [f64; 3], looks: usize, uneven: bool) -> ([f64; 3], [f64; 3]) {
        let mut speed = [0.; 3];
        for _ in 0..looks {
            (at, speed) = how.carry(at, HERO, 0.1, uneven);
        }
        (at, speed)
    }

    #[test]
    fn a_pull_ends_beside_the_hero_and_not_in_it() {
        let (at, speed) = play(Held::Pulled, [30., 20., 5.], 20, false);
        assert!((flat(at, HERO) - PULL_ENDS).abs() < 0.06, "{at:?}");
        assert_eq!((speed, at[2]), ([0.; 3], 5.));
        // Who is that near already stays.
        assert_eq!(play(Held::Pulled, [11., 20., 5.], 5, false).0, [11., 20., 5.]);
    }

    #[test]
    fn a_pull_follows_a_slope_but_reaches_no_other_floor() {
        assert!((play(Held::Pulled, [30., 20., 7.], 20, true).0[2] - 5.).abs() < 0.1);
        assert_eq!(play(Held::Pulled, [30., 20., 12.], 20, true).0, [30., 20., 12.]);
    }

    #[test]
    fn a_push_goes_away_from_the_hero_and_down_is_still() {
        let (at, speed) = play(Held::Pushed, [10., 23., 5.], 3, false);
        assert!(at[0] == 10. && at[1] > 25. && speed[1] > 0., "{at:?} {speed:?}");
        assert!(play(Held::Pushed, HERO, 1, false).0.iter().all(|v| v.is_finite()));
        assert_eq!(play(Held::Down, [10., 23., 5.], 9, false), ([10., 23., 5.], [0.; 3]));
    }
}
