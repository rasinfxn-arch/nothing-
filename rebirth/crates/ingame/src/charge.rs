//! The super jump. Every press is an ordinary jump, at once. Whoever still holds the button when the hero is back on the
//! ground gathers where it stands: the world gets dark around it and light is drawn in (`ps_charge` in
//! `shaders/effects.hlsl`). After `FULL` seconds it goes off: the hero starts flying and shoots up. Let go earlier and it
//! fades away. In the air, and while the hero flies, jump is the game's alone.
//!
//! Only when the server says that this hero can do it (`allow`) and the hero stands (`inside`).
use crate::{hooks, inside, launch, ways};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

pub const FULL: f32 = 3.;
/// So long after landing, still held, it begins.
const BEGINS: f32 = 0.2;
/// A press that never took the hero off the ground (it stands under something): then it begins after this.
pub const STAYS: f32 = 0.6;
const FADES: f32 = 0.3;
const FLASH: f32 = 0.55;
/// The game has to see a button this long to take it as pressed.
const PRESS: f32 = 0.09;
/// It rises as long as jump is held: so long it is, whatever the player does.
const RISES: f32 = 2.;
/// From starting to fly until it can rise: the game only takes a press for that if the hero flies by then.
const STARTS: f32 = 0.2;
/// DCUO's own way of taking off takes about this long, and the hero stays bent down meanwhile: it begins so long before the
/// end, so that the hero leaves the ground when it goes off. The server hears then that it should no longer hold the hero.
const FREES: f32 = 0.5;

static ALLOWED: AtomicBool = AtomicBool::new(false);
static CLOCK: LazyLock<Instant> = LazyLock::new(Instant::now);

/// What the shader gets.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Shown {
    /// 0 to 1, and how much of the burst is left.
    pub charge: f32,
    pub flash: f32,
    pub time: f32,
}

/// Where a press comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum By {
    Pad,
    Key,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// The game sees what the player does.
    Idle,
    /// An ordinary jump, pressed then, and still held. Whether the hero left the ground.
    Hop(f32, bool),
    /// Back on the ground and still held, since then.
    Held(f32),
    Gathers(f32),
    /// The same, and no way back: it already takes off.
    Ready(f32),
    /// An ordinary jump, until then.
    Tap(f32),
    /// Off, since then.
    Goes(f32),
}

/// What happens: told to the server, or done to the game.
#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Charge,
    Free,
    Go,
    Stop,
}

struct Gate {
    phase: Phase,
    by: By,
    /// What each button did last: pad, key.
    down: [bool; 2],
}

impl Gate {
    const NEW: Gate = Gate { phase: Phase::Idle, by: By::Pad, down: [false; 2] };

    /// The player holds a button or not, at a time in seconds. What the game should see of it, and what happens.
    fn see(&mut self, by: By, down: bool, ready: bool, now: f32) -> (bool, Option<What>) {
        let pressed = !std::mem::replace(&mut self.down[by as usize], down) && down;
        if self.phase == Phase::Idle {
            if !(pressed && ready) {
                return (down, None);
            }
            (self.phase, self.by) = (Phase::Hop(now, false), by);
            return (true, None);
        }
        if by != self.by {
            return (down, None);
        }
        match self.phase {
            Phase::Hop(since, _) if !down => {
                // The game has to see it long enough, however short it was.
                self.phase = Phase::Tap(since + PRESS);
                (now < since + PRESS, None)
            }
            Phase::Hop(since, left) => {
                self.phase = if ready && (left || now - since >= STAYS) { Phase::Held(now) } else { Phase::Hop(since, left || !ready) };
                (matches!(self.phase, Phase::Hop(..)), None)
            }
            Phase::Held(_) if !down => {
                self.phase = Phase::Idle;
                (false, None)
            }
            Phase::Held(since) if now - since >= BEGINS => {
                self.phase = Phase::Gathers(since);
                (false, Some(What::Charge))
            }
            Phase::Gathers(_) if !down => {
                self.phase = Phase::Idle;
                (false, Some(What::Stop))
            }
            Phase::Gathers(since) if now - since >= FULL - FREES => {
                self.phase = Phase::Ready(since);
                (false, Some(What::Free))
            }
            Phase::Ready(since) if now - since >= FULL => {
                self.phase = Phase::Goes(now);
                (false, Some(What::Go))
            }
            Phase::Ready(since) => (now - since >= FULL - FREES + STARTS, None),
            Phase::Tap(until) if now >= until => {
                self.phase = Phase::Idle;
                (down, None)
            }
            Phase::Tap(_) => (true, None),
            Phase::Goes(since) if now - since >= RISES => {
                self.phase = Phase::Idle;
                (down, None)
            }
            Phase::Goes(_) => (true, None),
            _ => (false, None),
        }
    }

    /// How far it is, for the picture.
    fn far(&self, now: f32) -> f32 {
        match self.phase {
            Phase::Gathers(since) | Phase::Ready(since) => ((now - since - BEGINS) / (FULL - BEGINS)).clamp(0., 1.),
            _ => 0.,
        }
    }
}

static GATE: Mutex<Gate> = Mutex::new(Gate::NEW);
/// What is drawn: how far it is, and how much of the burst is left.
static DRAWN: Mutex<(f32, f32)> = Mutex::new((0., 0.));
/// What the server is told, in order.
static EVENTS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
/// The hero should start to fly.
static FLY: AtomicBool = AtomicBool::new(false);
/// Acrobatics should be switched on, or off.
static WAKE: AtomicBool = AtomicBool::new(false);
static SLEEP: AtomicBool = AtomicBool::new(false);

/// For `swing`.
pub fn switches(on: bool) {
    WAKE.store(on, Relaxed);
    SLEEP.store(!on, Relaxed);
}

/// For the server as well (`launch`): the same pose and the same standing still.
pub fn tell(what: &'static str) {
    if let Ok(mut events) = EVENTS.lock() {
        events.push(what);
    }
}

/// The time in seconds all of this goes by.
pub fn clock() -> f32 {
    CLOCK.elapsed().as_secs_f32()
}

pub fn event() -> Option<&'static str> {
    let mut events = EVENTS.lock().ok()?;
    (!events.is_empty()).then(|| events.remove(0))
}

/// Whether this hero can do it here.
pub fn allow(yes: bool) {
    ALLOWED.store(yes, Relaxed);
}

/// Whether a press now can become one: on the ground, not flying, and no menu is open.
fn ready() -> bool {
    ALLOWED.load(Relaxed) && !hooks::OPEN.load(Relaxed) && inside::hero() == Some((false, true))
}

/// Jumping switches acrobatics on, or there would be no second jump. The press does not wait for that.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Wakes {
    No,
    /// The game sees it pressed until then at least, however short it was.
    Owes(f32),
}

struct Alarm {
    now: Wakes,
    down: bool,
}

impl Alarm {
    /// What the game should see of a jump button, and whether acrobatics has to be switched on. `sleeps`: it is switched off.
    fn see(&mut self, down: bool, sleeps: bool, now: f32) -> (bool, bool) {
        let pressed = !std::mem::replace(&mut self.down, down) && down;
        match self.now {
            Wakes::No if pressed && sleeps => {
                self.now = Wakes::Owes(now + PRESS);
                (true, true)
            }
            Wakes::Owes(until) if now < until => (true, false),
            _ => {
                self.now = Wakes::No;
                (down, false)
            }
        }
    }
}

/// The jump button is held, whatever the game sees of that.
static HELD: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];

pub fn jumps() -> bool {
    HELD.iter().any(|held| held.load(Relaxed))
}

/// What the game should see of a jump button. Whoever has it says so every time the game looks.
pub fn see(by: By, down: bool) -> bool {
    HELD[by as usize].store(down, Relaxed);
    // Who swings on webs has another use for it.
    if let Some(seen) = crate::swing::see(by, down, clock()) {
        return seen;
    }
    // Who has super speed takes off in its own way.
    if let Some(seen) = launch::see(by, down, clock()) {
        return seen;
    }
    static ALARMS: Mutex<[Alarm; 2]> = Mutex::new([const { Alarm { now: Wakes::No, down: false } }; 2]);
    let (down, wake) = match ALARMS.lock() {
        Ok(mut alarms) => alarms[by as usize].see(down, ways::sleeps() && !hooks::OPEN.load(Relaxed), CLOCK.elapsed().as_secs_f32()),
        Err(_) => (down, false),
    };
    if wake {
        WAKE.store(true, Relaxed);
    }
    let Ok(mut gate) = GATE.lock() else { return down };
    let (seen, what) = gate.see(by, down, ready(), CLOCK.elapsed().as_secs_f32());
    let Some(what) = what else { return seen };
    if what == What::Free {
        FLY.store(true, Relaxed);
    }
    if what == What::Go {
        if let Ok(mut drawn) = DRAWN.lock() {
            *drawn = (0., 1.);
        }
    }
    if let Ok(mut events) = EVENTS.lock() {
        events.push(match what {
            What::Charge => "jump-charge",
            What::Free => "jump-free",
            What::Go => "jump-go",
            What::Stop => "jump-stop",
        });
    }
    seen
}

/// While it gathers the hero does not walk away.
pub fn holds_still() -> bool {
    GATE.lock().is_ok_and(|gate| matches!(gate.phase, Phase::Gathers(_) | Phase::Ready(_))) || launch::gathers()
}

/// Where the game looks at its buttons and nothing moves: the moment to press the one for flying.
pub unsafe fn on_the_games_time() {
    if FLY.swap(false, Relaxed) && inside::hero().is_some_and(|(flies, _)| !flies) {
        inside::toggle_way();
    }
    let (wakes, sleeps) = (WAKE.swap(false, Relaxed), SLEEP.swap(false, Relaxed));
    if wakes && ways::sleeps() || sleeps && ways::climbs() && !ways::sleeps() {
        inside::toggle_way();
    }
    launch::on_the_games_time();
}

/// Called once a picture, before it is drawn. Says how long the last one took.
pub fn tick() -> f32 {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let seconds = LAST.lock().map_or(0., |mut last| last.replace(Instant::now()).map_or(0., |last| last.elapsed().as_secs_f32())).min(0.1);
    let (far, key) = GATE.lock().map_or((0., false), |gate| (gate.far(CLOCK.elapsed().as_secs_f32()), gate.phase != Phase::Idle && gate.by == By::Key));
    // The world gets dark around whoever gathers for running off as well; the lightning is all of `force`.
    let far = far.max(0.7 * launch::much());
    if key || launch::waits_for_key() || crate::swing::waits_for_key() {
        // A controller is looked at all the time. A key only says when it goes down and up.
        hooks::look_at_key();
    }
    if let Ok(mut drawn) = DRAWN.lock() {
        drawn.0 = if far > 0. { far } else { (drawn.0 - seconds / FADES).max(0.) };
        drawn.1 = (drawn.1 - seconds / FLASH).max(0.);
    }
    seconds
}

/// What to draw now. None: nothing.
pub fn shown() -> Option<Shown> {
    // For the test program: "charge,flash,time".
    static TEST: LazyLock<Option<Shown>> = LazyLock::new(|| {
        let said = std::env::var("DCUO_CHARGE").ok()?;
        let mut three = said.split(',').filter_map(|word| word.parse().ok());
        Some(Shown { charge: three.next()?, flash: three.next()?, time: three.next()? })
    });
    if TEST.is_some() {
        return *TEST;
    }
    let (charge, flash) = *DRAWN.lock().ok()?;
    (charge > 0. || flash > 0.).then(|| Shown { charge, flash, time: CLOCK.elapsed().as_secs_f32() % 1000. })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Holds or lets go for so long, sixty times a second. How often the game saw jump, and what happened.
    struct Player(Gate, f32);

    impl Player {
        fn does(&mut self, down: bool, ready: bool, seconds: f32) -> (usize, Vec<What>) {
            let (mut seen, mut all) = (0, Vec::new());
            for _ in 0..(seconds * 60.).round() as u32 {
                self.1 += 1. / 60.;
                let (sees, what) = self.0.see(By::Pad, down, ready, self.1);
                seen += usize::from(sees);
                all.extend(what);
            }
            (seen, all)
        }
    }

    #[test]
    fn a_short_press_is_an_ordinary_jump() {
        let mut player = Player(Gate::NEW, 0.);
        // The game sees it at once, and long enough to take it, however short it was.
        assert_eq!(player.0.see(By::Pad, true, true, player.1), (true, None));
        let (seen, what) = player.does(false, true, 0.5);
        assert!((4..=6).contains(&seen) && what.is_empty(), "{seen}");
        assert_eq!(player.does(true, true, 0.3).0, 18);
        player.does(false, false, 0.3);
        assert_eq!(player.does(false, true, 0.5), (0, vec![]));
    }

    /// Jumps, holds on, and is back on the ground.
    fn landed() -> Player {
        let mut player = Player(Gate::NEW, 0.);
        assert_eq!(player.does(true, true, 0.1), (6, vec![]));
        assert_eq!(player.does(true, false, 0.5), (30, vec![]));
        player
    }

    #[test]
    fn held_on_it_goes_off_once_after_three_seconds() {
        let mut player = landed();
        assert_eq!(player.does(true, true, 0.3), (0, vec![What::Charge]));
        assert!(matches!(player.0.phase, Phase::Gathers(_)));
        // It has to see jump being pressed once it flies, shortly before the end.
        let (seen, what) = player.does(true, true, 2.6);
        assert!((10..=25).contains(&seen) && what == vec![What::Free], "{seen}");
        assert!(player.0.far(player.1) > 0.9);
        let (seen, what) = player.does(true, true, 0.2);
        assert_eq!(what, vec![What::Go]);
        // Now the game sees jump held, and the hero rises.
        assert!(seen > 8);
        let (seen, what) = player.does(false, false, 1.5);
        assert!(seen > 75 && what.is_empty(), "{seen}");
        assert_eq!(player.does(false, false, 1.).1, vec![]);
        assert_eq!(player.0.phase, Phase::Idle);
        // It can be held for as long as one likes: only once.
        let mut player = Player(Gate::NEW, 0.);
        assert_eq!(player.does(true, true, 12.).1, vec![What::Charge, What::Free, What::Go]);
    }

    #[test]
    fn let_go_too_early_nothing_happens() {
        let mut player = landed();
        assert_eq!(player.does(true, true, 2.).1, vec![What::Charge]);
        assert_eq!(player.does(false, true, 1.), (0, vec![What::Stop]));
        assert_eq!(player.0.far(player.1), 0.);
    }

    #[test]
    fn jumping_switches_acrobatics_on_first() {
        let mut alarm = Alarm { now: Wakes::No, down: false };
        // Asked for once, and the game sees the press at once.
        assert_eq!(alarm.see(true, true, 0.), (true, true));
        assert_eq!(alarm.see(true, true, 0.02), (true, false));
        assert_eq!(alarm.see(false, false, 0.05), (true, false));
        assert_eq!((alarm.see(false, false, 0.08), alarm.see(false, false, 0.2)), ((true, false), (false, false)));
        // The second jump is the game's alone, and if it can't be switched on it is still a jump.
        assert_eq!((alarm.see(true, false, 0.3), alarm.see(false, false, 0.4)), ((true, false), (false, false)));
        assert_eq!((alarm.see(true, true, 1.), alarm.see(true, true, 1.3)), ((true, true), (true, false)));
    }

    #[test]
    fn in_the_air_jump_is_the_games() {
        let mut player = Player(Gate::NEW, 0.);
        assert_eq!(player.does(true, false, 5.), (300, vec![]));
        // Landing with the button still down does not start it.
        assert_eq!(player.does(true, true, 5.), (300, vec![]));
        // And the keyboard's jump is no business of the controller's.
        player.does(false, true, 0.1);
        player.does(true, true, 0.1);
        assert_eq!(player.0.see(By::Key, true, true, player.1), (true, None));
    }
}
