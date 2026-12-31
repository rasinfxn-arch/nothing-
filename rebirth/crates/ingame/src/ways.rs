//! Every way to move the game has: on foot, flying, skimming, super speed, acrobatics. Each is a class of its own with a table of
//! the same shape, so what is wanted of all of them is put into the same places of each.
//!
//! `inside` does the flying. Here is the rest of the player's own hero:
//! - on foot it looks where the camera looks and walks any way ("omni"); holding the button for the boost is a sprint there.
//! - super speed is as fast as the player picked, and its boost is faster still. The game works both out from the pace on
//!   foot and never asks for the pace of travelling, which is the one the server can change.
//! - acrobatics only has its second jump while it is switched on, and the game switches it off with every map and every
//!   fight. Jumping switches it on.
use crate::inside::{self, put, read, AHEAD, ASIDE, CAMERA, CONTROLLER, FORWARD, LOOKS_NOW, OWN_WAY, PAWN, PHYSICS, SWITCHES, WAY_NOW};
use crate::{hooks, things, smash, toss};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

pub const FLIGHT: usize = 0x1da_31d8;
pub const ACROBATICS: usize = 0x1da_4d00;
pub const SUPER_SPEED: usize = 0x1db_2188;
pub const ON_FOOT: usize = 0x1db_2720;
/// How a hero with powers moves while its own way is switched off, and how anybody does who can't do more here.
const PLAIN: [usize; 2] = [0x1da_47a0, 0x1db_2c78];

/// The places in every table: what goes on every picture, and where the hero turns to. (0x350 looks like how fast it is, and only counts
/// until it runs.)
const TICKS: usize = 0x4e0;
const TURNS: usize = 0x3e0;
/// How fast super speed is, on the ground and off it: the hero gets the smaller one. The game looks when the hero starts to
/// run, to boost, or stops.
const PACES: ([usize; 2], usize) = ([0x3f8, 0x400], 0xc8_0730);
/// How much the camera turns: the same function for all of them.
const STEERS: (usize, usize) = (0x340, 0xc6_93c0);
/// A table, and what has to be at those two places in it.
struct Table(usize, [usize; 2]);
const TABLES: [Table; 12] = [
    Table(FLIGHT, [0xc7_5c30, 0xc6_b540]), Table(0x1da_3760, [0xc7_5c30, 0xc6_b540]), Table(0x1da_3ce8, [0xc6_9110, 0xc6_b540]), Table(0x1da_4248, [0xc6_9110, 0xc6_b540]),
    Table(PLAIN[0], [0xc6_9110, 0xc6_b540]), Table(ACROBATICS, [0xc6_5c70, 0xc6_b540]), Table(0x1db_16c8, [0xc6_9110, 0xc6_b540]), Table(0x1db_1c28, [0xc6_9110, 0xc8_1f20]),
    Table(SUPER_SPEED, [0xc8_07f0, 0xc6_b540]), Table(ON_FOOT, [0xc6_9110, 0xc6_b540]), Table(PLAIN[1], [0xc6_9110, 0xc6_b540]), Table(0x1db_31d8, [0xc7_9600, 0xc6_b540]),
];

/// The game boosts, in the switches of a way.
const BOOSTS: u32 = 2;
/// A sprint on foot, a walk like anybody's, and what the boost of super speed is on top of the pace the player picked.
const SPRINT: f32 = 1.6;
const SUPER_BOOST: f32 = 1.7;

/// On foot the hero looks where the camera does.
pub static WALKS: AtomicBool = AtomicBool::new(true);
static BASE: AtomicUsize = AtomicUsize::new(0);
/// How many times as fast as DCUO's own the player wants to get around, as the server says.
static PACE: AtomicU32 = AtomicU32::new(0x3f80_0000);
static SPRINTS: AtomicBool = AtomicBool::new(false);
/// The hero walks instead of running: the player's switch.
pub static STROLLS: AtomicBool = AtomicBool::new(false);
/// How fast that is, as a share of a run: every way to walk has its own.
static STROLL: AtomicU32 = AtomicU32::new(0x3e8a_3d71);
/// The way the player's hero is in now: its table; and when that was seen.
static NOW: AtomicUsize = AtomicUsize::new(0);
static BODY: AtomicUsize = AtomicUsize::new(0);
static OWN: AtomicUsize = AtomicUsize::new(0);
static SEEN: AtomicU64 = AtomicU64::new(0);

/// Whether the game is as it was read. The places `inside` changes are looked at there.
pub unsafe fn fits(base: usize) -> bool {
    TABLES.iter().all(|Table(table, there)| [TICKS, TURNS].iter().zip(there).all(|(place, there)| read::<usize>(base + table, *place) == base + there) && read::<usize>(base + table, STEERS.0) == base + STEERS.1)
        && PLAIN.iter().all(|table| STRIDES.iter().all(|(place, there)| read::<usize>(base + table, *place) == base + there))
        && PACES.0.iter().all(|place| read::<usize>(base + SUPER_SPEED, *place) == base + PACES.1)
}

pub unsafe fn install(base: usize) {
    BASE.store(base, Relaxed);
    for place in PACES.0 {
        hooks::write((base + SUPER_SPEED + place) as *mut usize, paces as *const () as usize);
    }
    for Table(table, _) in TABLES {
        hooks::write((base + table + TICKS) as *mut usize, ticks as *const () as usize);
        if PLAIN.contains(&table) {
            hooks::write((base + table + TURNS) as *mut usize, turns as *const () as usize);
            hooks::write((base + table + STEERS.0) as *mut usize, steers as *const () as usize);
            hooks::write((base + table + STRIDES[0].0) as *mut usize, strides as *const () as usize);
            hooks::write((base + table + STRIDES[1].0) as *mut usize, strides_in_the_air as *const () as usize);
        }
    }
}

/// The table of a way, and the game's own function for one of the two places.
unsafe fn of(way: usize, place: usize) -> Option<(usize, usize)> {
    let there = read::<usize>(way, 0).wrapping_sub(BASE.load(Relaxed));
    TABLES.iter().find(|one| one.0 == there).map(|one| (one.0, BASE.load(Relaxed) + one.1[place]))
}

/// The hero holds a pose, as the server says; and it walked off in the middle of one, which the server is told once.
static POSES: AtomicBool = AtomicBool::new(false);
static WALKED_OFF: AtomicBool = AtomicBool::new(false);

pub fn poses(yes: bool) {
    if !WALKED_OFF.load(Relaxed) {
        POSES.store(yes, Relaxed);
    }
}

pub fn walked_off() -> bool {
    WALKED_OFF.swap(false, Relaxed)
}

pub fn strolling(share: f32) {
    STROLL.store(share.clamp(0.05, 0.35).to_bits(), Relaxed);
}

/// What the server said about the player's pace.
pub fn told(pace: f32) {
    PACE.store(pace.clamp(1., 10.).to_bits(), Relaxed);
}

/// The way belongs to the player at this computer, and is the one in use.
unsafe fn is_mine(way: usize) -> bool {
    let (body, controller) = (read::<usize>(way, PAWN), read::<usize>(way, CONTROLLER));
    body != 0 && controller != 0 && read::<usize>(controller, CAMERA) != 0 && read::<usize>(body, WAY_NOW) == way
}

unsafe extern "system" fn ticks(way: usize, seconds: f32) {
    let Some((table, run)) = of(way, 0) else { return };
    if is_mine(way) {
        // Before anybody moves on: all is still as it was in the last picture.
        crate::board::tick(read::<usize>(way, PAWN));
    }
    std::mem::transmute::<usize, unsafe extern "system" fn(usize, f32)>(run)(way, seconds);
    if is_mine(way) {
        let body = read::<usize>(way, PAWN);
        BODY.store(body, Relaxed);
        NOW.store(table, Relaxed);
        let own = read::<usize>(body, OWN_WAY);
        let kind = if own == 0 { 0 } else { of(own, 0).map_or(0, |one| one.0) };
        OWN.store(kind, Relaxed);
        if kind == FLIGHT {
            inside::see(own);
        }
        SEEN.store(inside::now(), Relaxed);
        keeps_pace(way, table, body, seconds);
        ends_at_last(body, seconds);
        sprint(way, table);
        let on_foot = PLAIN.contains(&table) && WALKS.load(Relaxed);
        STANDS.store(read::<u8>(body, PHYSICS) == 1, Relaxed);
        let slides = inside::now() < SLIDES.load(Relaxed);
        walk(body, if on_foot { stride(read(way, ASIDE), read(way, AHEAD), SPRINTS.load(Relaxed), STROLLS.load(Relaxed).then(|| f32::from_bits(STROLL.load(Relaxed)))) * if slides { SLIDE } else { 1. } } else { 1. });
        comes_down(body, table);
        dives(body, table, seconds, read::<f32>(way, ASIDE).abs() + read::<f32>(way, AHEAD).abs() > 0.3);
        // Whoever holds a pose and walks off is done with it.
        if POSES.load(Relaxed) && !things::leaves(false) && !crate::carried::goes_on() && (read::<f32>(way, ASIDE).abs() + read::<f32>(way, AHEAD).abs() > 0.3 || read::<u8>(body, PHYSICS) == 2) {
            POSES.store(false, Relaxed);
            WALKED_OFF.store(true, Relaxed);
            inside::end_move(body);
        }
        things::tick(body, seconds);
        crate::embers::tick(seconds);
        crate::camera::tick();
        if !toss::goes_on() && !smash::goes_on() {
            crate::space::flies(body, table == FLIGHT);
        }
        crate::carried::tick(body, seconds);
        toss::tick(body, seconds);
        smash::tick(body, seconds);
    }
    log::note(way, table, seconds);
}

/// Holding the button for the boost on foot makes DCUO's hero run on by itself, with nobody steering it. Here it sprints, for
/// as long as it is told to go anywhere.
unsafe fn sprint(way: usize, table: usize) {
    if !PLAIN.contains(&table) {
        SPRINTS.store(false, Relaxed);
        return;
    }
    let switches: u32 = read(way, SWITCHES);
    if switches & BOOSTS != 0 {
        put(way, SWITCHES, switches & !BOOSTS);
        SPRINTS.store(true, Relaxed);
    } else if read::<f32>(way, ASIDE).abs() + read::<f32>(way, AHEAD).abs() < 0.2 {
        SPRINTS.store(false, Relaxed);
    }
}

/// The same two places for one on foot.
const STRIDES: [(usize, usize); 2] = [(0x3f8, 0xc7_a070), (0x400, 0x2a_bbc0)];
/// What makes the game look at them again: who somebody is in the world, by the number in its body, and the function that works
/// out its speeds.
const NUMBER: usize = 0x68;
const WORLD: usize = 0xc9_ec10;
const SOMEBODY: usize = 0xc9_f990;
const AGAIN: usize = 0xc0_95e0;
/// How many times as fast as usual the hero walks now.
static STRIDE: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// How many times as fast as usual somebody walks that way: aside and back slower than ahead, as in Zenith City. A sprint is
/// only one ahead.
fn stride(aside: f32, ahead: f32, sprints: bool, strolls: Option<f32>) -> f32 {
    let all = aside.hypot(ahead);
    if all < 0.05 {
        return strolls.unwrap_or(1.);
    }
    let along = ahead / all;
    let (slow, fast) = if along >= 0. { (0.78, 1.) } else { (0.78, 0.66) };
    let way = slow + (fast - slow) * along * along;
    way * strolls.unwrap_or(if sprints && along > 0.6 { SPRINT } else { 1. })
}

/// In a way: how much of its speed for travelling the hero has (the rest is how fast it runs), and how much it is to have. Whoever
/// attacks or is hit gets none, until DCUO has seen some quiet seconds.
const SHARE: usize = 0x128;
const SHARE_WANTED: usize = 0x12c;
/// Back to all of it within a fifth of a second.
const COMES_BACK: f32 = 5.;

/// How much of it there is after so many seconds, once nothing holds the hero any more.
fn back_to_speed(share: f32, seconds: f32) -> f32 {
    (share.max(0.) + COMES_BACK * seconds.clamp(0., 0.1)).min(1.)
}

/// What ends a fight for somebody, as DCUO does it for some moves of its own: the place in a body's table, and what has to be there.
/// The stance goes, the weapon with it, and its ways to move are free again.
const ENDS_FIGHT: (usize, usize) = (0xde0, 0xa9_3de0);

unsafe fn leaves_fight(body: usize) {
    if read::<u32>(body, inside::TRUTHS) & inside::IN_COMBAT == 0 {
        return;
    }
    let end = read::<usize>(read::<usize>(body, 0), ENDS_FIGHT.0);
    if end == BASE.load(Relaxed) + ENDS_FIGHT.1 {
        std::mem::transmute::<usize, unsafe extern "system" fn(usize, u32, u32)>(end)(body, 1, 0);
    }
}

/// A fight doesn't slow the hero's own way to move, nor does it fly or run like a fighter: as soon as it is off again after a blow of
/// its own or somebody else's, everything is as before. Only during one, and while it is stunned or thrown, DCUO's own rules hold.
/// Who stays where it is keeps its stance.
unsafe fn keeps_pace(way: usize, table: usize, body: usize, seconds: f32) {
    if PLAIN.contains(&table) || table == ON_FOOT || read::<usize>(body, OWN_WAY) != way || inside::doing(body) != inside::NO_MOVE || toss::goes_on() {
        return;
    }
    if read::<f32>(way, ASIDE).abs() + read::<f32>(way, AHEAD).abs() < 0.3 && read::<u32>(way, SWITCHES) & BOOSTS == 0 {
        return;
    }
    leaves_fight(body);
    let share: f32 = read(way, SHARE);
    put(way, SHARE_WANTED, 1f32);
    if share < 1. {
        put(way, SHARE, back_to_speed(share, seconds));
        works_out(body);
    }
}

/// The moves of the server's own powers, by their numbers, and the longest any of them takes. One that goes on hangs: its animation
/// is not there, or whatever was to end it never came. Then what burns with it would burn until the next map.
const OUR_POWERS: std::ops::Range<u32> = 1_980_000_000..1_981_000_000;
const LONGEST: f32 = 9.;

unsafe fn ends_at_last(body: usize, seconds: f32) {
    static SINCE: Mutex<(u32, f32)> = Mutex::new((inside::NO_MOVE, 0.));
    let Ok(mut since) = SINCE.lock() else { return };
    let now = inside::doing(body);
    *since = if since.0 == now { (now, since.1 + seconds) } else { (now, 0.) };
    if OUR_POWERS.contains(&now) && since.1 > LONGEST {
        log::say(&format!("the move {now} hangs"));
        inside::end_move(body);
        since.1 = 0.;
    }
}

/// The hero is so many times as fast on foot from now on.
unsafe fn walk(body: usize, times: f32) {
    if (f32::from_bits(STRIDE.load(Relaxed)) - times).abs() < 0.02 {
        return;
    }
    STRIDE.store(times.to_bits(), Relaxed);
    works_out(body);
}

/// The game works out the hero's speeds once more.
unsafe fn works_out(body: usize) {
    let base = BASE.load(Relaxed);
    let world = std::mem::transmute::<usize, unsafe extern "system" fn() -> usize>(base + WORLD)();
    if world != 0 {
        let who = std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize) -> usize>(base + SOMEBODY)(world, body + NUMBER);
        if who != 0 {
            std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(base + AGAIN)(who);
        }
    }
}

unsafe fn on_foot_is(place: usize, way: usize) -> f32 {
    let usual = std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> f32>(BASE.load(Relaxed) + STRIDES[place].1)(way);
    if is_mine(way) { usual * f32::from_bits(STRIDE.load(Relaxed)) } else { usual }
}

unsafe extern "system" fn strides(way: usize) -> f32 {
    on_foot_is(0, way)
}

unsafe extern "system" fn strides_in_the_air(way: usize) -> f32 {
    on_foot_is(1, way)
}

unsafe extern "system" fn paces(way: usize) -> f32 {
    let usual = std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> f32>(BASE.load(Relaxed) + PACES.1)(way);
    if !is_mine(way) {
        return usual;
    }
    usual * f32::from_bits(PACE.load(Relaxed)) * if read::<u32>(way, SWITCHES) & BOOSTS != 0 { SUPER_BOOST } else { 1. }
}

/// Where the hero looks by now while it walks any way.
static FACING: Mutex<Option<[f32; 3]>> = Mutex::new(None);

/// Which way a hero turns that walks: DCUO turns it to where it goes. Here its body looks where the camera does, and it goes
/// where it is told all the same.
unsafe extern "system" fn turns(way: usize, seconds: f32) {
    let Some((table, run)) = of(way, 1) else { return };
    std::mem::transmute::<usize, unsafe extern "system" fn(usize, f32)>(run)(way, seconds);
    if !PLAIN.contains(&table) || !is_mine(way) {
        return;
    }
    let Ok(mut facing) = FACING.lock() else { return };
    let camera = read::<usize>(read::<usize>(way, CONTROLLER), CAMERA);
    if !WALKS.load(Relaxed) || read::<u8>(read::<usize>(way, PAWN), PHYSICS) != 1 {
        *facing = None;
        return;
    }
    let goes = read::<f32>(way, ASIDE).abs() + read::<f32>(way, AHEAD).abs() > 0.12;
    // Standing still it keeps looking where it did.
    if !goes {
        *facing = None;
        return;
    }
    let seen: [f32; 3] = read(camera, FORWARD);
    let from = facing.unwrap_or(read(way, LOOKS_NOW));
    let to = if seen.iter().all(|part| part.is_finite()) && seen[0].hypot(seen[1]) > 0.02 { [seen[0], seen[1], 0.] } else { from };
    let new = inside::turned([from[0], from[1], 0.], to, seconds);
    *facing = Some(new);
    put(way, LOOKS_NOW, new);
}

/// With a controller DCUO turns the camera along while the hero walks aside. Here only the player does (`inside::steers`).
unsafe extern "system" fn steers(way: usize) -> f32 {
    let run = std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> f32>(BASE.load(Relaxed) + STEERS.1);
    if !WALKS.load(Relaxed) || !is_mine(way) {
        return run(way);
    }
    let aside: f32 = read(way, ASIDE);
    put(way, ASIDE, 0f32);
    let turn = run(way);
    put(way, ASIDE, aside);
    turn
}

/// Coming down from flying. DCUO has no move for that, only for falling from high up; the server plays the one the player picked.
struct Down {
    /// When it stopped flying, and the highest it has been lately.
    since: Option<u64>,
    high: f32,
    low_at: u64,
}

/// It has to come down this far (in the game's units, centimeters) for it to be a landing, and after falling for so long the
/// game's own landing plays, which is the same move (`tools/roles.py`). In milliseconds.
const DOWN: f32 = 140.;
const FALLS: u64 = 1150;
static LANDED: AtomicBool = AtomicBool::new(false);

impl Down {
    const NEW: Down = Down { since: None, high: f32::MIN, low_at: 0 };

    /// One picture: whether it flies, whether it stands, how high it is, and the time. True: it landed.
    fn see(&mut self, flies: bool, stands: bool, high: f32, now: u64) -> bool {
        // What counts is how high it was in the last second or so.
        if high > self.high || now - self.low_at > 1200 {
            (self.high, self.low_at) = (high, now);
        }
        if flies {
            self.since = None;
            self.low_at = self.low_at.max(1);
            return false;
        }
        let since = *self.since.get_or_insert(now);
        if !stands || since == 0 {
            return false;
        }
        // Once for every flight.
        self.since = Some(0);
        self.high - high > DOWN && now - since < FALLS
    }
}

unsafe fn comes_down(body: usize, table: usize) {
    static STATE: Mutex<Down> = Mutex::new(Down { since: Some(0), ..Down::NEW });
    let place: [f32; 3] = read(body, inside::PLACE);
    if STATE.lock().is_ok_and(|mut state| state.see(table == FLIGHT, read::<u8>(body, PHYSICS) == 1, place[2], inside::now())) {
        LANDED.store(true, Relaxed);
    }
}

/// Diving into the ground: so fast it has to be in all, and downwards, in the game's units a second; and not again for so many
/// milliseconds.
const DIVES: (f32, f32) = (2600., 1500.);
const DIVES_AGAIN: u64 = 1300;
/// So long it has to fly before that: whoever begins to fly while it falls is stopped just as suddenly, up in the air.
const FLOWN: u64 = 500;
/// So fast a fall has to be for the ground to break under it.
const DROPS: f32 = 4200.;
/// How fast it was, in thousandths of a meter a second; 0: it was not. And whether the hero is to stop flying now.
static CRASHED: AtomicU32 = AtomicU32::new(0);
static STOPS: AtomicBool = AtomicBool::new(false);

/// One picture of flying: how fast it went in the last one, and in this. How fast it hit the ground, if it did: nobody can stop going
/// down that suddenly by turning.
fn dive(before: [f32; 3], now: [f32; 3]) -> Option<f32> {
    let fast = before.iter().map(|part| part * part).sum::<f32>().sqrt();
    (fast > DIVES.0 && before[2] < -DIVES.1 && now[2] > before[2] * 0.4).then_some(fast)
}

/// `wants`: somebody wants it to go on. Whoever lets go at full speed stops as suddenly as at a wall.
unsafe fn dives(body: usize, table: usize, seconds: f32, wants: bool) {
    static BEFORE: Mutex<([f32; 3], u64, u64)> = Mutex::new(([0.; 3], 0, 0));
    if seconds <= 0. || toss::goes_on() || smash::goes_on() {
        return;
    }
    let Ok(mut before) = BEFORE.lock() else { return };
    let speed: [f32; 3] = read(body, inside::SPEED);
    // Whoever stops flying up in the air just falls.
    let flies = table == FLIGHT;
    let now = inside::now();
    let flown = now > before.2 + FLOWN;
    let hit = dive(before.0, speed).filter(|_| now > before.1 + DIVES_AGAIN && flown && (flies || read::<u8>(body, PHYSICS) == 1));
    // Whoever falls that far hits the ground as hard, and lands on its feet. The game takes the speed away first, and says a moment
    // later that the hero stands.
    static FELL: Mutex<(f32, u64)> = Mutex::new((0., 0));
    let Ok(mut fell) = FELL.lock() else { return };
    if !flies && speed[2] < -DROPS {
        *fell = (-speed[2], now);
    }
    if !flies && fell.0 > 0. && now < fell.1 + 200 && read::<u8>(body, PHYSICS) == 1 && now > before.1 + DIVES_AGAIN {
        before.1 = now;
        let fast = std::mem::take(&mut fell.0);
        log::say(&format!("fell to the ground at {:.0} m/s", fast / 100.));
        crate::rush::crash(0.6 * fast / 100.);
        crate::sprites::hits(read(body, inside::PLACE), (fast * 0.11).clamp(400., 900.));
    }
    if hit.is_none() && flies && flown && wants && smash::stopped(before.0, speed) {
        smash::hit(read(body, inside::PLACE), before.0);
    }

    before.0 = speed;
    if !flies {
        before.2 = now;
    }
    if let Some(fast) = hit {
        before.1 = now;
        log::say(&format!("dived into the ground at {:.0} m/s", fast / 100.));
        CRASHED.store((fast * 10.) as u32, Relaxed);
        STOPS.store(table == FLIGHT, Relaxed);
        crate::rush::crash(fast / 100.);
        crate::sprites::hits(read(body, inside::PLACE), (fast * 0.16).clamp(500., 1600.));
    }
}

/// The hero dived into the ground: how fast, in meters a second. Told once.
pub fn crashed() -> Option<f32> {
    Some(CRASHED.swap(0, Relaxed)).filter(|fast| *fast > 0).map(|fast| fast as f32 / 1000.)
}

/// It stands after that. From where the game reads its controller (`inside::toggle_way`).
pub unsafe fn on_the_games_time() {
    if STOPS.swap(false, Relaxed) && flies() {
        inside::toggle_way();
    }
}

/// The hero came down from flying: told once.
pub fn landed() -> bool {
    LANDED.swap(false, Relaxed)
}

/// A slide out of a sprint: how much faster it is and how long that lasts, in milliseconds; until when the last one does; and
/// whether the hero stands on something.
const SLIDE: f32 = 1.3;
const SLIDE_TAKES: u64 = 700;
static SLIDES: AtomicU64 = AtomicU64::new(0);
static STANDS: AtomicBool = AtomicBool::new(false);

/// The button that opens doors was pressed with none near. True: the hero sprints, and slides now.
pub fn slides() -> bool {
    let now = inside::now();
    if !sprints() || !on_foot() || !STANDS.load(Relaxed) || now < SLIDES.load(Relaxed) + 500 {
        return false;
    }
    SLIDES.store(now + SLIDE_TAKES, Relaxed);
    things::tell("slide");
    true
}

fn fresh() -> bool {
    let seen = SEEN.load(Relaxed);
    seen != 0 && inside::now() - seen < 200
}

/// The player's own body, while it is in the world.
pub fn body() -> Option<usize> {
    let body = BODY.load(Relaxed);
    (fresh() && body != 0).then_some(body)
}

/// Whether the hero is on foot, as far as its way to move goes.
pub fn on_foot() -> bool {
    fresh() && PLAIN.contains(&NOW.load(Relaxed))
}

/// Flying is switched on.
pub fn flies() -> bool {
    fresh() && NOW.load(Relaxed) == FLIGHT
}

pub fn sprints() -> bool {
    fresh() && SPRINTS.load(Relaxed)
}

/// Super speed is on.
pub fn super_speed() -> bool {
    fresh() && NOW.load(Relaxed) == SUPER_SPEED
}

/// Acrobatics is what this hero has, and it is switched off.
pub fn sleeps() -> bool {
    fresh() && OWN.load(Relaxed) == ACROBATICS && NOW.load(Relaxed) != ACROBATICS
}

/// For checks, with DCUO_LOG set to a file: what the player's hero does, picture by picture.
pub mod log {
    use crate::inside::{read, CAMERA, CONTROLLER, MOVES, MOVE_NOW, PAWN, PHYSICS, PLACE, SPEED, YAW};
    use std::io::Write;
    use std::sync::{LazyLock, Mutex};
    use std::time::Instant;

    static FILE: LazyLock<Option<Mutex<std::io::BufWriter<std::fs::File>>>> = LazyLock::new(|| Some(Mutex::new(std::io::BufWriter::new(std::fs::File::create(std::env::var_os("DCUO_LOG")?).ok()?))));
    static BEGAN: LazyLock<Instant> = LazyLock::new(Instant::now);

    pub fn on() -> bool {
        FILE.is_some()
    }

    /// A line of somebody else's.
    pub fn say(what: &str) {
        if let Some(Ok(mut file)) = FILE.as_ref().map(|file| file.lock()) {
            let _ = writeln!(file, "# {:.3} {what}", BEGAN.elapsed().as_secs_f32());
        }
    }

    pub unsafe fn note(way: usize, table: usize, seconds: f32) {
        let Some(file) = &*FILE else { return };
        let (body, controller) = (read::<usize>(way, PAWN), read::<usize>(way, CONTROLLER));
        if body == 0 || controller == 0 || read::<usize>(controller, CAMERA) == 0 {
            return;
        }
        let (place, speed): ([f32; 3], [f32; 3]) = (read(body, PLACE), read(body, SPEED));
        let manager = read::<usize>(body, MOVES);
        let doing = if manager == 0 { u32::MAX } else { read::<u32>(manager, MOVE_NOW) };
        if let Ok(mut file) = file.lock() {
            let _ = writeln!(file, "{:.3} {table:x} {way:x} on {} dt {seconds:.4} at {:.0} {:.0} {:.0} goes {:.0} {:.0} {:.0} yaw {} aside {:.2} ahead {:.2} switches {:x} jumps {} of {} acro {:x} does {doing} truths {:x} {:x} {:x} share {:.2}",
                BEGAN.elapsed().as_secs_f32(), read::<u8>(body, PHYSICS), place[0], place[1], place[2], speed[0], speed[1], speed[2], read::<i32>(body, YAW) & 0xffff, read::<f32>(way, 0x5c), read::<f32>(way, 0x60),
                read::<u32>(way, 0x7c), read::<i32>(way, 0x9c), read::<i32>(way, 0x1a8), read::<u32>(way, 0x1b0), read::<u32>(body, 0x560), read::<u32>(body, 0x564), read::<u32>(body, 0x568), read::<f32>(way, super::SHARE));
            let _ = file.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_a_blow_it_is_soon_as_fast_as_before() {
        let mut share = 0.;
        let mut pictures = 0;
        while share < 1. {
            share = back_to_speed(share, 1. / 60.);
            pictures += 1;
        }
        assert!((10..=13).contains(&pictures), "{pictures}");
        assert_eq!(back_to_speed(0.9, 5.), 1.);
    }

    #[test]
    fn it_walks_slower_aside_and_back() {
        assert_eq!((stride(0., 1., false, None), stride(1., 0., false, None), stride(0., -1., false, None)), (1., 0.78, 0.66));
        // A sprint is ahead, or nearly; and who strolls does not sprint.
        assert_eq!((stride(0., 1., true, None), stride(1., 0., true, None)), (SPRINT, 0.78));
        assert!(stride(0.4, 0.9, true, None) > 1.4 && stride(0., 1., true, Some(0.27)) < 0.3);
        assert_eq!(stride(0., 0., true, None), 1.);
    }

    #[test]
    fn a_dive_ends_in_the_ground() {
        // Seventy meters a second, steeply down, and then along the ground or not at all.
        assert_eq!(dive([5000., 0., -4900.], [5000., 0., 0.]).map(|fast| fast as i32), Some(7000));
        assert!(dive([0., 0., -6000.], [0., 0., 0.]).is_some());
        // Pulling up, flying low over the ground, and coming down gently are none.
        assert!(dive([5000., 0., -4900.], [5600., 0., -4000.]).is_none() && dive([6000., 0., -300.], [6000., 0., 0.]).is_none() && dive([0., 0., -1600.], [0., 0., 0.]).is_none());
    }

    #[test]
    fn coming_down_from_flying_is_a_landing() {
        let run = |steps: &[(bool, bool, f32, u64)]| {
            let mut down = Down { since: Some(0), ..Down::NEW };
            steps.iter().filter(|one| down.see(one.0, one.1, one.2, one.3)).count()
        };
        // Flying down onto the ground, and letting go three meters up.
        assert_eq!(run(&[(true, false, 900., 10), (true, false, 500., 200), (false, false, 260., 400), (false, true, 240., 420), (false, true, 240., 440)]), 1);
        assert_eq!(run(&[(true, false, 300., 10), (false, false, 300., 30), (false, false, 100., 500), (false, true, 0., 700)]), 1);
        // Stopping where it hovers over the ground is none, nor is a jump; from high up the game's own plays.
        assert_eq!(run(&[(true, false, 20., 10), (true, false, 20., 3000), (false, true, 5., 3100)]), 0);
        assert_eq!(run(&[(false, true, 0., 10), (false, false, 330., 500), (false, true, 0., 900)]), 0);
        assert_eq!(run(&[(true, false, 9000., 10), (false, false, 9000., 30), (false, false, 100., 2400), (false, true, 0., 2500)]), 0);
    }
}
