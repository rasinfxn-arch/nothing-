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
use crate::{force, hooks, launch, ram, things, smash, toss};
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
/// How fast it is, in the game's units a second, and when it stood on something last.
static FAST: AtomicU32 = AtomicU32::new(0);
static STOOD: AtomicU64 = AtomicU64::new(0);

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
        crate::webs::tick(read::<usize>(way, PAWN));
        crate::shape::tick(read::<usize>(way, PAWN));
    }
    // In the Speed Force the hero runs on. Off after gathering it runs ahead also when nobody pushes; and while it gathers it goes nowhere.
    let mine = is_mine(way);
    let on = mine && (leads(way) || force::by_itself());
    let still = mine && !on && launch::gathers();
    let told = |yes: bool| {
        if on {
            put(way, AHEAD, 1f32);
        } else if yes {
            put(way, AHEAD, 0f32);
            put(way, ASIDE, 0f32);
        }
    };
    // While the camera goes around by itself the hero stands still: what is pushed moves the camera.
    let free = mine && !on && crate::view::is_free() && !crate::scene::rides();
    let held = || -> [f32; 2] { [read(way, ASIDE), read(way, AHEAD)] };
    let mut pushed = held();
    told(still || free);
    std::mem::transmute::<usize, unsafe extern "system" fn(usize, f32)>(run)(way, seconds);
    if held() != [0.; 2] || !free {
        pushed = held();
    }
    told(still || free);
    if still {
        pushed = [0.; 2];
    }
    if is_mine(way) {
        let body = read::<usize>(way, PAWN);
        let speed: [f32; 3] = read(body, inside::SPEED);
        FAST.store(speed.iter().map(|part| part * part).sum::<f32>().sqrt().to_bits(), Relaxed);
        // Whatever move it gathered with is over now.
        if force::waits() || force::has_just_launched() {
            inside::end_move(body);
        }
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
        IN_THE_AIR.store(read::<u8>(body, PHYSICS) == 2, Relaxed);
        if STANDS.load(Relaxed) {
            STOOD.store(inside::now(), Relaxed);
            STOOD_AT.store(read::<[f32; 3]>(body, inside::PLACE)[2].to_bits(), Relaxed);
        }
        let slides = inside::now() < SLIDES.load(Relaxed);
        walk(body, if on_foot { stride(read(way, ASIDE), read(way, AHEAD), SPRINTS.load(Relaxed), STROLLS.load(Relaxed).then(|| f32::from_bits(STROLL.load(Relaxed)))) * if slides { SLIDE } else { 1. } } else { 1. });
        // Past the limit of super speed that changes all the time.
        static ASKED: AtomicU32 = AtomicU32::new(0);
        if table == SUPER_SPEED && ASKED.swap(force::asked(), Relaxed) != force::asked() {
            works_out(body);
        }
        if table == SUPER_SPEED {
            let pushed = read::<f32>(way, ASIDE).abs() + read::<f32>(way, AHEAD).abs() > 0.3;
            force::goes(pushed, seconds);
            past_the_limit(body, seconds, pushed);
        } else if table == FLIGHT {
            boosts(body, seconds, read::<f32>(way, ASIDE).abs() + read::<f32>(way, AHEAD).abs() > 0.3);
        } else if let Ok(mut was) = WAS.lock() {
            *was = None;
        }
        comes_down(body, table);
        dives(body, table, seconds, read::<f32>(way, ASIDE).abs() + read::<f32>(way, AHEAD).abs() > 0.3);
        // Whoever holds a pose and walks off is done with it.
        if POSES.load(Relaxed) && !crate::scene::rides() && !crate::view::is_free() && !things::leaves(false) && !crate::carried::goes_on() && !crate::swing::goes_on() && !crate::swing::is_just_over() && (read::<f32>(way, ASIDE).abs() + read::<f32>(way, AHEAD).abs() > 0.3 || read::<u8>(body, PHYSICS) == 2) {
            POSES.store(false, Relaxed);
            WALKED_OFF.store(true, Relaxed);
            inside::end_move(body);
        }
        things::tick(body, seconds);
        crate::embers::tick(seconds);
        crate::bottles::tick(seconds);
        crate::camera::tick(way, body, seconds);
        if !toss::goes_on() && !smash::goes_on() {
            crate::space::flies(body, table == FLIGHT);
        }
        crate::water::tick(body, table == FLIGHT, seconds);
        crate::duel::tick(way, body, table == FLIGHT, seconds);
        crate::carried::tick(body, seconds);
        toss::tick(body, seconds);
        smash::tick(body, seconds);
        ram::tick(way, body, table == FLIGHT, seconds);
        let loose = !toss::goes_on() && !smash::goes_on() && !crate::carried::goes_on() && !ram::hangs() && !crate::swing::goes_on() && !crate::water::wet() && !crate::scene::rides();
        crate::firm::tick(body, seconds, loose);
        crate::swing::tick(way, body, seconds);
        crate::hook::tick(way, body, seconds);
        crate::wrecks::tick(body, seconds, !toss::goes_on() && !smash::goes_on());
        crate::scene::tick(way, body, seconds, if free { pushed } else { held() });
        if free {
            put(way, ASIDE, pushed[0]);
            put(way, AHEAD, pushed[1]);
        }
        crate::follow::mine(body, crate::swing::goes_on() || crate::scene::rides());
        does(body);
        crate::follow::tick(body);
        let busy = toss::goes_on() || smash::goes_on() || crate::carried::goes_on() || ram::holds() || ram::hangs() || crate::water::wet() || crate::hooks::OPEN.load(Relaxed) || crate::social::holds().is_some() || inside::doing(body) != inside::NO_MOVE || POSES.load(Relaxed)
            || crate::swing::goes_on() || crate::swing::is_just_over() || crate::scene::rides() || crate::scene::edits() || crate::view::is_free();
        crate::unstick::tick(body, table == FLIGHT, busy, seconds);
        crate::pond::tick(body, seconds);
    } else {
        crate::follow::again(read::<usize>(way, PAWN));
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
/// Who stays where it is keeps its stance. In a fight in the air it stays one, and is only as fast as is good for that (`duel`).
unsafe fn keeps_pace(way: usize, table: usize, body: usize, seconds: f32) {
    if PLAIN.contains(&table) || table == ON_FOOT || read::<usize>(body, OWN_WAY) != way || inside::doing(body) != inside::NO_MOVE || toss::goes_on() {
        return;
    }
    if read::<f32>(way, ASIDE).abs() + read::<f32>(way, AHEAD).abs() < 0.3 && read::<u32>(way, SWITCHES) & BOOSTS == 0 {
        return;
    }
    let duel = if table == FLIGHT { crate::duel::share() } else { None };
    let share: f32 = read(way, SHARE);
    if let Some(fine) = duel {
        put(way, SHARE_WANTED, fine);
        if (share - fine).abs() > 0.01 {
            put(way, SHARE, share + (fine - share).clamp(-COMES_BACK * seconds, COMES_BACK * seconds));
            works_out(body);
        }
        return;
    }
    leaves_fight(body);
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

/// The hero is told to go ahead although nobody pushes: off after gathering (`launch`), and when the boost of flying is held in the air
/// without a direction.
unsafe fn leads(way: usize) -> bool {
    static LEADS: AtomicBool = AtomicBool::new(false);
    let led = LEADS.load(Relaxed);
    let (aside, ahead): (f32, f32) = (read(way, ASIDE), read(way, AHEAD));
    // What stands there ahead may be ours.
    let pushed = aside.abs() > 0.3 || ahead.abs() > 0.3 && !led || ahead < -0.3;
    let leads = !pushed && (force::launches() || force::boosts_ahead() && (led || f32::from_bits(FAST.load(Relaxed)) < 400.));
    LEADS.store(leads, Relaxed);
    if led && !leads && !hooks::goes_keys() {
        put(way, AHEAD, 0f32);
    }
    leads
}

/// Where the hero was at the end of this the last time, and where before it was moved on then.
static WAS: Mutex<Option<([f32; 3], [f32; 3])>> = Mutex::new(None);

/// Again and again the game goes on from where it had the hero itself some pictures ago, as if it had never been moved on since: seen
/// from where it was put, it then went backwards. Going on in that direction (as it was first) made the boost slower than none.
/// `speed` is how the hero really goes. True: it has to be put back to where it was. Not if somebody took it far away.
fn undone(place: [f32; 3], was: ([f32; 3], [f32; 3]), speed: [f32; 3], seconds: f32) -> bool {
    const FAR: f32 = 6000.;
    let long = |v: [f32; 3]| v.iter().map(|part| part * part).sum::<f32>().sqrt();
    let less = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|n| a[n] - b[n]) };
    let (fast, went) = (long(speed), less(place, was.0));
    if !(fast >= 1500. && long(went) < FAR) {
        return false;
    }
    let along = (0..3).map(|n| went[n] * speed[n]).sum::<f32>() / fast;
    // Where it would be if only the last time was forgotten, and if nothing was.
    let from = |start: [f32; 3]| long(std::array::from_fn(|n| place[n] - start[n] - speed[n] * seconds));
    along < -1. || from(was.1) < 0.5 * from(was.0)
}

/// How far the hero came since then, and where it is now: back there, if the game had forgotten that.
unsafe fn put_back(body: usize, place: [f32; 3], was: [f32; 3], undone: bool) -> ([f32; 3], [f32; 3]) {
    let went: [f32; 3] = std::array::from_fn(|n| place[n] - was[n]);
    if !undone {
        return (went, place);
    }
    things::place_at(body, was);
    let there: [f32; 3] = read(body, inside::PLACE);
    force::forgotten(went.iter().map(|part| part * part).sum::<f32>().sqrt());
    (went, there)
}

/// The key that breaks the limit of super speed is held. The game itself lets nobody get over some 82 metres a second and ignores any
/// speed that is written, so what is missing in every picture the hero is moved on: up a bit, ahead, and down again, as over a step.
/// Nothing in the way lets it through. In the Speed Force it runs on the spot.
unsafe fn past_the_limit(body: usize, seconds: f32, wants: bool) {
    let stands = read::<u8>(body, PHYSICS) == 1;
    let place: [f32; 3] = read(body, inside::PLACE);
    let Ok(mut was) = WAS.lock() else { return };
    let before = was.replace((place, place));
    if smash::goes_on() || toss::goes_on() || crate::carried::goes_on() || ram::hangs() {
        return;
    }
    if let Some(there) = force::stays(place, stands) {
        things::place_at(body, there);
        *was = Some((there, there));
        return;
    }
    let speed: [f32; 3] = read(body, inside::SPEED);
    let (Some(wanted), Some(before)) = (force::wants(speed[0].hypot(speed[1])).filter(|_| wants && stands), before) else { return };
    let undone = undone(place, before, [speed[0], speed[1], 0.], seconds);
    let (went, place) = put_back(body, place, before.0, undone);
    let far = went[0].hypot(went[1]);
    // Off after gathering nobody waits for the game to get going: the first steps are ours alone, to where the hero would go.
    let off = force::launches();
    let more = if undone { force::lacks(wanted, seconds) } else if off { force::hurries(wanted, far, seconds) } else { force::misses(wanted, far, seconds) };
    if more < 1. || !far.is_finite() {
        return;
    }
    let fast = speed[0].hypot(speed[1]);
    let way = if undone {
        [speed[0] / fast, speed[1] / fast]
    } else if far > 200. * seconds && went[0] * speed[0] + went[1] * speed[1] >= 0. {
        [went[0] / far, went[1] / far]
    } else {
        let Some(way) = ahead(body) else { return };
        way
    };
    // The ground goes on as it did, up or down.
    let slope = if undone || off && far < 1500. * seconds { 0. } else { (went[2] / far).clamp(-0.7, 0.7) };
    const STEP: f32 = 42.;
    let parts = (more / 90.).ceil().max(1.);
    let part = more / parts;
    for _ in 0..parts as u32 {
        if !things::shift(body, [0., 0., STEP]) {
            // Then it is put there, whatever is on the way.
            things::place_at(body, [place[0] + way[0] * more, place[1] + way[1] * more, place[2] + slope * more + 4.]);
            break;
        }
        things::shift(body, [way[0] * part, way[1] * part, slope * part]);
        things::shift(body, [0., 0., -STEP]);
    }
    let now: [f32; 3] = read(body, inside::PLACE);
    let came = (now[0] - place[0]).hypot(now[1] - place[1]);
    force::moved(wanted, far / seconds.max(0.001), more, came, now[2] - place[2] - slope * more);
    *was = Some((now, place));
    // Before a wall that is over.
    static BUMPS: AtomicU32 = AtomicU32::new(0);
    if !off || came > 0.2 * more {
        BUMPS.store(0, Relaxed);
    } else if BUMPS.fetch_add(1, Relaxed) >= 6 {
        BUMPS.store(0, Relaxed);
        force::blocked();
    }
}

/// Where the camera looks, over the ground.
unsafe fn ahead(body: usize) -> Option<[f32; 2]> {
    let way = read::<usize>(body, WAY_NOW);
    let controller = if way == 0 { 0 } else { read::<usize>(way, CONTROLLER) };
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
    let seen: [f32; 3] = if camera == 0 { return None } else { read(camera, FORWARD) };
    let level = seen[0].hypot(seen[1]);
    (level.is_finite() && level > 0.02).then(|| [seen[0] / level, seen[1] / level])
}

/// The same key while the hero flies: it goes on in the way it goes, up and down as well. What is in the way holds it; over the ground or
/// along a wall it slides.
unsafe fn boosts(body: usize, seconds: f32, pushed: bool) {
    let place: [f32; 3] = read(body, inside::PLACE);
    let Ok(mut was) = WAS.lock() else { return };
    let before = was.replace((place, place));
    if smash::goes_on() || toss::goes_on() || crate::carried::goes_on() || ram::hangs() {
        return;
    }
    let speed: [f32; 3] = read(body, inside::SPEED);
    let long = |v: [f32; 3]| v.iter().map(|part| part * part).sum::<f32>().sqrt();
    // Letting go of the key it still glides out of it; letting go of the direction ends it.
    let (Some(wanted), Some(before)) = (force::wants(long(speed)).filter(|_| pushed), before) else { return };
    let undone = undone(place, before, speed, seconds);
    let (went, place) = put_back(body, place, before.0, undone);
    let far = long(went);
    let more = if undone { force::lacks(wanted, seconds) } else { force::misses(wanted, far, seconds) };
    // Never against the way it goes.
    if more < 1. || !far.is_finite() || !undone && (0..3).map(|n| went[n] * speed[n]).sum::<f32>() < 0. {
        return;
    }
    let mut way = if undone { speed.map(|part| part / long(speed)) } else { went.map(|part| part / far) };
    let up = way[2] * more;
    if way[2] > 0. && crate::space::is_the_end(place[2]) {
        way[2] = 0.;
    }
    let parts = (more / 90.).ceil().max(1.);
    let part = more / parts;
    let mut at = place;
    for _ in 0..parts as u32 {
        if !things::shift(body, way.map(|one| one * part)) {
            return;
        }
        let now: [f32; 3] = read(body, inside::PLACE);
        if long(std::array::from_fn(|n| now[n] - at[n])) < 0.3 * part {
            // Something is there: on along it, if it is the ground or a roof.
            if way[2].abs() < 0.05 || way[0].hypot(way[1]) < 0.3 {
                break;
            }
            way[2] = 0.;
        }
        at = now;
    }
    let now: [f32; 3] = read(body, inside::PLACE);
    force::moved(wanted, far / seconds.max(0.001), more, long(std::array::from_fn(|n| now[n] - place[n])), now[2] - place[2] - up);
    *was = Some((now, place));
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
    let mine = usual * f32::from_bits(PACE.load(Relaxed)) * if read::<u32>(way, SWITCHES) & BOOSTS != 0 { SUPER_BOOST } else { 1. };
    let pace = force::pace(mine);
    if log::on() {
        log::say(&format!("super speed: DCUO's {usual}, with the player's pace {mine}, now {pace}"));
    }
    pace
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

/// So fast the hero has to be for a landing that shows: 40 miles an hour, in the game's units a second.
const SHOWS: f32 = 1788.;

/// Whether a landing now shows: how fast the hero was a moment ago. The game takes the speed away before it says that the hero stands.
fn shows(fast: f32, now: u64, last: &mut u64) -> bool {
    if fast >= SHOWS {
        *last = now;
    }
    *last > 0 && now <= *last + 300
}

unsafe fn comes_down(body: usize, table: usize) {
    static FASTEST: Mutex<u64> = Mutex::new(0);
    let speed: [f32; 3] = read(body, inside::SPEED);
    let fast = speed.iter().map(|part| part * part).sum::<f32>().sqrt();
    let much = FASTEST.lock().is_ok_and(|mut last| shows(fast, inside::now(), &mut last));
    static STATE: Mutex<Down> = Mutex::new(Down { since: Some(0), ..Down::NEW });
    let place: [f32; 3] = read(body, inside::PLACE);
    if STATE.lock().is_ok_and(|mut state| state.see(table == FLIGHT, read::<u8>(body, PHYSICS) == 1, place[2], inside::now())) && much {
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
    if ram::hangs() || crate::swing::goes_on() || crate::water::wet() {
        *before = ([0.; 3], inside::now(), inside::now());
        return;
    }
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
        crate::wrecks::blasts(read(body, inside::PLACE), (fast * 0.10).clamp(300., 900.));
    }
    if hit.is_none() && flies && flown && wants && smash::stopped(before.0, speed, if ram::holds() { ram::HITS } else { smash::HARD }) {
        // With somebody before it that one is smashed into the wall, and the hero stays out of it.
        if !ram::strikes(false) && !crate::wrecks::near(read(body, inside::PLACE)) {
            smash::hit(read(body, inside::PLACE), before.0);
        }
    }

    before.0 = speed;
    if !flies {
        before.2 = now;
    }
    if let Some(fast) = hit.filter(|_| !ram::strikes(true)) {
        before.1 = now;
        log::say(&format!("dived into the ground at {:.0} m/s", fast / 100.));
        CRASHED.store((fast * 10.) as u32, Relaxed);
        STOPS.store(table == FLIGHT, Relaxed);
        crate::rush::crash(fast / 100.);
        crate::sprites::hits(read(body, inside::PLACE), (fast * 0.16).clamp(500., 1600.));
        crate::wrecks::blasts(read(body, inside::PLACE), (fast * 0.15).clamp(400., 1500.));
    }
}

/// The hero dived into the ground: how fast, in meters a second. Told once.
pub fn crashed() -> Option<f32> {
    Some(CRASHED.swap(0, Relaxed)).filter(|fast| *fast > 0).map(|fast| fast as f32 / 1000.)
}

/// It has nothing more to fly for (`ram`).
pub fn stands() {
    STOPS.store(true, Relaxed);
}

/// It stands after that. From where the game reads its controller (`inside::toggle_way`).
pub unsafe fn on_the_games_time() {
    if STOPS.swap(false, Relaxed) && flies() {
        inside::toggle_way();
    }
    crate::water::on_the_games_time();
}

/// The move the hero was in the middle of is over, by its number: told once. The others' games hear how one begins, but not when its button was let go.
pub fn let_go() -> Option<u32> {
    Some(LET_GO.swap(inside::NO_MOVE, Relaxed)).filter(|number| *number != inside::NO_MOVE)
}

static LET_GO: AtomicU32 = AtomicU32::new(inside::NO_MOVE);

/// Once a picture.
unsafe fn does(body: usize) {
    static DOES: AtomicU32 = AtomicU32::new(inside::NO_MOVE);
    let now = inside::doing(body);
    let was = DOES.swap(now, Relaxed);
    if was != now && was != inside::NO_MOVE {
        LET_GO.store(was, Relaxed);
        OVER.store(inside::now(), Relaxed);
    }
    // A move puts it on its guard. If it was in no fight before, it is in none after it: somebody who blocked only blocked.
    static FOUGHT: AtomicBool = AtomicBool::new(false);
    static OVER: AtomicU64 = AtomicU64::new(0);
    if now == inside::NO_MOVE {
        if inside::now() < OVER.load(Relaxed) + 2500 && !FOUGHT.load(Relaxed) {
            inside::calms(body);
        } else {
            FOUGHT.store(inside::fights(body), Relaxed);
        }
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
/// It falls, and how high it stood last.
static IN_THE_AIR: AtomicBool = AtomicBool::new(false);
static STOOD_AT: AtomicU32 = AtomicU32::new(0);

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

/// The hero's own way to get around is flying, whether it is in use or not.
pub fn can_fly() -> bool {
    fresh() && OWN.load(Relaxed) == FLIGHT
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

/// Where the player's hero is, whatever way it gets around.
pub fn place() -> Option<[f32; 3]> {
    body().map(|body| unsafe { read(body, inside::PLACE) })
}

/// Super speed is what this hero has, and it is switched off.
pub fn could_run() -> bool {
    fresh() && OWN.load(Relaxed) == SUPER_SPEED && NOW.load(Relaxed) != SUPER_SPEED
}

/// Whether the hero could take off with super speed from here: it has that, and stands still on the ground. `gathers`: it is already about
/// to, and then a step down ends nothing.
pub fn could_launch(gathers: bool) -> bool {
    let stands = if gathers { inside::now() < STOOD.load(Relaxed) + 700 } else { STANDS.load(Relaxed) && f32::from_bits(FAST.load(Relaxed)) < 250. };
    fresh() && OWN.load(Relaxed) == SUPER_SPEED && stands
}

/// Acrobatics is what this hero has, and it is switched off.
pub fn sleeps() -> bool {
    fresh() && OWN.load(Relaxed) == ACROBATICS && NOW.load(Relaxed) != ACROBATICS
}

/// Acrobatics is what this hero has, switched on or not.
pub fn climbs() -> bool {
    fresh() && OWN.load(Relaxed) == ACROBATICS
}

pub fn on_the_ground() -> bool {
    fresh() && STANDS.load(Relaxed)
}

pub fn falls() -> bool {
    fresh() && IN_THE_AIR.load(Relaxed)
}

/// How high the ground was the hero stood on last.
pub fn stood_at() -> Option<f32> {
    (STOOD.load(Relaxed) != 0).then(|| f32::from_bits(STOOD_AT.load(Relaxed)))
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

    /// Ahead at the game's own 82 metres a second and moved on to 400 miles an hour. Every `every` pictures the game goes on from
    /// where it had the hero `deep` pictures ago, at its own pace, and knows nothing of what happened since. How fast that is.
    fn boosted(every: usize, deep: usize) -> f32 {
        const WANTED: f32 = 17_881.6;
        let (speed, seconds) = ([8136., 0., 0.], 1. / 60.);
        let step = speed[0] * seconds;
        let (mut x, mut all, mut was) = (0f32, vec![0f32], None);
        for n in 1..=240usize {
            x = if n % every == 0 && n > deep { all[n - 1 - deep] + step * deep as f32 } else { x } + step;
            let place = x;
            all.push(place);
            if let Some(before) = was {
                let before: ([f32; 3], [f32; 3]) = before;
                if undone([x, 0., 0.], before, speed, seconds) {
                    x = before.0[0] + force::lacks(WANTED, seconds);
                } else {
                    let went = x - before.0[0];
                    x += went.signum() * force::misses(WANTED, went.abs(), seconds);
                }
            }
            was = Some(([x, 0., 0.], [place, 0., 0.]));
        }
        x / 4. / 44.704
    }

    #[test]
    fn only_a_fast_landing_shows() {
        let mut last = 0;
        // 35 miles an hour, then 45, and a moment after it was stopped; not long after.
        assert!(!shows(1565., 1000, &mut last) && shows(2012., 1100, &mut last) && shows(0., 1300, &mut last) && !shows(0., 1500, &mut last));
    }

    #[test]
    fn a_boost_is_as_fast_as_it_says_whatever_the_game_forgets() {
        for (every, deep) in [(1000, 0), (7, 0), (3, 0), (2, 0), (5, 2), (4, 4), (9, 7)] {
            let mph = boosted(every, deep);
            assert!((mph - 400.).abs() < 10., "every {every}, {deep} deep: {mph}");
        }
        // Whoever stands before a wall was not moved back, and whoever was put somewhere else stays there.
        assert!(!undone([0.; 3], ([0.; 3], [0.; 3]), [8000., 0., 0.], 0.016));
        assert!(!undone([-9000., 0., 0.], ([160., 0., 0.], [0.; 3]), [8000., 0., 0.], 0.016));
    }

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
