//! A grappling hook, as a tool: it stands somewhere (`scene`), whoever picks it up has it in the right hand, and F or a click on the left stick shoots
//! it to where the camera looks. The rope pulls the hero there: over the edge onto a roof, or up to a wall, where it hangs until it jumps. Jump lets go
//! on the way too, and what it had stays: from there it can shoot again. Everybody sees the hook, the rope (`webs`) and the moves (`tools/swing.py`).
use crate::inside::{self, put, read, PLACE, SPEED};
use crate::walls::Hit;
use crate::{board, crawl, hooks, hud, sound, swing, things, walls, ways, webs};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;

type Vector = [f32; 3];
const M: f32 = 100.;
/// How far it reaches, how fast the hook flies, and how fast it pulls at most, in meters (a second).
const REACH: f32 = 140.;
const FLIES: f32 = 420.;
const FAST: f32 = 48.;
/// What the help looks at when nothing is right ahead: so many degrees to the right and up.
const NEAR: [[f32; 2]; 12] = [[0., 0.], [0., 2.5], [-3., 1.], [3., 1.], [0., 5.], [-5., 4.], [5., 4.], [0., 8.], [-8., 2.], [8., 2.], [0., 12.], [0., -3.]];
/// A hand that holds the rope is so high over the feet, and a body so far from a wall.
const HAND: f32 = 215.;
const OFF: f32 = 62.;
/// The highest edge it gets over from where it arrives.
const EDGE: f32 = 620.;

static HELD: AtomicBool = AtomicBool::new(false);
static GOES_ON: AtomicBool = AtomicBool::new(false);
static OVER: AtomicU64 = AtomicU64::new(0);
static FIRES: AtomicBool = AtomicBool::new(false);
static JUMPS: AtomicBool = AtomicBool::new(false);
/// 0: it isn't aimed; 1: nothing is in reach; 2: something is.
static AIMS: AtomicU8 = AtomicU8::new(0);
static STATE: Mutex<Option<Pull>> = Mutex::new(None);
static OUT: Mutex<Vec<Value>> = Mutex::new(Vec::new());

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// The hook is on its way, for so long.
    Flies(f32),
    Pulls,
    Hangs,
    /// Over an edge: from, to, and how long that takes.
    Over(Vector, Vector, f32),
}

#[derive(Clone, Copy, Debug)]
struct Pull {
    body: usize,
    at: Vector,
    phase: Phase,
    time: f32,
    speed: Vector,
    /// Where it holds, and which way that looks.
    top: Vector,
    way: Vector,
    /// How near it came, and for how long it came no nearer.
    near: f32,
    stuck: f32,
    yaw: f32,
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

fn dot(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| a[n] * b[n]).sum()
}

fn long(a: Vector) -> f32 {
    dot(a, a).sqrt()
}

fn unit(a: Vector) -> Vector {
    let long = long(a).max(1e-4);
    a.map(|part| part / long)
}

pub fn held() -> bool {
    HELD.load(Relaxed)
}

/// The hero picked it up, or put it away.
pub fn takes(yes: bool) {
    if HELD.swap(yes, Relaxed) != yes && yes {
        hud::say(look::icon::TARGET, "Aim with the camera. F or left stick click: shoot. Jump: let go. The wheel puts it away.");
    }
}

pub fn goes_on() -> bool {
    GOES_ON.load(Relaxed)
}

pub fn is_just_over() -> bool {
    inside::now() < OVER.load(Relaxed) + 400
}

/// Where the body is then. The game may have it a picture behind.
pub fn place() -> Option<Vector> {
    goes_on().then(|| STATE.try_lock().ok()?.as_ref().map(|pull| pull.at))?
}

/// For the dot in the middle of the picture: whether something is in reach there. None: no dot.
pub fn aims() -> Option<bool> {
    (held() && !goes_on() && !ways::flies()).then(|| AIMS.load(Relaxed)).filter(|aims| *aims > 0).map(|aims| aims == 2)
}

/// The key or button it is shot with. True: the game must not hear of it. Who flies keeps it for the boost.
pub fn presses(by: crate::charge::By, down: bool) -> bool {
    static DOWN: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    static OURS: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    let by = by as usize;
    if !DOWN[by].swap(down, Relaxed) && down && held() && !ways::flies() && !hooks::OPEN.load(Relaxed) && !crate::scene::rides() {
        OURS[by].store(true, Relaxed);
        FIRES.store(true, Relaxed);
    }
    if down { OURS[by].load(Relaxed) } else { OURS[by].swap(false, Relaxed) }
}

/// What the game should see of the jump button. None: that isn't for this to say.
pub fn see(by: crate::charge::By, down: bool) -> Option<bool> {
    static DOWN: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    static OURS: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    let by = by as usize;
    if !DOWN[by].swap(down, Relaxed) && down && goes_on() {
        OURS[by].store(true, Relaxed);
        JUMPS.store(true, Relaxed);
    }
    if !down {
        return OURS[by].swap(false, Relaxed).then_some(false);
    }
    OURS[by].load(Relaxed).then_some(false)
}

pub fn says() -> Vec<Value> {
    OUT.lock().map(|mut out| std::mem::take(&mut *out)).unwrap_or_default()
}

fn say(what: Value) {
    if let Ok(mut out) = OUT.lock() {
        out.push(what);
    }
}

fn free() -> bool {
    !crate::toss::goes_on() && !crate::smash::goes_on() && !crate::carried::goes_on() && !crate::ram::hangs() && !crate::water::wet() && !crate::scene::rides() && !crate::view::is_free()
}

/// What the camera looks at from there, or what is a little beside that. Nothing nearer than the hero counts, and what is in the hero's own way does.
fn aim(eye: Vector, looks: Vector, hero: Vector, asks: impl Fn(Vector, Vector) -> Option<Hit>) -> Option<Hit> {
    let head = plus(hero, [0., 0., 1.], 190.);
    let flat = looks[0].hypot(looks[1]).max(1e-3);
    let (right, up) = ([-looks[1] / flat, looks[0] / flat, 0.], [-looks[0] / flat * looks[2], -looks[1] / flat * looks[2], flat]);
    NEAR.iter().find_map(|[aside, high]| {
        let way = unit(plus(plus(looks, right, aside.to_radians().tan()), up, high.to_radians().tan()));
        let from = plus(eye, way, dot(plus(head, eye, -1.), way).max(0.));
        let hit = asks(from, plus(from, way, REACH * M))?;
        // The rope goes from the hand, not from the eye.
        let rope = plus(hit.at, head, -1.);
        let hit = asks(head, plus(hit.at, unit(rope), -8.)).unwrap_or(hit);
        let far = long(plus(hit.at, head, -1.));
        (far > 2.4 * M && far < (REACH + 8.) * M).then_some(hit)
    })
}

/// Where the feet end up who is pulled there.
fn goal(top: Vector, way: Vector) -> Vector {
    if way[2] > 0.5 {
        return plus(top, [0., 0., 1.], 4.);
    }
    plus([top[0], top[1], top[2] - if way[2] < -0.5 { HAND + 30. } else { HAND }], way, OFF)
}

/// The edge over there, if it is near enough and there is room to get onto it: where one stands then.
fn edge(at: Vector, top: Vector, way: Vector, asks: impl Fn(Vector, Vector, f32) -> Option<Hit>) -> Option<Vector> {
    let flat = way[0].hypot(way[1]);
    if flat < 0.5 {
        return None;
    }
    let inward = [-way[0] / flat, -way[1] / flat, 0.];
    let there = plus([top[0], top[1], 0.], inward, 75.);
    let ground = asks([there[0], there[1], at[2] + EDGE], [there[0], there[1], at[2] + 40.], 12.).filter(|hit| hit.way[2] > 0.6)?.at[2];
    let (chest, high) = (plus(at, [0., 0., 1.], 110.), [at[0], at[1], ground + 125.]);
    let free = (high[2] <= chest[2] || asks(chest, high, 30.).is_none()) && asks(high, [there[0], there[1], ground + 125.], 30.).is_none();
    free.then_some([there[0], there[1], ground])
}

impl Pull {
    /// How fast it goes on, for a place it is pulled to.
    fn pulled(&mut self, to: Vector, seconds: f32) {
        let way = plus(to, self.at, -1.);
        let far = long(way);
        self.stuck = if far < self.near - 2.5 * M * seconds { 0. } else { self.stuck + seconds };
        self.near = self.near.min(far);
        let fast = (far * 6.5).clamp(5. * M, FAST * M);
        let want = unit(way).map(|part| part * fast);
        let much = 1. - (-seconds * 8.).exp();
        self.speed = std::array::from_fn(|n| self.speed[n] + (want[n] - self.speed[n]) * much);
    }

    fn faces(&mut self, way: Vector, seconds: f32) {
        if way[0].hypot(way[1]) > 0.2 * long(way).max(1.) {
            let to = way[1].atan2(way[0]);
            let left = (to - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            self.yaw += left * (1. - (-14. * seconds).exp());
        }
    }
}

unsafe fn ends(body: usize, speed: Vector) {
    GOES_ON.store(false, Relaxed);
    OVER.store(inside::now(), Relaxed);
    if body != 0 {
        things::aloft(body, false);
        put(body, SPEED, speed);
    }
    webs::lets_go(0);
    say(json!({"do": "web-ends"}));
}

/// Once a picture, on the game's own time, after `swing`. `way`: how the hero moves now.
pub unsafe fn tick(way: usize, body: usize, seconds: f32) {
    let (fires, jumps) = (FIRES.swap(false, Relaxed), JUMPS.swap(false, Relaxed));
    let Ok(mut state) = STATE.lock() else { return };
    if state.as_ref().is_some_and(|pull| pull.body != body || !held() || !free()) {
        let same = state.take().is_some_and(|pull| pull.body == body);
        ends(if same { body } else { 0 }, [0.; 3]);
        return;
    }
    if state.is_none() && !(held() && free()) {
        AIMS.store(0, Relaxed);
        return;
    }
    let there: Vector = read(body, PLACE);
    let at = state.as_ref().filter(|pull| long(plus(pull.at, there, -1.)) < 60. * M).map_or(there, |pull| pull.at);
    if state.is_some() {
        // The game moves a hero more than once in a picture.
        things::aloft(body, true);
        put(body, SPEED, [0f32; 3]);
        things::place_at(body, at);
    }
    if seconds <= 0. {
        return;
    }
    let seconds = seconds.clamp(0.001, 0.1);
    let controller = read::<usize>(way, inside::CONTROLLER);
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, inside::CAMERA) };
    if camera == 0 {
        return;
    }
    if state.is_none() || fires {
        let hit = aim(board::eye(camera), read(camera, inside::FORWARD), at, |from, to| walls::cast(from, to, 0.));
        AIMS.store(if hit.is_some() { 2 } else { 1 }, Relaxed);
        if let Some(hit) = hit.filter(|_| fires) {
            swing::quits(body);
            if ways::flies() {
                crate::charge::switches(false);
            }
            let speed = state.as_ref().map_or_else(|| if ways::on_the_ground() { [0.; 3] } else { read(body, SPEED) }, |pull| pull.speed);
            let rope = plus(hit.at, plus(at, [0., 0., 1.], HAND), -1.);
            let steep = rope[2].atan2(rope[0].hypot(rope[1])).to_degrees();
            let yaw = (read::<i32>(body, inside::YAW) & 0xffff) as f32 / 65_536. * std::f32::consts::TAU;
            *state = Some(Pull { body, at, phase: Phase::Flies((long(rope) / M / FLIES).clamp(0.10, 0.34)), time: 0., speed, top: hit.at, way: hit.way, near: f32::MAX, stuck: 0., yaw });
            GOES_ON.store(true, Relaxed);
            webs::shoots(0, 2, hit.at, hit.way[2].abs() < 0.5);
            sound::plays(sound::CHAINS, 0.4, 0.15);
            say(json!({"do": "web-hook", "which": if steep < 28. { 0 } else if steep < 58. { 1 } else { 2 }, "top": hit.at.map(|part| part / M)}));
            ways::log::say(&format!("hook from {at:.0?} to {:.0?}, {:.0} m, looks {:.2?}", hit.at, long(rope) / M, hit.way));
        } else if fires && state.is_none() {
            static TOLD: AtomicU64 = AtomicU64::new(0);
            if inside::now() > TOLD.load(Relaxed) + 2500 {
                TOLD.store(inside::now(), Relaxed);
                hud::say(look::icon::TARGET, "Nothing in reach there.");
            }
        }
    }
    let Some(pull) = state.as_mut() else { return };
    things::aloft(body, true);
    put(body, SPEED, [0f32; 3]);
    pull.time += seconds;
    if jumps && !matches!(pull.phase, Phase::Over(..)) {
        // It lets go, with a hop.
        let hop = if pull.phase == Phase::Hangs { plus([0., 0., 8.5 * M], pull.way, 4.5 * M) } else { [pull.speed[0], pull.speed[1], pull.speed[2].max(0.) * 0.75 + 5. * M] };
        *state = None;
        ends(body, hop);
        return;
    }
    let rope = plus(pull.top, plus(pull.at, [0., 0., 1.], HAND), -1.);
    let to = goal(pull.top, pull.way);
    match pull.phase {
        Phase::Flies(takes) => {
            pull.speed[2] -= if ways::on_the_ground() { 0. } else { 12. * M * seconds };
            pull.faces(rope, seconds);
            if pull.time >= takes {
                (pull.phase, pull.time) = (Phase::Pulls, 0.);
                sound::plays(sound::AIRS, 0.5, 0.);
            }
        }
        Phase::Pulls => {
            pull.pulled(to, seconds);
            pull.faces(rope, seconds);
        }
        Phase::Hangs => {
            pull.pulled(to, seconds);
            pull.faces(pull.way.map(|part| -part), seconds);
        }
        Phase::Over(from, to, takes) => {
            let share = pull.time / takes;
            let there = crawl::over(from, to, share.min(1.));
            if !things::shift(body, plus(there, pull.at, -1.)) {
                things::place_at(body, there);
            }
            pull.at = there;
            pull.faces(pull.way.map(|part| -part), seconds);
            things::faces(body, [pull.yaw.cos(), pull.yaw.sin()]);
            if share >= 1. {
                *state = None;
                ends(body, [0.; 3]);
            }
            return;
        }
    }
    let (now, met) = swing::goes(body, pull.at, pull.speed.map(|part| part * seconds));
    pull.at = now;
    things::faces(body, [pull.yaw.cos(), pull.yaw.sin()]);
    if pull.phase != Phase::Pulls {
        return;
    }
    let far = long(plus(to, now, -1.));
    if far > 260. && pull.stuck < 0.3 {
        return;
    }
    let asks = |from: Vector, to: Vector, wide: f32| walls::cast(from, to, wide);
    if let Some(onto) = edge(now, pull.top, pull.way, asks) {
        (pull.phase, pull.time) = (Phase::Over(now, onto, 0.42 + (onto[2] - now[2]).max(0.) / 1500.), 0.);
        webs::lets_go(0);
        say(json!({"do": "web-hook-over"}));
        ways::log::say(&format!("hook: over the edge to {onto:.0?}"));
    } else if pull.way[2] > 0.5 || far > 450. || pull.top[2] - now[2] < 165. {
        if far < 60. || pull.stuck >= 0.3 {
            // On a roof or a street it stands, and where it holds so low that the feet are on the ground; held up on its way it drops.
            let speed = pull.speed.map(|part| part * 0.3);
            ways::log::say(&format!("hook: there, {:.1} m short, met {met:?}", far / M));
            *state = None;
            ends(body, speed);
        }
    } else if far < 30. || pull.stuck >= 0.3 {
        (pull.phase, pull.time) = (Phase::Hangs, 0.);
        say(json!({"do": "web-hook-hang"}));
        ways::log::say(&format!("hook: hangs at {now:.0?}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A house 10 m ahead whose front looks back along x, so high, on a street at 0.
    fn house(high: f32) -> impl Fn(Vector, Vector, f32) -> Option<Hit> {
        move |from, to, _| {
            let way = plus(to, from, -1.);
            let front = (from[0] < 1000. && to[0] >= 1000.).then(|| (1000. - from[0]) / way[0]).filter(|s| from[2] + way[2] * s < high).map(|s| Hit { at: plus(from, way, s), way: [-1., 0., 0.] });
            let roof = (from[2] > high && to[2] <= high).then(|| (high - from[2]) / way[2]).filter(|s| from[0] + way[0] * s >= 1000.).map(|s| Hit { at: plus(from, way, s), way: [0., 0., 1.] });
            let street = (from[2] > 0. && to[2] <= 0.).then(|| -from[2] / way[2]).map(|s| Hit { at: plus(from, way, s), way: [0., 0., 1.] });
            front.or(roof).or(street)
        }
    }

    #[test]
    fn it_holds_where_the_camera_looks_or_near_to_that() {
        let world = house(2000.);
        let (eye, hero) = ([-600., 0., 300.], [0.; 3]);
        let hit = aim(eye, unit([1., 0., 0.7]), hero, |from, to| world(from, to, 0.)).unwrap();
        assert!(hit.way == [-1., 0., 0.] && (hit.at[2] - 1420.).abs() < 30., "{hit:?}");
        // Just over the roof: the help finds nothing higher, but something beside or under it does.
        assert!(aim(eye, unit([1., 0., 1.09]), hero, |from, to| world(from, to, 0.)).is_some());
        assert!(aim(eye, unit([-1., 0., 0.4]), hero, |from, to| world(from, to, 0.)).is_none());
    }

    #[test]
    fn it_pulls_up_and_over_the_edge() {
        let world = house(2000.);
        let (top, way) = ([1000., 0., 1900.], [-1., 0., 0.]);
        let to = goal(top, way);
        let mut pull = Pull { body: 1, at: [0.; 3], phase: Phase::Pulls, time: 0., speed: [0.; 3], top, way, near: f32::MAX, stuck: 0., yaw: 0. };
        let mut pictures = 0;
        while long(plus(to, pull.at, -1.)) > 200. && pictures < 300 {
            pull.pulled(to, 1. / 60.);
            pull.at = plus(pull.at, pull.speed, 1. / 60.);
            pictures += 1;
            assert!(pull.stuck < 0.3);
        }
        assert!((15..90).contains(&pictures), "{pictures}");
        let onto = edge(pull.at, top, way, &world).unwrap();
        assert!(onto == [1075., 0., 2000.], "{onto:?}");
        // Far under the edge there is none.
        assert!(edge([938., 0., 400.], [1000., 0., 600.], way, &world).is_none());
    }

    #[test]
    fn jump_lets_go_and_the_game_never_sees_that() {
        use crate::charge::By;
        assert!(see(By::Pad, true).is_none() && see(By::Pad, false).is_none());
        GOES_ON.store(true, Relaxed);
        assert!(see(By::Pad, true) == Some(false) && JUMPS.swap(false, Relaxed));
        GOES_ON.store(false, Relaxed);
        assert!(see(By::Pad, true) == Some(false) && see(By::Pad, false) == Some(false) && see(By::Pad, true).is_none() && see(By::Pad, false).is_none());
    }
}
