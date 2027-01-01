//! The game's own movement, from the inside: which way the hero looks while it flies, what it does with its body then, and
//! whether it stands on the ground.
//!
//! DCUO turns a flying hero to where the stick points; only with a weapon drawn it flies sideways and backwards. Here it
//! looks where the camera looks, and moves any way it likes ("omni", as in Zenith City). The game's functions for that are
//! reached through the tables of its own classes, and every replacement calls the original. All places are those of one
//! version of the game: on any other nothing is touched (`install` says no).
use crate::hooks;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::LazyLock;
use std::time::Instant;
use windows_sys::Win32::System::Diagnostics::Debug::IMAGE_NT_HEADERS64;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemServices::IMAGE_DOS_HEADER;

/// The game this was read in: when it was made, and its size in memory.
const MADE: u32 = 1_796_186_672;
const SIZE: u32 = 36_777_984;

/// The tables of flying as a way to move and of what picks its animations; being on foot has one as well, for checks.
use crate::ways::{self, FLIGHT};
const FLIGHT_MOVES: usize = 0x1d7_7228;
/// The places in them, and the function that has to be there. (Found by counting in the running game which of them it calls:
/// `COUNTED`. Two that look right in the program, 0x3e0 and 0x4e8, are never called for the player.)
/// What sort of way it is: asked for all the time, also while the hero is on foot.
const SORT: (usize, usize) = (0x538, 0x15_2a30);
/// Where the hero looks and which side of it is up, once a picture while it flies.
const LOOKS: (usize, usize) = (0x4f0, 0xc6_f2e0);
/// How much the camera turns by itself or by the player.
const STEERS: (usize, usize) = (0x340, 0xc6_93c0);
const PICKS: (usize, usize) = (0x278, 0xa4_4630);
const RUNNING_MOVES: usize = 0x1d7_5940;
const PICKS_RUNNING: (usize, usize) = (0x278, 0xa4_dac0);
/// What the button for flying does.
const TOGGLE: usize = 0xac_a2c0;

/// In a way to move.
pub const CONTROLLER: usize = 0x64;
pub const PAWN: usize = 0x6c;
pub const SWITCHES: usize = 0x7c;
pub const ASIDE: usize = 0x5c;
pub const AHEAD: usize = 0x60;
/// Where its body looks and which side of it is up. (What `LOOKS` answers is where it flies: that stays the game's.)
pub const LOOKS_NOW: usize = 0xb0;
const UP_NOW: usize = 0xbc;
/// In a controller, and in what its camera sees by.
pub const CAMERA: usize = 0x484;
pub const FORWARD: usize = 0x684;
/// In a body: how it moves (1 walks, 4 flies), its turn, its speed, some truths, and the ways to move it has.
pub const PHYSICS: usize = 0x92;
pub const PLACE: usize = 0xd0;
pub const YAW: usize = 0xe0;
pub const SPEED: usize = 0x1cc;
pub const TRUTHS: usize = 0x564;
pub const IN_COMBAT: u32 = 8;
/// What looks after its moves; in there the one it is in, and in its table the function that ends one.
pub const MOVES: usize = 0x724;
pub const MOVE_NOW: usize = 0x68;
pub const NO_MOVE: u32 = u32::MAX;
const CANCEL: usize = 0x248;
pub const OWN_WAY: usize = 0x7a4;
pub const WAY_NOW: usize = 0x7bc;
/// In what picks the animations: whose it is.
const MESH: usize = 0x80;
const OWNER: usize = 0x74;

pub static OMNI: AtomicBool = AtomicBool::new(true);
static WORKS: AtomicBool = AtomicBool::new(false);
static BASE: AtomicUsize = AtomicUsize::new(0);
/// The player's own body, and when it was seen last.
static BODY: AtomicUsize = AtomicUsize::new(0);
static SEEN: AtomicU64 = AtomicU64::new(0);
static FLIES: AtomicBool = AtomicBool::new(false);
static STANDS: AtomicBool = AtomicBool::new(false);
static SIDEWAYS: AtomicBool = AtomicBool::new(false);
/// The hero boosts, and when that last began or ended.
static BOOSTS: AtomicBool = AtomicBool::new(false);
static CHANGED: AtomicU64 = AtomicU64::new(0);
static CLOCK: LazyLock<Instant> = LazyLock::new(Instant::now);

pub fn now() -> u64 {
    // Never 0: that is "not yet".
    CLOCK.elapsed().as_millis() as u64 + 1
}

/// The game packs its objects: nothing in them stands at an even place.
pub unsafe fn read<T: Copy>(object: usize, place: usize) -> T {
    ((object + place) as *const T).read_unaligned()
}

pub unsafe fn put<T>(object: usize, place: usize, value: T) {
    ((object + place) as *mut T).write_unaligned(value)
}

/// Puts ours into the game's tables. Why not, if it can't.
pub unsafe fn install() -> Result<(), &'static str> {
    let base = GetModuleHandleW(std::ptr::null()) as usize;
    let header = (base + (*(base as *const IMAGE_DOS_HEADER)).e_lfanew as usize) as *const IMAGE_NT_HEADERS64;
    if ((*header).FileHeader.TimeDateStamp, (*header).OptionalHeader.SizeOfImage) != (MADE, SIZE) {
        return Err("another version of the game: it flies and jumps as DCUO does it");
    }
    let places = [(FLIGHT, SORT), (FLIGHT, LOOKS), (FLIGHT, STEERS), (FLIGHT_MOVES, PICKS), (RUNNING_MOVES, PICKS_RUNNING)];
    let ours = [sort as *const () as usize, looks as *const () as usize, steers as *const () as usize, picks as *const () as usize, picks_running as *const () as usize];
    if places.iter().any(|(table, (place, there))| read::<usize>(base + table, *place) != base + there) || !ways::fits(base) {
        return Err("somebody else changed how the game moves");
    }
    BASE.store(base, Relaxed);
    for ((table, (place, _)), ours) in places.iter().zip(ours) {
        hooks::write((base + table + place) as *mut usize, ours);
    }
    ways::install(base);
    WORKS.store(true, Relaxed);
    LazyLock::force(&COUNTED);
    Ok(())
}

/// For checks, with DCUO_COUNT: how often the game calls each function of its tables (flying, on foot). Which one is asked for
/// the hero can't be read from the program alone.
static COUNTED: LazyLock<Option<Vec<(usize, usize, usize)>>> = LazyLock::new(|| unsafe {
    use windows_sys::Win32::System::Memory::{VirtualAlloc, MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE};
    std::env::var_os("DCUO_COUNT")?;
    let base = BASE.load(Relaxed);
    let page = VirtualAlloc(std::ptr::null(), 0x4000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
    let mut all = Vec::new();
    for table in [FLIGHT, 0x1da_47a0] {
        for place in (0x240..0x580).step_by(8) {
            let slot = (base + table + place) as *mut usize;
            // One more to the count, then on to the function itself.
            let (code, count) = (page + all.len() * 32, page + 0x3000 + all.len() * 8);
            let mut bytes = vec![0xf0, 0x48, 0xff, 0x05];
            bytes.extend(((count as i64 - (code as i64 + 8)) as i32).to_le_bytes());
            bytes.extend([0xff, 0x25, 0, 0, 0, 0]);
            bytes.extend((*slot).to_le_bytes());
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), code as *mut u8, bytes.len());
            hooks::write(slot, code);
            all.push((table, place, count));
        }
    }
    Some(all)
});

fn original(place: (usize, usize)) -> usize {
    BASE.load(Relaxed) + place.1
}

/// The game asks what sort of way flying is. It is the hero's way even while it stands: the moment to see how it is.
unsafe extern "system" fn sort(way: usize, how: usize) -> usize {
    see(way);
    std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize) -> usize>(original(SORT))(way, how)
}

/// Looks at the way to fly of the player's own hero. The game asks for it while it draws, and `ways` on every tick: a window behind
/// others draws nothing, and the hero would seem to be gone.
pub unsafe fn see(way: usize) {
    let (body, controller) = (read::<usize>(way, PAWN), read::<usize>(way, CONTROLLER));
    // Only the player at this computer has a camera.
    if body != 0 && controller != 0 && read::<usize>(controller, CAMERA) != 0 && read::<usize>(body, OWN_WAY) == way {
        BODY.store(body, Relaxed);
        FLIES.store(read::<usize>(body, WAY_NOW) == way, Relaxed);
        STANDS.store(read::<u8>(body, PHYSICS) == 1, Relaxed);
        // The key that breaks the limit is a boost as well (`force`).
        let boosts = FLIES.load(Relaxed) && (read::<u32>(way, SWITCHES) & 2 != 0 || crate::force::boosts());
        if BOOSTS.swap(boosts, Relaxed) != boosts {
            CHANGED.store(now(), Relaxed);
        }
        SEEN.store(now(), Relaxed);
        watch::from_now_on(body);
    }
}

/// For checks, with DCUO_WATCH set to a place in the hero ("e0": its turn): who writes there. The processor itself stops at
/// every write, and what was running then is counted.
mod watch {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex, Once};
    use windows_sys::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, RaiseException, RtlCaptureStackBackTrace, CONTEXT_DEBUG_REGISTERS_AMD64, EXCEPTION_POINTERS};

    static PLACE: LazyLock<Option<usize>> = LazyLock::new(|| usize::from_str_radix(&std::env::var("DCUO_WATCH").ok()?, 16).ok());
    static SEEN: LazyLock<Mutex<HashMap<Vec<usize>, u32>>> = LazyLock::new(Default::default);
    static ARMED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    static STEPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    const SET: u32 = 0xe000_4443;
    const ONE_STEP: i32 = 0x8000_0004_u32 as i32;

    unsafe extern "system" fn stopped(what: *mut EXCEPTION_POINTERS) -> i32 {
        let (record, context) = ((*what).ExceptionRecord, (*what).ContextRecord);
        if (*record).ExceptionCode == SET as i32 {
            (*context).ContextFlags |= CONTEXT_DEBUG_REGISTERS_AMD64;
            // The first place, on writing, four bytes.
            ((*context).Dr0, (*context).Dr7) = ((*record).ExceptionInformation[0] as u64, 1 | 0b1101 << 16);
            return -1;
        }
        if (*record).ExceptionCode != ONE_STEP || (*context).Dr6 & 1 == 0 {
            return 0;
        }
        (*context).Dr6 = 0;
        STEPS.fetch_add(1, super::Relaxed);
        let mut all = [std::ptr::null_mut(); 40];
        let many = RtlCaptureStackBackTrace(0, 40, all.as_mut_ptr(), std::ptr::null_mut()) as usize;
        let base = super::BASE.load(super::Relaxed);
        let chain: Vec<usize> = all[..many].iter().map(|at| (*at as usize).wrapping_sub(base)).filter(|at| *at < super::SIZE as usize).take(9).collect();
        if let Ok(mut seen) = SEEN.try_lock() {
            *seen.entry(chain).or_default() += 1;
        }
        -1
    }

    pub unsafe fn from_now_on(body: usize) {
        static ONCE: Once = Once::new();
        // Every thread has places of its own. The hero can also be made anew.
        thread_local!(static AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
        if let Some(place) = *PLACE {
            ONCE.call_once(|| {
                AddVectoredExceptionHandler(1, Some(stopped));
            });
            if AT.replace(body + place) != body + place {
                RaiseException(SET, 0, 1, &(body + place));
                ARMED.fetch_add(1, super::Relaxed);
            }
        }
    }

    pub fn told() -> String {
        let Ok(mut seen) = SEEN.lock() else { return String::new() };
        let mut all: Vec<_> = seen.drain().collect();
        all.sort_by_key(|one| std::cmp::Reverse(one.1));
        if PLACE.is_none() {
            return String::new();
        }
        format!("\nwatched on {} threads, {} writes", ARMED.load(super::Relaxed), STEPS.load(super::Relaxed)) + &all.iter().take(14).map(|(chain, many)| format!("\nwrites {many}: {chain:x?}")).collect::<String>()
    }
}

/// Where a hero looks that is told to go so far aside and ahead, with this ahead of the camera. Looking up and down only
/// counts as far as it flies there: sideways it stays level.
fn faces(aside: f32, ahead: f32, camera: [f32; 3]) -> Option<[f32; 3]> {
    let all = aside.abs() + ahead.abs();
    (all > 0.12 && camera.iter().all(|part| part.is_finite())).then(|| [camera[0], camera[1], camera[2] * (ahead / all).max(0.)])
}

/// Which side of it is up then: the sky's, as far as that goes with where it looks.
fn upright(ahead: [f32; 3]) -> Option<([f32; 3], [f32; 3])> {
    let [x, y, z] = ahead;
    let (long, level) = ((x * x + y * y + z * z).sqrt(), x.hypot(y));
    // Straight up or down there is no such side.
    if !long.is_finite() || level < 0.05 * long.max(0.01) {
        return None;
    }
    let [x, y, z] = [x / long, y / long, z / long];
    let level = level / long;
    Some(([x, y, z], [-x * z / level, -y * z / level, level]))
}

/// The hero turns so fast: this much of what is left to turn, in a second (it slows down towards the end).
const TURNS: f32 = 8.;

/// From where it looks towards where it should: around by the shorter way, up and down as well.
pub fn turned(from: [f32; 3], to: [f32; 3], seconds: f32) -> [f32; 3] {
    use std::f32::consts::{PI, TAU};
    let angles = |at: [f32; 3]| (at[1].atan2(at[0]), at[2].atan2(at[0].hypot(at[1])));
    let ((yaw, pitch), (new_yaw, new_pitch)) = (angles(from), angles(to));
    let part = 1. - (-TURNS * seconds.clamp(0., 0.1)).exp();
    let yaw = yaw + ((new_yaw - yaw + PI).rem_euclid(TAU) - PI) * part;
    let pitch = pitch + (new_pitch - pitch) * part;
    [yaw.cos() * pitch.cos(), yaw.sin() * pitch.cos(), pitch.sin()]
}

/// Where it looks by now, if that is ours to say.
static FACING: std::sync::Mutex<Option<[f32; 3]>> = std::sync::Mutex::new(None);

/// Where the hero looks while it flies, which side of it is up, and how fast it turns there.
unsafe extern "system" fn looks(way: usize, seconds: f32, ahead: *mut [f32; 3], up: *mut [f32; 3], pace: *mut f32) {
    std::mem::transmute::<usize, unsafe extern "system" fn(usize, f32, *mut [f32; 3], *mut [f32; 3], *mut f32)>(original(LOOKS))(way, seconds, ahead, up, pace);
    see(way);
    let Ok(mut facing) = FACING.lock() else { return };
    let controller = read::<usize>(way, CONTROLLER);
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
    // 1: it is in use; 2: the boost, which has its own idea.
    if !OMNI.load(Relaxed) || camera == 0 || read::<u32>(way, SWITCHES) & 3 != 1 {
        *facing = None;
        return;
    }
    let from = facing.unwrap_or(read(way, LOOKS_NOW));
    // Told nothing it goes on looking there, and gets level.
    // In a fight it looks at the other.
    let to = crate::duel::faces().or_else(|| faces(read(way, ASIDE), read(way, AHEAD), read(camera, FORWARD))).unwrap_or([from[0], from[1], 0.]);
    let Some((new, side)) = upright(turned(from, to, seconds)) else { return };
    *facing = Some(new);
    put(way, LOOKS_NOW, new);
    put(way, UP_NOW, side);
}

/// With a controller DCUO turns the camera along while the hero flies aside, so nobody ever flies straight aside. Here only
/// the player turns it: the game is told that nothing goes aside, for as long as it works this out.
unsafe extern "system" fn steers(way: usize) -> f32 {
    let run = std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> f32>(original(STEERS));
    if !OMNI.load(Relaxed) || read::<u32>(way, SWITCHES) & 3 != 1 {
        return run(way);
    }
    let aside: f32 = read(way, ASIDE);
    put(way, ASIDE, 0f32);
    let turn = run(way);
    put(way, ASIDE, aside);
    turn
}

/// Faster than that, in the game's units a second, nobody goes who fights.
const TRAVELS: f32 = 1500.;

/// Somebody else's hero that is off at full speed: here the game may still take it for a fighter, and would show it flying or running
/// like one. Its own game has ended that already (`ways::leaves_fight`).
unsafe fn looks_free(body: usize, speed: [f32; 3]) {
    let truths: u32 = read(body, TRUTHS);
    if truths & IN_COMBAT != 0 && speed.iter().map(|part| part * part).sum::<f32>().sqrt() > TRAVELS && doing(body) == NO_MOVE {
        put(body, TRUTHS, truths & !IN_COMBAT);
    }
}

/// It is in no fight, whatever a move of its own made of that.
pub unsafe fn calms(body: usize) {
    let truths: u32 = read(body, TRUTHS);
    if truths & IN_COMBAT != 0 && doing(body) == NO_MOVE {
        put(body, TRUTHS, truths & !IN_COMBAT);
    }
}

pub unsafe fn fights(body: usize) -> bool {
    read::<u32>(body, TRUTHS) & IN_COMBAT != 0
}

/// Whether it flies aside or back rather than ahead, up or down. `was`: it did a moment ago, so it takes more to stop.
fn is_aside(speed: [f32; 3], yaw: i32, was: bool) -> bool {
    let [x, y, z] = speed;
    let level = x.hypot(y);
    if level < 150. || z.abs() > 0.573 * level.hypot(z) {
        return false;
    }
    let turn = (yaw & 0xffff) as f32 * (std::f32::consts::TAU / 65536.);
    (x * turn.cos() + y * turn.sin()) / level < if was { 0.87 } else { 0.77 }
}

/// Up to there it is all cruise, and from there all boost (`SPEEDS` in tools/flight_tree.py).
const CRUISES: f32 = 1900.;
const BOOST: f32 = 3600.;
/// Milliseconds.
const PUSHES_OFF: u64 = 200;

/// How fast the hero should seem to what picks its animations: nobody who cruises is as fast as the boost, and nobody who
/// boosts is slower; and for a blink before the boost it stops in the air, to push off from there.
fn seems(speed: [f32; 3], boosts: Option<u64>) -> [f32; 3] {
    let fast = speed.iter().map(|part| part * part).sum::<f32>().sqrt();
    let wanted = match boosts {
        None => fast.min(CRUISES),
        Some(since) if since < PUSHES_OFF => 0.,
        Some(_) => fast.max(BOOST),
    };
    if fast < 1. { speed } else { speed.map(|part| part * wanted / fast) }
}

/// The same for super speed: it runs for as long as it does not boost, whatever the pace the player picked, and its legs keep up.
const RUNS: f32 = 2600.;
const DASHES: [f32; 2] = [3400., 4600.];

fn seems_running(speed: [f32; 3], boosts: bool) -> [f32; 3] {
    let fast = speed.iter().map(|part| part * part).sum::<f32>().sqrt();
    let wanted = if boosts && fast > RUNS { fast.clamp(DASHES[0], DASHES[1]) } else { fast.min(RUNS) };
    if fast < 1. { speed } else { speed.map(|part| part * wanted / fast) }
}

/// Picking the animations of super speed.
unsafe extern "system" fn picks_running(node: usize, seconds: f32, weight: f32) {
    let run = std::mem::transmute::<usize, unsafe extern "system" fn(usize, f32, f32)>(original(PICKS_RUNNING));
    let mesh = read::<usize>(node, MESH);
    let body = if mesh == 0 { 0 } else { read::<usize>(mesh, OWNER) };
    if body == 0 {
        return run(node, seconds, weight);
    }
    let (speed, way): ([f32; 3], usize) = (read(body, SPEED), read(body, WAY_NOW));
    let boosts = if ways::body() == Some(body) { ways::super_speed() && way != 0 && read::<u32>(way, SWITCHES) & 2 != 0 } else { crate::peers::boosts(read(body, PLACE)).is_some() };
    looks_free(body, speed);
    // In the Speed Force it runs as fast as its legs can, and so it does off after gathering, before the game got it going.
    let runs_on = ways::body() == Some(body) && (crate::force::runs_on() || crate::force::launches());
    put(body, SPEED, if runs_on { crate::force::legs(speed, (read::<i32>(body, YAW) & 0xffff) as f32 * std::f32::consts::TAU / 65536.) } else { seems_running(speed, boosts) });
    run(node, seconds, weight);
    put(body, SPEED, speed);
}

/// Picking the animations of flying. The moves for flying aside and back are only looked at while the hero is ready to
/// fight; so while it flies that way it says it is, for as long as this takes.
unsafe extern "system" fn picks(node: usize, seconds: f32, weight: f32) {
    let run = std::mem::transmute::<usize, unsafe extern "system" fn(usize, f32, f32)>(original(PICKS));
    let mesh = read::<usize>(node, MESH);
    let body = if mesh == 0 { 0 } else { read::<usize>(mesh, OWNER) };
    if body == 0 {
        return run(node, seconds, weight);
    }
    let speed: [f32; 3] = read(body, SPEED);
    let ours = body == BODY.load(Relaxed) && fresh();
    // Whether other players boost, their own games say.
    let boosts = if ours { BOOSTS.load(Relaxed).then(|| now() - CHANGED.load(Relaxed)) } else { crate::peers::boosts(read(body, PLACE)) };
    looks_free(body, speed);
    put(body, SPEED, seems(speed, boosts));
    picks_for(node, seconds, weight, body, ours);
    put(body, SPEED, speed);
}

unsafe fn picks_for(node: usize, seconds: f32, weight: f32, body: usize, ours: bool) {
    let run = std::mem::transmute::<usize, unsafe extern "system" fn(usize, f32, f32)>(original(PICKS));
    if !ours || !OMNI.load(Relaxed) || !FLIES.load(Relaxed) {
        return run(node, seconds, weight);
    }
    let aside = is_aside(read(body, SPEED), read(body, YAW), SIDEWAYS.load(Relaxed));
    SIDEWAYS.store(aside, Relaxed);
    let truths: u32 = read(body, TRUTHS);
    if !aside || truths & IN_COMBAT != 0 {
        return run(node, seconds, weight);
    }
    put(body, TRUTHS, truths | IN_COMBAT);
    run(node, seconds, weight);
    put(body, TRUTHS, read::<u32>(body, TRUTHS) & !IN_COMBAT);
}

fn fresh() -> bool {
    let seen = SEEN.load(Relaxed);
    seen != 0 && now() - seen < 200
}

/// Whether the hero flies, and whether it stands on the ground. None: nobody knows.
pub fn hero() -> Option<(bool, bool)> {
    (WORKS.load(Relaxed) && fresh()).then(|| (FLIES.load(Relaxed), STANDS.load(Relaxed)))
}

/// The hero began to boost, or stopped: told once.
pub fn boost() -> Option<bool> {
    static TOLD: AtomicBool = AtomicBool::new(false);
    let boosts = WORKS.load(Relaxed) && fresh() && BOOSTS.load(Relaxed);
    (TOLD.swap(boosts, Relaxed) != boosts).then_some(boosts)
}

/// Where in the world the hero is.
pub fn place() -> Option<[f32; 3]> {
    let body = BODY.load(Relaxed);
    (WORKS.load(Relaxed) && fresh() && body != 0).then(|| unsafe { read(body, PLACE) })
}

/// Ends the move the hero is in the middle of, as the game's own script does ("cancelAbility"): during one it can't start to
/// fly.
pub unsafe fn end_move(body: usize) {
    let (manager, base) = (read::<usize>(body, MOVES), BASE.load(Relaxed));
    let number = doing(body);
    if manager == 0 || number == NO_MOVE {
        return;
    }
    let cancel = read::<usize>(read::<usize>(manager, 0), CANCEL);
    if (base..base + SIZE as usize).contains(&cancel) {
        std::mem::transmute::<usize, unsafe extern "system" fn(usize, u32, u32) -> u32>(cancel)(manager, number, 1);
    }
}

/// Presses the button for flying, or for whatever way to move the hero has. Only from where the game reads its controller: it
/// must not be in the middle of moving.
pub unsafe fn toggle_way() {
    let Some(body) = ways::body().filter(|_| WORKS.load(Relaxed)) else { return };
    end_move(body);
    // The game calls it as a script does: from a place in the script, here one with nothing in it.
    let script = [0x16u8, 0, 0, 0];
    let mut frame = [0u8; 256];
    frame.as_mut_ptr().add(0x24).cast::<*const u8>().write_unaligned(script.as_ptr());
    std::mem::transmute::<usize, unsafe extern "system" fn(usize, *mut c_void, *mut c_void)>(BASE.load(Relaxed) + TOGGLE)(body, frame.as_mut_ptr().cast(), std::ptr::null_mut());
}

/// What the hero is told right now: aside and ahead.
fn told_to() -> Option<[f32; 2]> {
    let body = BODY.load(Relaxed);
    (body != 0 && fresh()).then(|| unsafe {
        let way = read::<usize>(body, OWN_WAY);
        [read(way, ASIDE), read(way, AHEAD)]
    })
}

/// The number of the move the hero is in the middle of.
pub unsafe fn doing(body: usize) -> u32 {
    let manager = read::<usize>(body, MOVES);
    if manager == 0 { NO_MOVE } else { read(manager, MOVE_NOW) }
}

/// For checks: which way the game's own camera looks.
pub fn camera_looks() -> [f32; 3] {
    let body = BODY.load(Relaxed);
    if body == 0 || !fresh() {
        return [0.; 3];
    }
    unsafe {
        let controller = read::<usize>(read::<usize>(body, OWN_WAY), CONTROLLER);
        let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
        if camera == 0 { [0.; 3] } else { read(camera, FORWARD) }
    }
}

/// For checks: where everything points, in degrees: the hero, what it flies along, the camera; and what the hook answered.
fn angles() -> String {
    let body = BODY.load(Relaxed);
    if body == 0 || !fresh() {
        return String::new();
    }
    unsafe {
        let way = read::<usize>(body, OWN_WAY);
        let controller = read::<usize>(way, CONTROLLER);
        let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
        let turn = |at: [f32; 3]| at[1].atan2(at[0]).to_degrees().round();
        let speed: [f32; 3] = read(body, SPEED);
        let seen: [f32; 3] = if camera == 0 { [0.; 3] } else { read(camera, FORWARD) };
        let answer = FACING.lock().ok().and_then(|facing| *facing).unwrap_or_default();
        format!("hero {} flies {} at {:.0} camera {} {seen:?} answer {} switches {:x} wants {:x} may {:x} wait {:.2} does {:x}", (read::<i32>(body, YAW) as i16 as f32 * 360. / 65536.).round(), turn(speed), speed[0].hypot(speed[1]), turn(seen), turn(answer), read::<u32>(way, SWITCHES), read::<u32>(body, 0xae8), read::<u32>(body, 0x560), read::<f32>(body, 0xaec), doing(body))
    }
}

/// For checks: what is known.
pub fn told() -> String {
    let counts: Vec<String> = COUNTED.iter().flatten().map(|(table, place, count)| (table, place, unsafe { *(*count as *const u64) })).filter(|one| one.2 > 0).map(|(table, place, many)| format!("{}{place:x}={many}", if *table == FLIGHT { "fly" } else { "foot" })).collect();
    format!("inside works {} at {:x} told {:?} hero (flies, stands) {:?} {} sideways {} calls {}", WORKS.load(Relaxed), BODY.load(Relaxed), told_to(), hero(), angles(), SIDEWAYS.load(Relaxed), counts.join(" ") + &watch::told())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hero_looks_where_the_camera_does() {
        let camera = [0.6, 0., -0.8];
        // Ahead with the camera, down as well; aside it stays level; back it still looks ahead.
        assert_eq!(faces(0., 1., camera), Some(camera));
        assert_eq!(faces(1., 0., camera), Some([0.6, 0., 0.]));
        assert_eq!(faces(-0.5, 0.5, camera), Some([0.6, 0., -0.4]));
        assert_eq!(faces(0., -1., camera), Some([0.6, 0., 0.]));
        // Told nothing it looks where it likes.
        assert_eq!(faces(0.05, 0.05, camera), None);
        assert_eq!(faces(0., 1., [f32::NAN; 3]), None);
    }

    #[test]
    fn only_who_boosts_seems_fast() {
        let long = |speed: [f32; 3]| speed.iter().map(|part| part * part).sum::<f32>().sqrt();
        let flies = [3000., -2000., 500.];
        assert!((long(seems(flies, None)) - CRUISES).abs() < 1. && seems([300., 0., 0.], None) == [300., 0., 0.]);
        assert!(long(seems(flies, Some(50))) < 1. && long(seems(flies, Some(900))) >= BOOST - 1.);
        // It goes the same way.
        assert!((seems(flies, None)[1] / seems(flies, None)[0] + 2. / 3.).abs() < 1e-3);
        assert_eq!(seems([0.; 3], Some(900)), [0.; 3]);
    }

    #[test]
    fn it_turns_by_the_shorter_way() {
        let look = |degrees: f32| [degrees.to_radians().cos(), degrees.to_radians().sin(), 0.];
        let yaw = |at: [f32; 3]| at[1].atan2(at[0]).to_degrees();
        // Across the back, where the count starts again.
        let some = turned(look(170.), look(-170.), 0.05);
        assert!(yaw(some) > 170. && yaw(some) < 180., "{}", yaw(some));
        // Right around it never gets lost, and it arrives.
        let mut at = look(0.);
        for _ in 0..90 {
            at = turned(at, look(180.), 1. / 60.);
            assert!(at.iter().all(|part| part.is_finite()) && (at.iter().map(|part| part * part).sum::<f32>() - 1.).abs() < 1e-3);
        }
        assert!(yaw(at).abs() > 179., "{}", yaw(at));
        // Down as well.
        assert!(turned(look(0.), [0.6, 0., -0.8], 0.1)[2] < -0.3);
    }

    #[test]
    fn it_flies_with_its_head_up() {
        for ahead in [[1., 0., 0.], [0.6, 0., -0.8], [-3., 4., 2.], [0.1, 0.1, 0.9]] {
            let (new, up) = upright(ahead).unwrap();
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            assert!((dot(new, new) - 1.).abs() < 1e-5 && (dot(up, up) - 1.).abs() < 1e-5 && dot(new, up).abs() < 1e-5 && up[2] > 0.);
            assert!(dot(new, ahead) > 0.99 * dot(ahead, ahead).sqrt());
        }
        assert_eq!(upright([0., 0., 1.]), None);
        assert_eq!(upright([0.; 3]), None);
    }

    #[test]
    fn aside_and_back_are_not_ahead() {
        // It looks along y, a quarter of a turn.
        let yaw = 16384;
        let fly = |x: f32, y: f32, z: f32| is_aside([x, y, z], yaw, false);
        assert!(!fly(0., 3000., 0.) && fly(3000., 0., 0.) && fly(-3000., 0., 0.) && fly(0., -3000., 0.));
        // Up and down have moves of their own, and so has hovering.
        assert!(!fly(300., 0., 3000.) && !fly(300., 0., -3000.) && !fly(40., 0., 0.));
        // Half aside: it stays what it was.
        let half = [2300., 3000., 0.];
        assert!(!is_aside(half, yaw, false) && is_aside(half, yaw, true));
        // A turn can be told as less than none.
        assert!(!is_aside([0., -3000., 0.], -16384, false));
    }

    #[test]
    fn nothing_is_touched_in_another_program() {
        assert!(unsafe { install() }.is_err() && hero().is_none());
    }
}
