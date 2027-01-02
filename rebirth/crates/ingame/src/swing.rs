//! Swinging on webs, for whoever has the style "Web Swinging" (acrobatics that crawls on walls, `tools/crawl.py`).
//!
//! Jump, and hold jump on: a web flies out of the wrist, takes the weight, and lets go again, one hand after the other, for as long as the
//! button is held. The stick and the camera steer; looking up climbs. Let go of the button and the hero flies on with what it had. Nobody at
//! the stick: it swings out and hangs there head down. The ground is the game's again, to land on; a wall it crawls on (`crawl`).
//!
//! The moves are `tools/swing.py`'s: each swing is one clip, which the server plays for everybody (`web-swing`). `TIMES` says when its line
//! holds, so the body is moved here as the clip has it: `path` is the same pendulum, flatter the longer the line is. The game works out a speed
//! of its own for every hero, so the body is kept out of its hands and put on a bit in every picture; but everything still is in its way.
use crate::city::{City, Met};
use crate::inside::{self, put, read, AHEAD, ASIDE, PLACE, SPEED, SWITCHES};
use crate::{crawl, hook, hooks, things, walls, ways, webs};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

type Vector = [f32; 3];
const M: f32 = 100.;

/// Of each of the four swings: for how many seconds its line holds, and how long it is until the next one holds (`SWINGS` in `tools/swing.py`).
pub const TIMES: [[f32; 2]; 4] = [[1.52, 2.62], [1.56, 2.82], [1.52, 2.58], [1.54, 2.98]];
/// A clip begins so long before its line holds: the hand comes up and the web is on its way.
pub const SHOOTS: f32 = 0.22;
/// So long it takes until a clip that is asked for is seen.
const LATE: f32 = 0.07;
/// How far the line leans ahead at its beginning and back at its end, and how much slower it is there than in between.
const LEANS: [f32; 2] = [46., -52.];
const EASES: f32 = 0.03;
/// What somebody swings like, in meters a second over the ground: at first, how much more with every swing, and at most; and with the boost.
const FAST: [f32; 3] = [25., 5., 45.];
const BOOSTS: f32 = 1.3;
/// Under this length a line swings as deep as it should.
const DEEP: f32 = 25.;
/// So far over the ground it stays, in meters.
const CLEAR: f32 = 4.5;
/// A press in the air is a second jump if it is shorter than this; one from the ground goes over into a swing after so long.
const HOLDS: f32 = 0.13;
const LEAVES: f32 = 0.30;
/// The game has to see a button this long to take it as pressed.
const PRESS: f32 = 0.09;
/// How fast it turns on a line and in the air, in degrees a second.
const TURNS: [f32; 2] = [150., 210.];
/// What pulls it down in the air, in meters a second every second, and how fast it gets at most.
const FALLS: [f32; 2] = [25., 58.];
/// So much of its speed has to go into a wall to end there; with less it goes on along it.
const HEAD_ON: f32 = 0.72;
/// Seconds without the stick until it wants to stay where it is.
const STAYS: f32 = 0.45;

/// The server says that this hero swings.
static ON: AtomicBool = AtomicBool::new(false);
/// How large its body is, in percent of the usual one.
static SIZE: AtomicU64 = AtomicU64::new(100);
static GOES_ON: AtomicBool = AtomicBool::new(false);
static CRAWLING: AtomicBool = AtomicBool::new(false);
static OVER: AtomicU64 = AtomicU64::new(0);
static STATE: Mutex<Option<Swing>> = Mutex::new(None);
static BUTTON: Mutex<Button> = Mutex::new(Button { down: [false; 2], by: 0, since: 0., press: Press::None, holds: false, tapped: false, begins: false });
/// What the city is like around the hero, and which map that is of.
/// The key to get around with was pressed then: whatever the game changes now, it meant that. And it swings on until it is pressed again.
static PRESSED: AtomicU64 = AtomicU64::new(0);
static LATCHED: AtomicBool = AtomicBool::new(false);
static LEAVES_IT: AtomicBool = AtomicBool::new(false);
/// How long a change of the way to move still belongs to a press.
const MEANS: u64 = 700;
/// On its feet for so long it walks like everybody again.
const WALKS: u64 = 350;
/// So long it has to walk, or fall, against a wall until it climbs.
const CLIMBS: [u64; 2] = [300, 60];
/// So many seconds it takes around a corner, and over an edge.
const ROUNDS: [f32; 2] = [0.34, 0.62];
/// Off a wall with a jump: up, and with no way up, away from it. In meters a second.
const HOPS: [f32; 2] = [11.5, 7.5];
static CITY: Mutex<Option<(String, City)>> = Mutex::new(None);
static OUT: Mutex<Vec<Value>> = Mutex::new(Vec::new());

// ---- the button

#[derive(Clone, Copy, PartialEq, Debug)]
enum Press {
    None,
    /// From the ground: the game sees it, and jumps.
    Jumps,
    /// In the air: held back until it is clear what it is.
    Waits,
    /// It was short: the game sees it until then.
    Tap(f32),
    /// It is ours, until it is let go.
    Ours,
}

struct Button {
    /// What each did last: pad, key.
    down: [bool; 2],
    by: usize,
    since: f32,
    press: Press,
    /// For `tick`: it is held; it was pressed for a moment; a swing should begin.
    holds: bool,
    tapped: bool,
    begins: bool,
}

impl Button {
    /// The player holds a button or not. `swings`: the body is ours already; `stands`, `falls`: how the game has it. What the game should see; None:
    /// what it is.
    fn see(&mut self, by: usize, down: bool, now: f32, swings: bool, stands: bool, falls: bool) -> Option<bool> {
        let pressed = !std::mem::replace(&mut self.down[by], down) && down;
        if pressed && matches!(self.press, Press::None | Press::Tap(_)) {
            (self.by, self.since) = (by, now);
            self.press = if swings || falls && !stands { Press::Waits } else { Press::Jumps };
        }
        if by != self.by || self.press == Press::None {
            return if swings { Some(false) } else { None };
        }
        match self.press {
            Press::Jumps if !down => {
                self.press = Press::None;
                Some(false)
            }
            Press::Jumps if falls && now - self.since > LEAVES => {
                (self.press, self.holds, self.begins) = (Press::Ours, true, true);
                Some(false)
            }
            // Nothing else gets it: held on the ground it would be a super jump.
            Press::Jumps => Some(true),
            Press::Waits if !down => {
                self.press = if swings { Press::None } else { Press::Tap(now + PRESS) };
                self.tapped = swings;
                Some(!swings)
            }
            Press::Waits if now - self.since > HOLDS => {
                (self.press, self.holds, self.begins) = (Press::Ours, true, true);
                Some(false)
            }
            Press::Waits => Some(false),
            Press::Tap(until) if now < until && !swings => Some(true),
            Press::Tap(_) => {
                self.press = Press::None;
                Some(false)
            }
            Press::Ours if !down => {
                (self.press, self.holds, self.begins) = (Press::None, false, false);
                Some(false)
            }
            _ => Some(false),
        }
    }
}

fn size() -> f32 {
    SIZE.load(Relaxed) as f32 / 100.
}

fn free() -> bool {
    !hooks::OPEN.load(Relaxed) && !crate::toss::goes_on() && !crate::smash::goes_on() && !crate::carried::goes_on() && !crate::ram::hangs() && !crate::water::wet()
}

/// What the game should see of the jump button, if that is for this to say.
pub fn see(by: crate::charge::By, down: bool, now: f32) -> Option<bool> {
    if let Some(seen) = hook::see(by, down) {
        return Some(seen);
    }
    // On the ground and in the air jumping is what it always was; on a web it lets go, and takes the next one.
    if !ON.load(Relaxed) || !own() {
        return None;
    }
    let mut button = BUTTON.lock().ok()?;
    button.see(by as usize, down && free(), now, own(), ways::on_the_ground(), ways::falls())
}

/// The key has to be looked at although nobody touches it.
pub fn waits_for_key() -> bool {
    ON.load(Relaxed) && BUTTON.lock().is_ok_and(|button| button.press != Press::None && button.by == crate::charge::By::Key as usize)
}

// ---- what the server says, and is told

/// `on`: this hero swings; `lay`: what the city is like around it, now and then.
pub fn told(on: &Value, lay: &Value) {
    let on = on.as_bool().unwrap_or(false);
    if !ON.swap(on, Relaxed) && on {
        crate::hud::say(look::icon::SWING, "F or left stick click: swing. Again: stop. Jump lets go of a web and takes the next one. Look up to climb.");
    }
    if let (Some(city), Ok(mut kept)) = (City::read(lay), CITY.lock()) {
        *kept = Some((crate::weather::map(), city));
    }
}

/// The key or button with which the game switches a hero's way to move on and off is held or not (F, or a click on the left stick).
pub fn presses(by: crate::charge::By, down: bool) {
    static DOWN: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    if !DOWN[by as usize].swap(down, Relaxed) && down && ON.load(Relaxed) && !hooks::OPEN.load(Relaxed) {
        PRESSED.store(inside::now(), Relaxed);
        // Whoever swings is done with it then, whatever the game makes of the key. Off a wall it is a web.
        LEAVES_IT.store(own() && !CRAWLING.load(Relaxed), Relaxed);
    }
}

/// Once a picture, before `tick`. Whether the player just asked for a web, or wants to let go of one: the game switched acrobatics on or off for it.
/// That itself is on for as long as the hero swings or crawls. Else it is off: DCUO's own climbing would take over at every wall.
fn switched() -> bool {
    static WAS: AtomicBool = AtomicBool::new(false);
    static LAST: AtomicU64 = AtomicU64::new(0);
    let (on, now) = (!ways::sleeps(), inside::now());
    let changed = WAS.swap(on, Relaxed) != on;
    if !ON.load(Relaxed) || !ways::climbs() {
        return false;
    }
    let meant = changed && now < PRESSED.swap(0, Relaxed).saturating_add(if changed { MEANS } else { 0 });
    let should = meant || own();
    if should == on {
        LAST.store(now, Relaxed);
    } else if now > LAST.load(Relaxed) + WALKS {
        crate::charge::switches(should);
        LAST.store(now + 600, Relaxed);
    }
    meant
}

pub fn says() -> Vec<Value> {
    OUT.lock().map(|mut out| std::mem::take(&mut *out)).unwrap_or_default()
}

fn say(what: Value) {
    if let Ok(mut out) = OUT.lock() {
        out.push(what);
    }
}

/// The player pushes the hero against a wall that is higher than it is, and has done so for a while: which way that looks.
unsafe fn at_a_wall(way: usize, body: usize) -> Option<Vector> {
    static SINCE: AtomicU64 = AtomicU64::new(0);
    let meets = || {
        let (to, at) = (wants(way).way?, read::<Vector>(body, PLACE));
        let to = [to.cos(), to.sin(), 0.];
        let looks = [70., 200.].map(|high| {
            let from = plus(at, [0., 0., 1.], high);
            walls::cast(from, plus(from, to, 95.), 10.).filter(|hit| hit.way[2].abs() < 0.5 && hit.way[0] * to[0] + hit.way[1] * to[1] < -0.55)
        });
        crawl::holds(at, looks[0].and(looks[1])?.way, size(), |from, to, wide| walls::cast(from, to, wide))
    };
    let now = inside::now();
    let falls = ways::falls();
    let found = ((ways::on_the_ground() || falls) && now > OVER.load(Relaxed) + 350).then(meets).flatten();
    if found.is_none() {
        SINCE.store(now, Relaxed);
    }
    found.filter(|_| now > SINCE.load(Relaxed) + CLIMBS[usize::from(falls)])
}

/// The body is on a web, flies on from one, or is on a wall; or the grappling hook has it.
pub fn goes_on() -> bool {
    own() || hook::goes_on()
}

fn own() -> bool {
    GOES_ON.load(Relaxed)
}

/// Somebody else takes the body over.
pub unsafe fn quits(body: usize) {
    if STATE.lock().is_ok_and(|mut state| state.take().is_some()) {
        ends(body, json!({"do": "web-ends"}));
    }
}

/// Where it is then. The body itself may be a picture behind.
pub fn place() -> Option<Vector> {
    if own() { STATE.try_lock().ok()?.as_ref().map(|swing| swing.at) } else { hook::place() }
}

/// It was a moment ago: the server may not know yet that it isn't any more.
pub fn is_just_over() -> bool {
    inside::now() < OVER.load(Relaxed) + 400 || hook::is_just_over()
}

// ---- the way through the air

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

fn long(v: Vector) -> f32 {
    v.iter().map(|part| part * part).sum::<f32>().sqrt()
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// How far ahead and up somebody on a line is at a share of the time on it, as shares of its length.
fn path(share: f32) -> [f32; 2] {
    let lean = |share: f32| (LEANS[0] + (LEANS[1] - LEANS[0]) * (share - EASES * (std::f32::consts::TAU * share).sin())).to_radians();
    let (from, now) = (LEANS[0].to_radians(), lean(share.clamp(0., 1.)));
    [from.sin() - now.sin(), from.cos() - now.cos()]
}

/// The share of the time on a line at which it is at its lowest point.
const LOWEST: f32 = 0.474;

/// How much less deep a long line swings.
fn flat(line: f32) -> f32 {
    (DEEP * M / line.max(DEEP * M)).powf(0.6)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// On a line or on the way to the next, `time` seconds into its clip.
    Swings,
    Falls,
    /// Under that place.
    Hangs(Vector),
    /// On a wall that looks that way.
    Crawls(Vector),
    /// Around a corner or over an edge: from, by way of (none: over), to, and which way it looks there.
    Rounds(Vector, Option<Vector>, Vector, Vector),
}

#[derive(Clone, Copy, Debug)]
struct Swing {
    body: usize,
    /// Where it is. The game itself goes on from where it had it some pictures ago, again and again (`ways::undone`).
    at: Vector,
    phase: Phase,
    time: f32,
    /// Which swing, and how many there were.
    which: usize,
    many: u32,
    /// Units a second, and which way it goes over the ground.
    speed: Vector,
    yaw: f32,
    /// How fast it turns now, in radians a second.
    turns: f32,
    /// Meters a second it is to have; how long its line is; how much higher than the swing itself it has to go; how high it will be when the next
    /// line takes it; and what pulls it down in between.
    fast: f32,
    line: f32,
    /// How much of its way down there is room for.
    down: f32,
    raise: f32,
    next: f32,
    pull: f32,
    climbs: f32,
    /// The line holds; it was let go.
    held: bool,
    loose: bool,
    still: f32,
    jumped: bool,
    /// Seconds since something was in its way, and since it is out of the game's hands.
    struck: f32,
    aloft: f32,
    /// On a wall: which of the eight ways it crawls (None: it waits), as the server was told, and which hand is on the right for the camera.
    crawls: Option<u8>,
    hand: f32,
}

/// What the player wants: which way (none: nowhere), what the stick says (to the right, ahead), which way the camera looks and how steep, and whether
/// it boosts.
#[derive(Clone, Copy, Debug)]
struct Wants {
    way: Option<f32>,
    stick: [f32; 2],
    looks: f32,
    steep: f32,
    boosts: bool,
}

fn around(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

impl Swing {
    fn new(body: usize, at: Vector, speed: Vector, yaw: f32) -> Self {
        Self {
            body, at, phase: Phase::Falls, time: 0., which: 0, many: 0, speed, yaw, turns: 0., fast: 0., line: 0., down: 1., raise: 0., next: 0., pull: FALLS[0] * M, climbs: 0., held: false, loose: false, still: 0.,
            jumped: false, struck: 9., aloft: 0., crawls: None, hand: 1.,
        }
    }

    fn ahead(&self) -> Vector {
        [self.yaw.cos(), self.yaw.sin(), 0.]
    }

    /// The hand of this swing is the right one.
    fn right(&self) -> bool {
        self.which % 2 == 0
    }

    fn level(&self) -> f32 {
        self.speed[0].hypot(self.speed[1])
    }

    /// A line is on its way: which swing, how long the line is, and where it holds.
    fn begins(&mut self, at: Vector, wants: Wants, late: f32, city: Option<&City>) -> (Vector, bool) {
        let had = self.level() / M;
        self.which = if self.many == 0 { self.which } else { (self.which + 1) % TIMES.len() };
        (self.phase, self.time, self.held, self.loose) = (Phase::Swings, late, false, false);
        let most = FAST[2] * if wants.boosts { BOOSTS } else { 1. };
        self.fast = (FAST[0] + FAST[1] * self.many as f32).max(had * 1.04).min(most);
        self.many += 1;
        if self.many == 1 {
            if let Some(way) = wants.way {
                self.yaw = way;
            }
            self.pull = FALLS[0] * M;
        }
        let [holds, _] = TIMES[self.which];
        self.line = self.fast * holds / path(1.)[0] * M;
        // Where it will be as the line takes it.
        let soon = SHOOTS - late;
        let from = [at[0] + self.speed[0] * soon, at[1] + self.speed[1] * soon, at[2] + self.speed[2] * soon - self.pull * soon * soon / 2.];
        self.sticks(from, city)
    }

    /// Where a web holds on: on a wall if there is one about where it should be, on that hand's side first. Or up in the sky.
    fn sticks(&self, from: Vector, city: Option<&City>) -> (Vector, bool) {
        let (ahead, hand) = (self.ahead(), if self.right() { 1. } else { -1. });
        let aside = [ahead[1] * -hand, ahead[0] * hand, 0.];
        let lean = LEANS[0].to_radians();
        // No deeper than the line swings it is a shorter one that leans more.
        let high = self.line * lean.cos() * flat(self.line).max(0.75);
        let there = plus(plus(plus(from, ahead, self.line * lean.sin()), aside, 0.30 * self.line), [0., 0., 1.], high);
        let wall = |from: Vector, to: Vector| {
            if walls::known() {
                return unsafe { walls::cast(from, to, 0.) }.filter(|hit| hit.way[2].abs() < 0.6).map(|hit| hit.at);
            }
            match city?.meets(from, to) {
                Some(Met::Wall(at)) => Some(at),
                _ => None,
            }
        };
        let start = plus(from, [0., 0., 1.], high * 0.4);
        let far = |at: &Vector| (at[0] - from[0]).hypot(at[1] - from[1]) > 0.35 * self.line;
        wall(start, there).filter(far).or_else(|| wall(there, plus(there, aside, 38. * M))).or_else(|| wall(there, plus(there, aside, -38. * M))).map_or((plus(there, plus(there, from, -1.), 0.5), false), |at| (at, true))
    }

    /// The line takes the weight: how high it has to be lifted so that nothing is in its way down there.
    fn takes(&mut self, at: Vector, floor: impl Fn(Vector) -> Option<f32>, tops: Option<f32>, wants: Wants) {
        let [_, whole] = TIMES[self.which];
        self.held = true;
        self.climbs = climbs(wants.steep);
        // Over the roofs there is nothing to hold on to.
        if tops.is_some_and(|tops| at[2] > tops + 2. * M) {
            self.climbs = self.climbs.min(-4.);
        }
        let deep = flat(self.line) * self.line;
        // Low over the street it goes nearly level first, and up from there.
        let (low, ahead) = ([LOWEST, path(LOWEST)[1]], self.ahead());
        let under = |share: f32| { let there = plus(at, ahead, path(share)[0] * self.line); floor([there[0], there[1], at[2] + 3. * M]) };
        let room = under(low[0]).map_or(f32::MAX, |ground| at[2] - ground - CLEAR * M);
        self.down = (room / (-low[1] * deep)).clamp(0., 1.);
        self.raise = (2..=10).filter_map(|n| {
            let share = n as f32 / 10.;
            Some((under(share)? + 0.7 * CLEAR * M - (at[2] + self.high(share) * deep + self.climbs * M * share * TIMES[self.which][0])) / soft(share / 0.45))
        }).fold(0., f32::max).min(45. * M);
        self.next = at[2] + self.raise - (1. - self.down) * low[1] * deep * 0.9 + self.climbs * M * whole;
    }

    /// How high it is at a share of its time on the line, as `path` says, but only as deep as there is room.
    fn high(&self, share: f32) -> f32 {
        let (low, z) = (path(LOWEST)[1], path(share)[1]);
        if share < LOWEST { z * self.down } else { z - low * (1. - self.down) }
    }

    /// Turns toward where the player wants to go, never at once.
    fn steers(&mut self, wants: Wants, most: f32, seconds: f32) {
        let want = wants.way.map_or(0., |way| (around(way - self.yaw) * 3.5).clamp(-most.to_radians(), most.to_radians()));
        self.turns += (want - self.turns) * (1. - (-9. * seconds).exp());
        let by = self.turns * seconds;
        self.yaw = around(self.yaw + by);
        let (s, c) = by.sin_cos();
        let [x, y, z] = self.speed;
        self.speed = [x * c - y * s, x * s + y * c, z];
    }

    /// How it goes on for so many seconds on a line or between two. True: the line just let go.
    fn swings(&mut self, seconds: f32, wants: Wants) -> bool {
        let [holds, _] = TIMES[self.which];
        let on = |time: f32| (time - SHOOTS) / holds;
        let before = on(self.time);
        self.time += seconds;
        let now = on(self.time);
        self.steers(wants, TURNS[usize::from(!self.held)], seconds);
        let ahead = self.ahead();
        // What it has at the end it keeps: the last bit of the way is shorter than a picture.
        if self.held && before < 1. && now >= 1. {
            return true;
        }
        if self.held && before < 1. {
            let (a, b) = (before.max(0.), now);
            let forward = (path(b)[0] - path(a)[0]) * self.line / seconds;
            let up = ((self.high(b) - self.high(a)) * self.line * flat(self.line) + self.raise * (soft(now / 0.45) - soft(before / 0.45))) / seconds + self.climbs * M;
            let to = [ahead[0] * forward, ahead[1] * forward, up];
            // The line gives a little before it has all of the weight.
            let much = 1. - (-seconds * (5. + 60. * soft(now / 0.16))).exp();
            self.speed = std::array::from_fn(|n| self.speed[n] + (to[n] - self.speed[n]) * much);
            return false;
        }
        // Up, and down to where the next line takes it.
        self.speed[2] -= self.pull * seconds;
        let fast = self.fast * M * 0.96;
        let to = self.level() + (fast - self.level()) * (1. - (-3.5 * seconds).exp());
        if self.held {
            (self.speed[0], self.speed[1]) = (ahead[0] * to, ahead[1] * to);
        }
        false
    }

    /// The hand lets go, with the next line to come: what has to pull for it to be as high again by then.
    fn lets_go(&mut self, at: Vector) {
        let [holds, whole] = TIMES[self.which];
        let gap = whole - holds;
        self.loose = true;
        self.pull = (2. * (self.speed[2] * gap - (self.next - at[2])) / gap / gap).clamp(9. * M, 62. * M);
    }

    /// In the air with nothing to come.
    fn falls(&mut self, seconds: f32, wants: Wants) {
        self.steers(wants, TURNS[1], seconds);
        let dives = if wants.way.is_some() && wants.steep < -0.6 { 1.5 } else { 1. };
        self.speed[2] = (self.speed[2] - FALLS[0] * M * dives * seconds).max(-FALLS[1] * M * dives);
        let level = self.level();
        let to = if wants.way.is_some() { level.max(13. * M) } else { level * 0.25 };
        let fast = level + (to - level) * (1. - (-1.4 * seconds).exp());
        let ahead = self.ahead();
        (self.speed[0], self.speed[1]) = (ahead[0] * fast, ahead[1] * fast);
    }

    /// On a wall: how far it goes to the right and up in this picture.
    fn crawls(&mut self, way: Vector, wants: Wants, seconds: f32) -> [f32; 2] {
        let right = crawl::right(way);
        // What is right for the camera is right for it, as long as the camera looks at the wall or from it.
        let side = -wants.looks.sin() * right[0] + wants.looks.cos() * right[1];
        if side.abs() > 0.35 {
            self.hand = side.signum();
        }
        let pushes = if wants.way.is_some() && self.struck > 0.24 { wants.stick } else { [0.; 2] };
        let (aside, high) = (pushes[0] * self.hand, pushes[1]);
        let long = aside.hypot(high);
        let goes = crawl::which(aside, high, self.crawls);
        if goes != self.crawls && (goes.is_some() || self.still > 0.10) {
            self.crawls = goes;
            say(json!({"do": "web-crawl", "to": goes}));
        }
        let much = if goes.is_some() { crawl::FAST * size() * seconds / long * long.min(1.) } else { 0. };
        [aside * much, high * much]
    }

    /// It looks at a wall that looks that way.
    fn faces(&mut self, way: Vector, seconds: f32) {
        self.yaw = around(self.yaw + around((-way[1]).atan2(-way[0]) - self.yaw) * (1. - (-13. * seconds).exp()));
    }

    /// It takes hold of a wall.
    fn holds(&mut self, way: Vector) {
        (self.phase, self.speed, self.struck, self.crawls, self.many) = (Phase::Crawls(way), [0.; 3], 0., None, 0);
        self.hand = 1.;
    }

    /// On its line head down: it swings out there.
    fn hangs(&mut self, at: Vector, under: Vector, seconds: f32) {
        for n in 0..3 {
            let (fast, dies) = if n == 2 { (4.2, 0.55) } else { (1.9, 0.5) };
            self.speed[n] += (fast * fast * (under[n] - at[n]) - 2. * dies * fast * self.speed[n]) * seconds;
        }
    }
}

/// Meters a second it goes up, for how steep the camera looks.
fn climbs(steep: f32) -> f32 {
    if steep > 0.05 { ((steep - 0.05) * 24.).min(15.) } else if steep < -0.42 { ((steep + 0.42) * 22.).max(-12.) } else { 0. }
}

unsafe fn wants(way: usize) -> Wants {
    let (aside, ahead) = (read::<f32>(way, ASIDE), read::<f32>(way, AHEAD));
    // Its own way knows no controller while another one is in use, so this one is asked.
    let controller = read::<usize>(way, inside::CONTROLLER);
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, inside::CAMERA) };
    let looks: Vector = if camera == 0 { [0.; 3] } else { read(camera, inside::FORWARD) };
    let pushed = aside.hypot(ahead) > 0.25 && !hooks::OPEN.load(Relaxed);
    Wants { stick: [aside, ahead], looks: looks[1].atan2(looks[0]), way: (pushed && looks[0].hypot(looks[1]) > 0.02).then(|| around(looks[1].atan2(looks[0]) + aside.atan2(ahead))), steep: looks[2], boosts: read::<u32>(way, SWITCHES) & 2 != 0 || crate::force::boosts() }
}

/// Puts the body on by so much, as far as nothing is in the way, and along what is.
pub unsafe fn goes(body: usize, at: Vector, by: Vector) -> (Vector, walls::Met) {
    let (to, met) = walls::slides(at, by, |from, to, wide| walls::cast(from, to, wide));
    // The game's own move, or the camera stays behind: nothing of the houses is in its way.
    if !things::shift(body, plus(to, at, -1.)) {
        things::place_at(body, to);
    }
    (read(body, PLACE), met)
}

/// The body is the game's again.
unsafe fn ends(body: usize, how: Value) {
    GOES_ON.store(false, Relaxed);
    CRAWLING.store(false, Relaxed);
    OVER.store(inside::now(), Relaxed);
    if body != 0 {
        things::aloft(body, false);
    }
    webs::lets_go(0);
    LATCHED.store(false, Relaxed);
    if let Ok(mut button) = BUTTON.lock() {
        (button.holds, button.begins, button.tapped) = (false, false, false);
    }
    say(how);
}

/// Once a picture, on the game's own time, for the player's own hero. `way`: how it moves now.
pub unsafe fn tick(way: usize, body: usize, seconds: f32) {
    let (holds, tapped, begins) = BUTTON.lock().map_or((false, false, false), |mut button| (button.holds, std::mem::take(&mut button.tapped), std::mem::take(&mut button.begins)));
    let over = LEAVES_IT.swap(false, Relaxed);
    if over {
        // The game's own change for that key means nothing more.
        PRESSED.store(0, Relaxed);
    }
    let switched = switched() && !over;
    if hook::goes_on() {
        return;
    }
    let Ok(mut state) = STATE.lock() else { return };
    if over && state.take().is_some_and(|swing| { put(body, SPEED, swing.speed); swing.body == body }) {
        ways::log::say("swings no more: the key");
        ends(body, json!({"do": "web-ends"}));
        return;
    }
    // The key swings on and on; pressed again it lets go, and in the air it takes the next web.
    let on_a_web = state.as_ref().is_some_and(|swing| matches!(swing.phase, Phase::Swings | Phase::Hangs(_)));
    let leaves = on_a_web && (switched || tapped && LATCHED.load(Relaxed));
    let begins = begins || switched && !on_a_web;
    if switched || leaves {
        LATCHED.store(!on_a_web, Relaxed);
    }
    let holds = holds || LATCHED.load(Relaxed);
    // Whoever pushes against a wall wants up there.
    let climbs = if state.is_none() && !begins && ON.load(Relaxed) && free() { at_a_wall(way, body) } else { None };
    if state.is_none() && climbs.is_none() && !(begins && ON.load(Relaxed) && free()) {
        if switched {
            LATCHED.store(false, Relaxed);
        }
        return;
    }
    let at: Vector = read(body, PLACE);
    // Somebody took it far away: then it is there.
    let at = state.as_ref().filter(|swing| swing.body == body && long(plus(swing.at, at, -1.)) < 60. * M).map_or(at, |swing| swing.at);
    if state.as_ref().is_some_and(|swing| swing.body != body) || !ON.load(Relaxed) || crate::toss::goes_on() || crate::carried::goes_on() || crate::water::wet() {
        let same = state.take().is_some_and(|swing| swing.body == body);
        ends(if same { body } else { 0 }, json!({"do": "web-ends"}));
        return;
    }
    // The game moves a hero more than once in a picture: each time it would put it back, and on its feet.
    if state.is_some() {
        things::aloft(body, true);
        put(body, SPEED, [0f32; 3]);
        things::place_at(body, at);
        if seconds <= 0. {
            return;
        }
    }
    let seconds = seconds.clamp(0.001, 0.1);
    let map = crate::weather::map();
    let Ok(city) = CITY.lock() else { return };
    let city = city.as_ref().filter(|city| city.0 == map).map(|city| &city.1);
    let stood = ways::stood_at();
    let sea = crate::water::level(at);
    let map_says = |at: Vector| city.and_then(|city| city.under(at)).or_else(|| stood.filter(|low| sea.is_none() && *low < at[2] && at[2] - low < 90. * M)).map_or(sea, |low| Some(sea.map_or(low, |sea| sea.max(low))));
    let floor = |at: Vector| walls::under(at, 150. * M).map(|low| sea.map_or(low, |sea| sea.max(low))).or_else(|| map_says(at));
    let wants = wants(way);
    let first = state.is_none();
    let swing = state.get_or_insert_with(|| {
        if let Some(wall) = climbs {
            let mut swing = Swing::new(body, at, [0.; 3], (-wall[1]).atan2(-wall[0]));
            swing.holds(wall);
            inside::end_move(body);
            return swing;
        }
        let mut speed: Vector = read(body, SPEED);
        let mut looks = (read::<i32>(body, inside::YAW) & 0xffff) as f32 / 65536. * std::f32::consts::TAU;
        let middle = plus(at, [0., 0., 1.], 95.);
        let wall = walls::cast(middle, plus(middle, [looks.cos(), looks.sin(), 0.], 130.), 30.).filter(|hit| hit.way[2].abs() < 0.6);
        if let Some(hit) = wall {
            // Off a wall it pushes away from it.
            looks = hit.way[1].atan2(hit.way[0]);
            speed = [hit.way[0] * 7. * M, hit.way[1] * 7. * M, 8. * M];
        } else if ways::on_the_ground() {
            // Off it goes: a leap, and the web is there.
            speed[2] = speed[2].max(11. * M);
        }
        Swing::new(body, read(body, PLACE), speed, if speed[0].hypot(speed[1]) > 200. { speed[1].atan2(speed[0]) } else { looks })
    });
    if first {
        GOES_ON.store(true, Relaxed);
        // It may look like somebody else by now.
        static ASKED: AtomicU64 = AtomicU64::new(0);
        if inside::now() > ASKED.load(Relaxed) + 4000 {
            ASKED.store(inside::now(), Relaxed);
            if let Some(size) = webs::size(body) {
                SIZE.store((size * 100.).round() as u64, Relaxed);
                ways::log::say(&format!("its size is {size:.2}"));
            }
        }
        ways::log::say(&format!("{} from {at:?}", if climbs.is_some() { "crawls" } else { "swings" }));
        if climbs.is_some() {
            say(json!({"do": "web-wall"}));
        }
    }
    swing.aloft += seconds;
    swing.still = if wants.way.is_some() { 0. } else { swing.still + seconds };
    let shoots = |swing: &mut Swing, late: f32| {
        let (top, wall) = swing.begins(at, wants, late, city);
        webs::shoots(0, u8::from(!swing.right()), top, wall);
        say(json!({"do": "web-swing", "which": swing.which, "top": top.map(|part| part / M), "wall": wall}));
        ways::log::say(&format!("web {} to {top:?}, wall {wall}, {} m/s, line {} m", swing.which, swing.fast, swing.line / M));
    };
    if let (Phase::Crawls(wall), true) = (swing.phase, begins) {
        // Off it goes, backward, and a web takes it from there.
        swing.speed = [wall[0] * 7. * M, wall[1] * 7. * M, 8. * M];
        swing.yaw = wall[1].atan2(wall[0]);
    }
    if first && climbs.is_none() || begins && !matches!(swing.phase, Phase::Swings | Phase::Rounds(..)) {
        if !first && swing.phase != Phase::Falls {
            swing.many = 0;
        }
        shoots(swing, -LATE);
    }
    let mut free_fall = false;
    match swing.phase {
        Phase::Swings => {
            if !swing.held && swing.time + seconds >= SHOOTS {
                let tops = city.and_then(|city| city.tops(at, 90. * M));
                swing.takes(at, floor, tops, wants);
                crate::sound::plays(crate::sound::AIRS, (0.14 + 0.011 * swing.fast).min(0.7), 0.);
            }
            let whole = TIMES[swing.which][1];
            if swing.swings(seconds, wants) && !swing.loose {
                swing.lets_go(at);
                webs::lets_go(0);
                say(json!({"do": "web-free"}));
            }
            if !holds && swing.time > SHOOTS * 0.5 || leaves {
                free_fall = true;
            } else if swing.loose && swing.still > STAYS && swing.speed[2] < 9. * M {
                // Nobody wants on: it stays there, on a line straight up.
                let under = plus(at, [swing.speed[0], swing.speed[1], 0.], 0.22);
                swing.phase = Phase::Hangs([under[0], under[1], at[2] - 1.2 * M]);
                let top = [under[0], under[1], at[2] + 42. * M];
                webs::hangs(0, top);
                say(json!({"do": "web-hang", "top": top.map(|part| part / M)}));
            } else if swing.time >= whole - LATE {
                shoots(swing, -LATE);
            }
        }
        Phase::Falls => {
            if tapped && !swing.jumped {
                swing.jumped = true;
                swing.speed[2] = swing.speed[2].max(0.) + 11.5 * M;
            }
            swing.falls(seconds, wants);
        }
        Phase::Crawls(wall) => {
            let goes = swing.crawls(wall, wants, seconds);
            swing.faces(wall, seconds);
            swing.speed = [0.; 3];
            match crawl::step(at, wall, goes, size(), |from, to, wide| walls::cast(from, to, wide)) {
                crawl::Step::On(to, looks) => {
                    swing.phase = Phase::Crawls(looks);
                    swing.speed = plus(to, at, -1.).map(|part| part / seconds);
                }
                crawl::Step::Around(over, to, looks) => (swing.phase, swing.time) = (Phase::Rounds(at, Some(over), to, looks), 0.),
                crawl::Step::Over(to) => {
                    (swing.phase, swing.time) = (Phase::Rounds(at, None, to, wall), 0.);
                    say(json!({"do": "web-vault"}));
                }
                crawl::Step::Gone => free_fall = true,
            }
            if tapped && matches!(swing.phase, Phase::Crawls(_)) {
                // A hop: up the wall, where it takes hold again, or off it.
                let off = if swing.crawls.is_some_and(|way| matches!(way, 7 | 0 | 1)) { 0.4 } else { HOPS[1] };
                free_fall = true;
                swing.speed = [wall[0] * off * M, wall[1] * off * M, if off < 1. { HOPS[0] } else { 6. } * M];
                if off > 1. {
                    swing.yaw = wall[1].atan2(wall[0]);
                }
            }
            if free_fall {
                (swing.aloft, swing.held) = (0., false);
            }
        }
        Phase::Rounds(from, over, to, looks) => {
            swing.time += seconds;
            let share = swing.time / ROUNDS[usize::from(over.is_none())];
            let there = over.map_or_else(|| crawl::over(from, to, share.min(1.)), |over| crawl::around(from, over, to, soft(share)));
            swing.faces(looks, seconds);
            swing.speed = plus(there, at, -1.).map(|part| part / seconds);
            if share >= 1. && over.is_some() {
                swing.phase = Phase::Crawls(looks);
            }
        }
        Phase::Hangs(under) => {
            swing.hangs(at, under, seconds);
            free_fall = tapped || leaves;
            if !free_fall && swing.still == 0. {
                // On again, wherever the player wants to go.
                LATCHED.store(true, Relaxed);
                shoots(swing, -LATE);
            }
        }
    }
    if free_fall {
        let push = if swing.held && !swing.loose { 5. * M } else { 0. };
        (swing.phase, swing.jumped) = (Phase::Falls, false);
        swing.speed[2] += push;
        webs::lets_go(0);
        say(json!({"do": "web-air"}));
    }
    things::aloft(body, true);
    put(body, SPEED, [0f32; 3]);
    CRAWLING.store(matches!(swing.phase, Phase::Crawls(_) | Phase::Rounds(..)), Relaxed);
    let by = swing.speed.map(|part| part * seconds);
    if let Phase::Rounds(_, over, to, _) = swing.phase {
        // Nothing is in its way there: that was looked at before.
        if !things::shift(body, by) {
            things::place_at(body, plus(at, by, 1.));
        }
        swing.at = plus(at, by, 1.);
        let ahead = swing.ahead();
        things::faces(body, [ahead[0], ahead[1]]);
        if over.is_none() && swing.time >= ROUNDS[1] {
            ways::log::say(&format!("over the edge, {to:?}"));
            *state = None;
            ends(body, json!({"do": "web-lands"}));
        }
        return;
    }
    let (mut now, met) = goes(body, at, by);
    let level = swing.level().max(1.);
    // Head on it is over; along it the hero swings on.
    let wall = met.wall.is_some_and(|way| (swing.speed[0] * way[0] + swing.speed[1] * way[1]) / level < -HEAD_ON || swing.phase == Phase::Falls && level < 6. * M);
    let crawls = matches!(swing.phase, Phase::Crawls(_));
    if let Some(way) = met.wall.filter(|_| !wall && !crawls) {
        let into = swing.speed[0] * way[0] + swing.speed[1] * way[1];
        let along = [swing.speed[0] - into * way[0] * 1.15, swing.speed[1] - into * way[1] * 1.15];
        (swing.speed[0], swing.speed[1]) = (along[0], along[1]);
        swing.yaw = along[1].atan2(along[0]);
        swing.turns = 0.;
    }
    if !matches!(swing.phase, Phase::Hangs(_)) {
        let ahead = swing.ahead();
        things::faces(body, [ahead[0], ahead[1]]);
    }
    let mut ground = met.ground;
    // Whatever the game has there that holds nobody: the street is where the map of the city says, and nobody gets under it.
    if let Some(low) = city.and_then(|city| city.lowest(now)).filter(|low| sea.is_none() && now[2] < low - 1.5 * M && walls::under(now, 60. * M).is_none()) {
        now[2] = low + 0.3 * M;
        things::place_at(body, now);
        ground = true;
        ways::log::say(&format!("under the street at {now:?}: put on it"));
    }
    if std::env::var_os("DCUO_LOG").is_some() {
        static SAID: AtomicU64 = AtomicU64::new(0);
        let wanted = long(swing.speed) * seconds;
        let came = long(plus(now, at, -1.));
        let inside = city.is_some_and(|city| city.within(now));
        if came < 0.8 * wanted || wall || inside && inside::now() > SAID.load(Relaxed) + 200 {
            SAID.store(inside::now(), Relaxed);
            ways::log::say(&format!("TRY at {:.0} {:.0} {:.0}: wanted {wanted:.0}, came {came:.0}, wall {wall}, ground {ground}, in a house {inside}, top {:?}, met {met:?}", now[0], now[1], now[2], city.and_then(|city| city.tops(now, 1.))));
        }
    }
    swing.at = now;
    swing.struck = if wall { 0. } else { swing.struck + seconds };
    let fell = swing.speed[2];
    if crawls {
        if ground && fell < -1. && swing.crawls.is_some() {
            *state = None;
            ends(body, json!({"do": "web-lands"}));
        }
        return;
    }
    if ground && swing.held && !swing.loose && swing.phase == Phase::Swings {
        // Over the ground on a line it is lifted on.
        swing.speed[2] = swing.speed[2].max(1.5 * M);
    } else if ground && swing.phase != Phase::Swings || ground && swing.loose {
        ways::log::say(&format!("lands at {now:?}, {} m/s down", -fell / M));
        let runs = wants.way.is_some();
        *state = None;
        ends(body, json!({"do": "web-lands", "hard": fell < -27. * M, "runs": runs}));
        return;
    } else if met.roof && fell > 0. {
        // Something is over it.
        swing.speed[2] = 0.;
    }
    if wall && !matches!(swing.phase, Phase::Hangs(_)) && swing.aloft > 0.25 {
        let looks = met.wall.and_then(|way| crawl::holds(now, way, size(), |from, to, wide| walls::cast(from, to, wide)));
        ways::log::say(&format!("at a wall, {now:?}, {looks:?}"));
        webs::lets_go(0);
        LATCHED.store(false, Relaxed);
        match looks {
            // It takes hold, and gives in a little.
            Some(looks) => {
                swing.holds(looks);
                say(json!({"do": "web-wall"}));
            }
            // A lamp, a pole: it drops down from that.
            None => {
                (swing.phase, swing.jumped, swing.aloft) = (Phase::Falls, false, 0.);
                swing.speed = [swing.speed[0] * -0.2, swing.speed[1] * -0.2, swing.speed[2].min(0.)];
                say(json!({"do": "web-air"}));
            }
        }
        return;
    }
    if stood.is_some_and(|low| now[2] < low - 400. * M) {
        *state = None;
        ends(body, json!({"do": "web-ends"}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON_AHEAD: Wants = Wants { way: Some(0.), stick: [0., 1.], looks: 0., steep: 0., boosts: false };

    /// So many seconds of it, with the button held, over flat ground. Every picture: where it is, and which swing it is in.
    fn goes_for(seconds: f32, wants: Wants, high: f32) -> Vec<(Vector, usize)> {
        let (mut swing, mut at, mut out) = (Swing::new(1, [0.; 3], [500., 0., 0.], 0.), [0., 0., high * M], Vec::new());
        swing.begins(at, wants, -LATE, None);
        for _ in 0..(seconds * 60.) as usize {
            if !swing.held && swing.time + 1. / 60. >= SHOOTS {
                swing.takes(at, |_| Some(0.), None, wants);
            }
            if swing.swings(1. / 60., wants) && !swing.loose {
                swing.lets_go(at);
            }
            if swing.time >= TIMES[swing.which][1] - LATE {
                swing.begins(at, wants, -LATE, None);
            }
            at = plus(at, swing.speed, 1. / 60.);
            if std::env::var_os("DCUO_SEE").is_some() { println!("{:.2} {} t {:.2} z {:.2} vz {:.1} held {} loose {} down {:.2} raise {:.1} next {:.1} pull {:.0} line {:.0} fast {:.0}", out.len() as f32 / 60., swing.which, swing.time, at[2] / M, swing.speed[2] / M, swing.held, swing.loose, swing.down, swing.raise / M, swing.next / M, swing.pull / M, swing.line / M, swing.fast); }
            out.push((at, swing.which));
        }
        out
    }

    #[test]
    fn it_swings_on_and_on_over_the_street() {
        for high in [3., 30.] {
            let way = goes_for(20., ON_AHEAD, high);
            let low = way.iter().map(|one| one.0[2]).fold(f32::MAX, f32::min) / M;
            let top = way.iter().map(|one| one.0[2]).fold(0., f32::max) / M;
            assert!(low > 1.5 && top < high + 32., "from {high}: {low} to {top}");
            // All four of them, and it gets faster.
            assert!((0..4).all(|n| way.iter().any(|one| one.1 == n)));
            let fast = |from: usize, to: usize| (way[to].0[0] - way[from].0[0]) / M / (to - from) as f32 * 60.;
            assert!(fast(60, 300) > 20. && (36. ..52.).contains(&fast(800, 1190)), "{} {}", fast(60, 300), fast(800, 1190));
            // Nothing jerks: no more than thirteen times its weight from one picture to the next.
            let speeds: Vec<Vector> = way.windows(2).map(|two| plus(two[1].0, two[0].0, -1.).map(|part| part * 60.)).collect();
            let most = speeds.windows(2).skip(30).map(|two| long(plus(two[1], two[0], -1.)) * 60. / 981.).fold(0., f32::max);
            assert!(most < 22., "{most}");
        }
    }

    #[test]
    fn the_lowest_point_is_where_it_says() {
        let low = (0..=1000).map(|n| n as f32 / 1000.).min_by(|a, b| path(*a)[1].total_cmp(&path(*b)[1])).unwrap();
        assert!((low - LOWEST).abs() < 0.002, "{low}");
    }

    #[test]
    fn on_a_wall_it_goes_where_the_stick_says() {
        let mut swing = Swing::new(1, [0.; 3], [0.; 3], 0.);
        // The wall looks back along x, and so does nobody else: the camera looks at it.
        let wall = [-1., 0., 0.];
        swing.holds(wall);
        let pushed = |stick: [f32; 2], looks: f32| Wants { way: Some(0.), stick, looks, steep: 0., boosts: false };
        assert_eq!(swing.crawls(wall, pushed([0., 1.], 0.), 0.1), [0., 0.]);
        swing.struck = 1.;
        let [aside, high] = swing.crawls(wall, pushed([0., 1.], 0.), 0.1);
        assert!(aside == 0. && (high - crawl::FAST / 10.).abs() < 0.1 && swing.crawls == Some(0));
        let [aside, high] = swing.crawls(wall, pushed([1., 0.], 0.), 0.1);
        assert!(aside > 20. && high == 0. && swing.crawls == Some(2));
        // From the other side it is the other way round, and along the wall it stays as it was.
        assert!(swing.crawls(wall, pushed([1., 0.], 3.1), 0.1)[0] < -20.);
        assert!(swing.crawls(wall, pushed([1., 0.], 1.57), 0.1)[0] < -20.);
        let text = OUT.lock().unwrap().iter().map(|one| one["to"].to_string()).collect::<Vec<_>>();
        assert!(text.len() >= 3, "{text:?}");
    }

    #[test]
    fn it_climbs_where_the_camera_looks_up_and_turns_with_the_stick() {
        let way = goes_for(12., Wants { steep: 0.6, ..ON_AHEAD }, 30.);
        assert!(way.last().unwrap().0[2] > 80. * M, "{:?}", way.last());
        let way = goes_for(6., Wants { way: Some(1.5), ..ON_AHEAD }, 30.);
        let (a, b) = (way[300].0, way[359].0);
        assert!(((b[1] - a[1]).atan2(b[0] - a[0]) - 1.5).abs() < 0.1);
    }

    #[test]
    fn a_web_holds_on_to_the_wall_on_its_side() {
        // A street along x, sixty meters wide, with houses fifty meters high on both sides.
        let high: Vec<i16> = (0..100).flat_map(|k: i32| (0..200).map(move |_| if (40..60).contains(&k) { 0 } else { 500 })).collect();
        let city = City::read(&json!([-20, -50, 200, high])).unwrap();
        let mut swing = Swing::new(1, [0.; 3], [2000., 0., 0.], 0.);
        for _ in 0..4 {
            let (top, wall) = swing.begins([0., 0., 1500.], ON_AHEAD, -LATE, Some(&city));
            assert!(wall && top[0] > 1000. && top[2] > 2500., "{top:?}");
            // The right hand is on the right, where the game has y to the right of x.
            assert_eq!(top[1] > 0., swing.right(), "{top:?}");
        }
    }

    #[test]
    fn a_tap_jumps_and_a_press_swings() {
        let new = || Button { down: [false; 2], by: 0, since: 0., press: Press::None, holds: false, tapped: false, begins: false };
        // On the ground the game jumps; held on it swings.
        let mut button = new();
        assert_eq!(button.see(0, true, 0., false, true, false), Some(true));
        assert_eq!(button.see(0, true, 0.2, false, false, true), Some(true));
        assert_eq!(button.see(0, true, 0.4, false, false, true), Some(false));
        assert!(button.holds && button.begins);
        assert_eq!(button.see(0, false, 1., true, false, false), Some(false));
        assert!(!button.holds && button.press == Press::None);
        // In the air a short one is the second jump.
        let mut button = new();
        assert_eq!(button.see(1, true, 0., false, false, true), Some(false));
        assert_eq!(button.see(1, false, 0.08, false, false, true), Some(true));
        assert_eq!(button.see(1, false, 0.12, false, false, true), Some(true));
        assert_eq!(button.see(1, false, 0.30, false, false, true), Some(false));
        assert_eq!(button.see(1, false, 0.32, false, false, true), None);
        assert!(!button.holds && !button.begins && !button.tapped);
    }

    #[test]
    fn the_times_are_those_of_the_clips() {
        let said: Value = serde_json::from_str(&std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world/roles.json")).unwrap()).unwrap();
        let web = said["moves"].as_array().unwrap().iter().find(|group| group[0] == "Web").unwrap()[1].as_array().unwrap();
        for (one, [_, whole]) in web.iter().zip(TIMES) {
            assert!((one["first"][1].as_f64().unwrap() as f32 - whole).abs() < 0.04, "{one}");
        }
    }
}
