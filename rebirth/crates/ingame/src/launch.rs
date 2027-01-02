//! Taking off with super speed, as the super jump does with flying (`charge`): every press is an ordinary jump, at once.
//! Whoever still holds the button when the hero is back on the ground stands still and gathers, with more and more lightning around it (`force`),
//! and when the button is let go it shoots off to where the camera looks, the faster the longer it gathered. Super speed is switched on
//! by itself if it was off. Let go very early, it fades away.
//!
//! Here is only what the button means. How it runs off is in `force` and `ways`.
use crate::charge::{self, By};
use crate::{force, hooks, inside, smash, toss, ways};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

/// Seconds until it can't become more. It can be held for as long as one likes after that.
const MOST: f32 = 2.;
/// So long after landing, still held, it begins; and whoever lets go before `LEAST` changed their mind.
const BEGINS: f32 = 0.2;
const LEAST: f32 = 0.5;
/// The game has to see a button this long to take it as pressed.
const PRESS: f32 = 0.09;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// The game sees what the player does.
    Idle,
    /// An ordinary jump, pressed then, and still held. Whether the hero left the ground.
    Hop(f32, bool),
    /// Back on the ground and still held, since then.
    Held(f32),
    Gathers(f32),
    /// An ordinary jump, until then.
    Tap(f32),
    /// Something came in between: nothing until the button is let go.
    Over,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Begin,
    /// Off, with so much of all there can be.
    Go(f32),
    Stop,
}

struct Spring {
    phase: Phase,
    by: By,
    /// What each button did last: pad, key.
    down: [bool; 2],
}

fn far(since: f32, now: f32) -> f32 {
    ((now - since - BEGINS) / (MOST - BEGINS)).clamp(0., 1.)
}

impl Spring {
    const NEW: Spring = Spring { phase: Phase::Idle, by: By::Pad, down: [false; 2] };

    /// The player holds a button or not, at a time in seconds. What the game should see of it, and what happens. None: that is no business
    /// of this.
    fn see(&mut self, by: By, down: bool, ready: bool, now: f32) -> Option<(bool, Option<What>)> {
        let pressed = !std::mem::replace(&mut self.down[by as usize], down) && down;
        if self.phase == Phase::Idle {
            if !(pressed && ready) {
                return None;
            }
            (self.phase, self.by) = (Phase::Hop(now, false), by);
            return Some((true, None));
        }
        if by != self.by {
            return None;
        }
        Some(match self.phase {
            Phase::Hop(since, _) if !down => {
                self.phase = Phase::Tap(since + PRESS);
                (now < since + PRESS, None)
            }
            Phase::Hop(since, left) => {
                self.phase = if ready && (left || now - since >= charge::STAYS) { Phase::Held(now) } else { Phase::Hop(since, left || !ready) };
                (matches!(self.phase, Phase::Hop(..)), None)
            }
            Phase::Held(_) if !down => {
                self.phase = Phase::Idle;
                (false, None)
            }
            Phase::Held(since) if now - since >= BEGINS => {
                self.phase = Phase::Gathers(since);
                (false, Some(What::Begin))
            }
            Phase::Gathers(since) if !down => {
                self.phase = Phase::Idle;
                (false, Some(if now - since < LEAST { What::Stop } else { What::Go(far(since, now)) }))
            }
            Phase::Tap(until) if now >= until => {
                self.phase = Phase::Idle;
                (down, None)
            }
            Phase::Tap(_) => (true, None),
            Phase::Over if !down => {
                self.phase = Phase::Idle;
                (false, None)
            }
            _ => (false, None),
        })
    }

    /// Something else begins. True: it gathered.
    fn ends(&mut self) -> bool {
        let gathered = matches!(self.phase, Phase::Gathers(_));
        if gathered || matches!(self.phase, Phase::Held(_)) {
            self.phase = if self.down[self.by as usize] { Phase::Over } else { Phase::Idle };
        }
        gathered
    }
}

static SPRING: Mutex<Spring> = Mutex::new(Spring::NEW);
/// Super speed should be switched on.
static RUN: AtomicBool = AtomicBool::new(false);
/// Whether the player ever did it: until then a line says how.
static KNOWN: AtomicBool = AtomicBool::new(false);

fn free() -> bool {
    !hooks::OPEN.load(Relaxed) && !force::runs_on() && !smash::goes_on() && !toss::goes_on() && !crate::carried::goes_on() && !crate::ram::hangs()
}

/// What the game should see of the jump button, if that is for this to say.
pub fn see(by: By, down: bool, now: f32) -> Option<bool> {
    let mut spring = SPRING.lock().ok()?;
    // Somebody opened the menu, or the hero is not on its feet any more.
    if spring.phase != Phase::Idle && !matches!(spring.phase, Phase::Hop(..) | Phase::Tap(_) | Phase::Over) && !(free() && ways::could_launch(true)) {
        if spring.ends() {
            charge::tell("jump-stop");
        }
    }
    let (seen, what) = spring.see(by, down, free() && ways::could_launch(false), now)?;
    match what {
        Some(What::Begin) => {
            RUN.store(ways::could_run(), Relaxed);
            charge::tell("jump-charge");
            force::note("gathers for a launch");
        }
        Some(What::Go(much)) => {
            KNOWN.store(true, Relaxed);
            // Nothing holds the hero any more, says the server then.
            charge::tell("jump-free");
            force::launch(much);
        }
        Some(What::Stop) => charge::tell("jump-stop"),
        None => {}
    }
    Some(seen)
}

/// The window is not in front any more: whoever comes back begins again.
pub fn ends() {
    if SPRING.lock().is_ok_and(|mut spring| spring.ends()) {
        charge::tell("jump-stop");
    }
}

/// The key has to be looked at although nobody touches it.
pub fn waits_for_key() -> bool {
    force::waits() || SPRING.lock().is_ok_and(|spring| spring.phase != Phase::Idle && spring.by == By::Key)
}

/// While it gathers the hero does not walk away.
pub fn gathers() -> bool {
    SPRING.lock().is_ok_and(|spring| matches!(spring.phase, Phase::Gathers(_)))
}

/// How much it has gathered, 0 to 1.
pub fn much() -> f32 {
    SPRING.lock().map_or(0., |spring| if let Phase::Gathers(since) = spring.phase { far(since, charge::clock()).max(0.01) } else { 0. })
}

/// Whether to say that there is this.
pub fn hints() -> bool {
    !KNOWN.load(Relaxed) && ways::super_speed() && !gathers() && free() && ways::could_launch(false)
}

/// Where the game looks at its buttons and nothing moves (`charge`).
pub unsafe fn on_the_games_time() {
    // The game takes a moment for that: pressed again too soon it would go off again.
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = inside::now();
    if (RUN.swap(false, Relaxed) || force::waits()) && ways::could_run() && now > LAST.load(Relaxed) + 300 {
        LAST.store(now, Relaxed);
        inside::toggle_way();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Holds or lets go for so long, sixty times a second. How often the game saw jump, and what happened.
    fn does(spring: &mut Spring, now: &mut f32, down: bool, ready: bool, seconds: f32) -> (usize, Vec<What>) {
        let (mut seen, mut all) = (0, Vec::new());
        for _ in 0..(seconds * 60.).round() as u32 {
            *now += 1. / 60.;
            let (sees, what) = spring.see(By::Key, down, ready, *now).unwrap_or((down, None));
            seen += usize::from(sees);
            all.extend(what);
        }
        (seen, all)
    }

    /// Jumps, holds on, and is back on the ground.
    fn landed() -> (Spring, f32) {
        let (mut spring, mut now) = (Spring::NEW, 0.);
        assert_eq!(does(&mut spring, &mut now, true, true, 0.1), (6, vec![]));
        assert_eq!(does(&mut spring, &mut now, true, false, 0.5), (30, vec![]));
        // The moment it lands.
        does(&mut spring, &mut now, true, true, 1. / 60.);
        (spring, now)
    }

    #[test]
    fn a_short_press_is_an_ordinary_jump() {
        let (mut spring, mut now) = (Spring::NEW, 0.);
        // The game sees it at once, and long enough to take it.
        assert_eq!(does(&mut spring, &mut now, true, true, 1. / 60.), (1, vec![]));
        let (seen, what) = does(&mut spring, &mut now, false, true, 0.5);
        assert!((3..=6).contains(&seen) && what.is_empty(), "{seen}");
        assert_eq!(spring.phase, Phase::Idle);
    }

    #[test]
    fn it_goes_when_it_is_let_go_the_stronger_the_longer() {
        for (held, least, most) in [(0.6, 0.15, 0.3), (1.2, 0.5, 0.6), (2.1, 1., 1.), (9., 1., 1.)] {
            let (mut spring, mut now) = landed();
            // The game sees nothing of it, and nothing happens but that it gathers.
            assert_eq!(does(&mut spring, &mut now, true, true, held), (0, vec![What::Begin]));
            let (seen, what) = does(&mut spring, &mut now, false, true, 0.5);
            assert!(seen == 0 && matches!(what[..], [What::Go(much)] if (least..=most).contains(&much)), "{held} {what:?}");
        }
        // Too early.
        let (mut spring, mut now) = landed();
        does(&mut spring, &mut now, true, true, 0.35);
        assert_eq!(does(&mut spring, &mut now, false, true, 0.5), (0, vec![What::Stop]));
    }

    #[test]
    fn what_comes_in_between_ends_it() {
        let (mut spring, mut now) = landed();
        does(&mut spring, &mut now, true, true, 1.);
        assert!(spring.ends() && !spring.ends());
        // Letting go is not a launch any more, and the next press is a new one.
        assert_eq!(does(&mut spring, &mut now, true, true, 1.), (0, vec![]));
        assert_eq!(does(&mut spring, &mut now, false, true, 0.2), (0, vec![]));
        assert_eq!(does(&mut spring, &mut now, true, true, 1.).1, vec![What::Begin]);
    }

    #[test]
    fn while_it_runs_jump_is_the_games() {
        let (mut spring, mut now) = (Spring::NEW, 0.);
        assert_eq!(does(&mut spring, &mut now, true, false, 3.), (180, vec![]));
        // Coming to a stand with the button still down does not start it.
        assert_eq!(does(&mut spring, &mut now, true, true, 3.), (180, vec![]));
    }
}
