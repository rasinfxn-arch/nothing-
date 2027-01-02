//! Chairs and doors. Near one the player is shown a button (E, or B on a controller): the hero sits down on the chair, or the
//! door opens and closes.
//!
//! Where one can sit comes from the server (`seats.json.gz`, made from the maps by `tools/seats.py`). Doors are DCUO's own: on
//! the official server a mission opened them, and on an empty map they are shut for good. They are found among the objects of
//! the running game, and opened with the functions the game's own scripts use: a door on hinges swings, a wide one sinks into
//! the ground, and what is made of light goes out. Whichever it is, from the moment somebody opens it nobody bumps into it any more,
//! nor into the other layers of the same door. Other players' doors open and shut with theirs. Everything here happens on the game's own time (`tick`), and only in the one
//! version of the game `inside` knows.
use crate::inside::{self, put, read, AHEAD, ASIDE, CAMERA, CONTROLLER, FORWARD, PHYSICS, PLACE, SPEED, WAY_NOW, YAW};
use crate::ways;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

/// The list of everything there is in the game, and that of all names; how a name's text is kept.
const OBJECTS: usize = 0x217_7cd8;
const NAMES: usize = 0x217_7c50;
const TEXT: usize = 20;
/// In every object: its class and its name.
const CLASS: usize = 0x4c;
const NAME: usize = 0x44;
/// In everything that stands on a map: some truths, its turn, and the piece one bumps into.
const TRUTHS: usize = 0x78;
const GONE: u32 = 0x1_0000;
const BUMPS: usize = 0x80;
const IN_WORLD: u32 = 0x400;
const TURN: usize = 0xdc;
const PIECE: usize = 0x228;
/// In that piece: where it is and how big (a middle and half its size), and what it looks like.
const SIZE: usize = 0x120;
const MESH: usize = 0x250;
/// What the game's scripts call to change such a thing.
const HIDE: usize = 0x4e_6c90;
const COLLIDE: usize = 0x60_37c0;
const MOVE: usize = 0x4e_4f80;
const ROTATE: usize = 0x4e_5030;
const MOVES_BY: usize = 0x5c_c2c0;
/// The same for the piece one bumps into: whether bodies do, whether loose things do, and whether what looks for a way does. Some doors
/// go on holding everybody up with it when they themselves no longer do.
const PIECE_BUMPS: usize = 0x33_1100;
const PIECE_RIGID: usize = 0x72_74b0;
const PIECE_TRACES: usize = 0x33_1030;
/// Words of the game's scripts: yes, no, a place, a turn, a small number, and the end of what a function is told.
const YES: u8 = 0x27;
const NO: u8 = 0x28;
const VECTOR: u8 = 0x23;
const ROTATION: u8 = 0x22;
const BYTE: u8 = 0x24;
const END: u8 = 0x16;
/// Ways to move of a body: falling, and flying, which here only means that nothing pulls it down. (With none at all the game no
/// longer comes by here, and nobody could get up again.)
const FALLS: u8 = 2;
const HANGS: u8 = 4;

/// So many objects are looked at in one picture, and all of them again after so many milliseconds.
const LOOKS_AT: usize = 9000;
const AGAIN: u64 = 2500;
/// How near one has to be, in centimeters.
const REACH_DOOR: f32 = 170.;
const REACH_SEAT: f32 = 125.;
/// Seconds a door takes, the hero to get to its seat, and to get up.
const DOOR_TAKES: f32 = 0.75;
const SITS_DOWN: f32 = 0.45;
const GETS_UP: f32 = 0.8;
/// So long the player is told how to get up.
const TOLD: f32 = 4.;
/// How the move of sitting (`tools/roles.py`) has the hero: the bottom so high over its feet, and so far behind them.
const BOTTOM: f32 = 57.;
const BEHIND: f32 = 41.;

type Vector = [f32; 3];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Swings,
    Sinks,
    /// It is made of light, or no door at all.
    Fades,
}

#[derive(Clone, Debug)]
struct Door {
    number: usize,
    object: usize,
    kind: Kind,
    place: Vector,
    turn: [i32; 3],
    middle: Vector,
    half: Vector,
    /// Half as long as its two sides are, along its own two ways: the first is the one it is turned by.
    sides: [f32; 2],
    /// Where its hinge is, and which way it swings.
    hinge: [f32; 2],
    way: f32,
    /// 0 is shut, 1 open; and which of them it goes to.
    open: f32,
    opens: bool,
}

/// Where one can sit: the middle of the seat, which way one looks, and how far it goes to both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    at: Vector,
    yaw: f32,
    half: f32,
    back: bool,
}

#[derive(Clone, Copy, Debug)]
enum Sitting {
    No,
    Down { since: f32, from: Vector, to: Vector, yaw: [f32; 2] },
    Up { since: f32, from: Vector, to: Vector },
}

/// Through an open door, whatever else is in the way there: many maps have something nobody sees in a doorway, which goes when the
/// mission says so. Whoever walks or flies against it is led through. Where nothing is behind the door it ends where it began.
#[derive(Clone, Copy, Debug, Default)]
struct Passage {
    /// Where the hero was a picture ago, and for how many seconds it has wanted to go on and could not.
    last: Vector,
    held: f32,
    /// On its way through: from where, whether it walks, and for how long it has not wanted to go on.
    through: Option<(Vector, bool, f32)>,
    /// It just came out: from where it had started, when that was, and for how long it has been stuck since.
    out: Option<(Vector, f32, f32)>,
}

/// So near an open door, in centimeters, everything lets the hero through; getting on slower than that, a second, the way it is
/// steered, it is held up; so long until it is helped; and so fast it is led.
const DOORWAY: f32 = 130.;
const HELD: f32 = 170.;
const PATIENCE: f32 = 0.22;
const LEADS: f32 = 480.;

#[derive(Clone, Copy, PartialEq)]
enum What {
    Door,
    /// What nobody gets out of a map through.
    Border,
    Else,
}

struct Things {
    doors: Vec<Door>,
    found: Vec<Door>,
    looking: usize,
    looked: u64,
    /// Whether things of a class are doors.
    classes: HashMap<usize, What>,
    /// The borders of the map: which object, by number and place; those found so far this time; and those that are open now.
    borders: Vec<(usize, usize)>,
    borders_found: Vec<(usize, usize)>,
    open: Vec<usize>,
    seats: Vec<Seat>,
    sitting: Sitting,
    passage: Passage,
    clock: f32,
    /// Whose hero it is: a new map brings a new body.
    body: usize,
}

/// What the player can do right here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Near {
    Seat,
    Shut,
    Open,
    /// It sits, and is told how to get up.
    Sits,
    /// Somebody lies here who did something (`life`).
    Beaten,
    /// It stands on water (`water`).
    Water,
}

static THINGS: Mutex<Option<Things>> = Mutex::new(None);
static NEAR: Mutex<Option<Near>> = Mutex::new(None);
/// The button was pressed, and the player wants to go somewhere.
static PRESSED: AtomicBool = AtomicBool::new(false);
static LEAVES: AtomicBool = AtomicBool::new(false);
static SITS: AtomicBool = AtomicBool::new(false);
/// The map the seats are of, and whether the server was asked for them.
static MAP: Mutex<(String, bool)> = Mutex::new((String::new(), true));
pub static BASE: AtomicUsize = AtomicUsize::new(0);
/// The doors the player opened or shut, for the server to pass on; and what others did to theirs: which one, whether it is open now,
/// and in how many pictures it was looked for already.
static TURNED: Mutex<Vec<(Vector, bool)>> = Mutex::new(Vec::new());
static THEIRS: Mutex<Vec<(Vector, bool, u32)>> = Mutex::new(Vec::new());

pub fn turned() -> Option<(Vector, bool)> {
    let mut turned = TURNED.lock().ok()?;
    (!turned.is_empty()).then(|| turned.remove(0))
}

/// The server says what other players did to doors, all of it again each time: a number, where, and whether it is open.
pub fn others(said: &serde_json::Value) {
    static SEEN: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    let (Ok(mut seen), Ok(mut theirs)) = (SEEN.lock(), THEIRS.lock()) else { return };
    for one in said.as_array().into_iter().flatten() {
        let Ok((number, at, opens)) = serde_json::from_value::<(u64, Vector, bool)>(one.clone()) else { continue };
        if !seen.contains(&number) {
            seen.push(number);
            theirs.push((at.map(|part| part * 100.), opens, 0));
        }
    }
    let many = seen.len();
    if many > 400 {
        seen.drain(..many - 200);
    }
}

/// What the server is told, in order.
static EVENTS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

pub fn near() -> Option<Near> {
    if crate::life::arrests() && !SITS.load(Relaxed) {
        return Some(Near::Beaten);
    }
    NEAR.lock().ok().and_then(|near| *near)
}

/// The player pressed the button. True: there was something to do, and the game must not hear of it.
pub fn press() -> bool {
    if near() == Some(Near::Beaten) {
        tell("arrest");
        return true;
    }
    let something = near().is_some() || SITS.load(Relaxed);
    if something {
        PRESSED.store(true, Relaxed);
    }
    something
}

/// The player wants to walk or jump: whoever sits gets up. True: it sits, and the game must not hear of that either.
pub fn leaves(wants: bool) -> bool {
    let sits = SITS.load(Relaxed);
    if sits && wants {
        LEAVES.store(true, Relaxed);
    }
    sits
}

pub fn event() -> Option<&'static str> {
    let mut events = EVENTS.lock().ok()?;
    (!events.is_empty()).then(|| events.remove(0))
}

pub fn tell(what: &'static str) {
    if let Ok(mut events) = EVENTS.lock() {
        events.push(what);
    }
}

/// The server said which map the hero is on.
pub fn on(map: &str) {
    if let Ok(mut now) = MAP.lock() {
        if now.0 != map {
            *now = (map.to_owned(), false);
            seats(&[]);
        }
    }
}

/// Whether to ask for the seats of a map: once for each.
pub fn wants_seats() -> bool {
    MAP.lock().is_ok_and(|mut now| !now.0.is_empty() && !std::mem::replace(&mut now.1, true))
}

/// The seats of the map the hero is on, as the server says: x, y and height in meters, degrees, half the width, and 1 with a back.
pub fn seats(all: &[[f32; 6]]) {
    if let Ok(mut things) = THINGS.lock() {
        let things = things.get_or_insert_with(Things::new);
        things.seats = all.iter().map(|one| Seat { at: [one[0] * 100., one[1] * 100., one[2] * 100.], yaw: one[3].to_radians(), half: one[4] * 100., back: one[5] != 0. }).collect();
    }
}

/// Calls a function of the game as its scripts do: with what it is told as words of a script.
pub unsafe fn call(function: usize, object: usize, told: &[u8]) -> u32 {
    asks(function, object, told)[0]
}

/// The same with all it answers.
unsafe fn asks(function: usize, object: usize, told: &[u8]) -> [u32; 8] {
    let mut script = told.to_vec();
    script.extend([END, 0, 0, 0, 0]);
    let mut frame = [0u8; 256];
    frame.as_mut_ptr().add(0x1c).cast::<usize>().write_unaligned(object);
    frame.as_mut_ptr().add(0x24).cast::<*const u8>().write_unaligned(script.as_ptr());
    let mut answer = [0u32; 8];
    std::mem::transmute::<usize, unsafe extern "system" fn(usize, *mut c_void, *mut c_void)>(BASE.load(Relaxed) + function)(object, frame.as_mut_ptr().cast(), answer.as_mut_ptr().cast());
    answer
}

/// What a piece belongs to that is part of something else.
const OWNER: usize = 0x74;
/// Words of the game's scripts: a name, and nothing as a number.
const NAMED: u8 = 0x21;
const ZERO: u8 = 0x25;

/// All pieces of that kind something has, by their numbers and places.
pub unsafe fn pieces(body: usize, kind: &str) -> Vec<(usize, usize)> {
    let mut kinds: HashMap<usize, bool> = HashMap::new();
    numbered().into_iter().filter(|one| {
        let class = class(one.1);
        class != 0 && *kinds.entry(class).or_insert_with(|| text(class).contains(kind)) && read::<usize>(one.1, OWNER) == body
    }).collect()
}

/// The numbers the game has for these names. None: it doesn't know it.
pub unsafe fn names(wanted: &[&str]) -> Vec<Option<u32>> {
    let (names, many) = (read::<usize>(BASE.load(Relaxed), NAMES), read::<i32>(BASE.load(Relaxed), NAMES + 8).max(0) as usize);
    let mut found = vec![None; wanted.len()];
    if names == 0 {
        return found;
    }
    for number in 0..many {
        let entry = read::<usize>(names, 8 * number);
        if entry == 0 {
            continue;
        }
        for (name, place) in wanted.iter().zip(&mut found) {
            let letters = name.bytes().chain([0]);
            if place.is_none() && letters.enumerate().all(|(n, letter)| read::<u8>(entry, TEXT + n).to_ascii_uppercase() == letter) {
                *place = Some(number as u32);
            }
        }
        if found.iter().all(Option::is_some) {
            break;
        }
    }
    found
}

/// Where a bone of such a piece is in the world. None: this game can't be asked for that, or there is no such bone.
pub unsafe fn bone(piece: usize, name: u32) -> Option<Vector> {
    static BONE: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let function = (*BONE.get_or_init(|| {
        let found = native("intAActorexecSetLocation").filter(|there| *there == MOVE).and_then(|_| native("intUSkeletalMeshComponentexecGetBoneLocation"));
        crate::graphics::note(&format!("where bones are: {found:x?}"));
        found
    }))?;
    let mut told = vec![NAMED];
    told.extend(name.to_le_bytes());
    told.extend([0, 0, 0, 0, ZERO]);
    let answer = asks(function, piece, &told);
    let at: Vector = std::array::from_fn(|n| f32::from_bits(answer[n]));
    (at != [0.; 3]).then_some(at)
}

pub unsafe fn place_at(object: usize, at: Vector) {
    let mut told = vec![VECTOR];
    at.iter().for_each(|part| told.extend(part.to_le_bytes()));
    call(MOVE, object, &told);
}

/// Moves something by so much, as far as nothing is in the way. False: this game can't be asked for that.
pub unsafe fn shift(object: usize, by: Vector) -> bool {
    // The game's own list says where that is; it has to be right about the one that is known.
    static SHIFT: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let Some(function) = *SHIFT.get_or_init(|| {
        let found = native("intAActorexecSetLocation").filter(|there| *there == MOVE).and_then(|_| native("intAActorexecMove"));
        crate::graphics::note(&format!("moving on: {found:x?}"));
        found
    }) else { return false };
    let mut told = vec![VECTOR];
    by.iter().for_each(|part| told.extend(part.to_le_bytes()));
    call(function, object, &told);
    true
}

/// Nobody sees it any more, or everybody does again: a whole body with all it wears. False: this game can't be asked for that.
pub unsafe fn hides(object: usize, yes: bool) -> bool {
    static HIDES: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let Some(function) = *HIDES.get_or_init(|| {
        let found = native("intAActorexecSetHidden");
        crate::graphics::note(&format!("hiding on: {found:x?}"));
        found
    }) else { return false };
    call(function, object, &[if yes { 0x27 } else { 0x28 }]);
    true
}

/// Turns something to look that way, over the ground.
pub unsafe fn faces(object: usize, way: [f32; 2]) {
    if way[0].hypot(way[1]) > 0.05 {
        turn_to(object, [0, (way[1].atan2(way[0]) / std::f32::consts::TAU * 65_536.) as i32, 0]);
    }
}

/// Where a function of the game's scripts is in the program, by its name in the list the program has of them (as `tools/native.py`).
pub unsafe fn native(name: &str) -> Option<usize> {
    use windows_sys::Win32::System::Diagnostics::Debug::{IMAGE_NT_HEADERS64, IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_READ, IMAGE_SECTION_HEADER};
    use windows_sys::Win32::System::SystemServices::IMAGE_DOS_HEADER;
    let base = BASE.load(Relaxed);
    if base == 0 {
        return None;
    }
    let header = (base + (*(base as *const IMAGE_DOS_HEADER)).e_lfanew as usize) as *const IMAGE_NT_HEADERS64;
    let size = (*header).OptionalHeader.SizeOfImage as usize;
    let first = (&raw const (*header).OptionalHeader).cast::<u8>().add((*header).FileHeader.SizeOfOptionalHeader as usize).cast::<IMAGE_SECTION_HEADER>();
    let sections: Vec<(usize, usize, bool)> = (0..usize::from((*header).FileHeader.NumberOfSections)).map(|n| first.add(n).read_unaligned()).filter(|one| one.Characteristics & IMAGE_SCN_MEM_READ != 0).map(|one| (one.VirtualAddress as usize, one.Misc.VirtualSize as usize, one.Characteristics & IMAGE_SCN_MEM_EXECUTE != 0)).filter(|(at, long, _)| at + long <= size).collect();
    let data = || sections.iter().filter(|one| !one.2).map(|(at, long, _)| (*at, std::slice::from_raw_parts((base + at) as *const u8, *long)));
    let word: Vec<u8> = name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    let text = data().find_map(|(at, bytes)| (0..bytes.len().saturating_sub(word.len())).step_by(2).find(|n| bytes[*n] == word[0] && bytes[*n..].starts_with(&word)).map(|n| base + at + n))?;
    data().find_map(|(_, bytes)| {
        bytes.chunks_exact(8).zip(bytes.chunks_exact(8).skip(1)).find_map(|(one, next)| {
            let there = usize::from_le_bytes(next.try_into().ok()?).wrapping_sub(base);
            (usize::from_le_bytes(one.try_into().ok()?) == text && sections.iter().any(|(at, long, runs)| *runs && (*at..at + long).contains(&there))).then_some(there)
        })
    })
}

pub unsafe fn turn_to(object: usize, turn: [i32; 3]) {
    let mut told = vec![ROTATION];
    turn.iter().for_each(|part| told.extend(part.to_le_bytes()));
    call(ROTATE, object, &told);
}

/// Nothing pulls a body down any more, or it falls.
unsafe fn hangs(body: usize, yes: bool) {
    if BASE.load(Relaxed) != 0 {
        call(MOVES_BY, body, &[BYTE, if yes { HANGS } else { FALLS }]);
    }
}

/// The body is out of the game's hands, but everything is still in its way (`shift`); or it falls from there.
pub unsafe fn aloft(body: usize, yes: bool) {
    hangs(body, yes);
}

/// Nothing of the world is in the way of a body, or everything is again. It goes on moving as it does.
pub unsafe fn ghost(body: usize, yes: bool) {
    let bumps = read::<u32>(body, BUMPS);
    put(body, BUMPS, if yes { bumps & !IN_WORLD } else { bumps | IN_WORLD });
}

/// The body is out of the game's hands, and only is where it is put; or it falls from there.
pub unsafe fn floats(body: usize, yes: bool) {
    if BASE.load(Relaxed) != 0 {
        let bumps = read::<u32>(body, BUMPS);
        put(body, BUMPS, if yes { bumps & !IN_WORLD } else { bumps | IN_WORLD });
        hangs(body, yes);
    }
}

/// How many borders this map has: it lies under a sky then.
static BORDERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn has_sky() -> bool {
    BORDERS.load(Relaxed) > 0
}

/// Whether others bump into it, and it into them. Of a body: without that most of the city doesn't hold it either.
unsafe fn solid(object: usize, yes: bool) {
    let word = if yes { YES } else { NO };
    call(COLLIDE, object, &[word, word, NO]);
}

/// A door is in nobody's way any more, or is again.
unsafe fn blocks(door: usize, yes: bool) {
    solid(door, yes);
    let (piece, word) = (read::<usize>(door, PIECE), if yes { YES } else { NO });
    if piece != 0 {
        call(PIECE_BUMPS, piece, &[word, word, NO]);
        call(PIECE_RIGID, piece, &[word]);
        call(PIECE_TRACES, piece, &[word, word]);
    }
}

/// A piece of the city is in nobody's way any more.
pub unsafe fn lets_through(piece: usize) {
    call(PIECE_BUMPS, piece, &[NO, NO, NO]);
    call(PIECE_RIGID, piece, &[NO]);
    call(PIECE_TRACES, piece, &[NO, NO]);
}

/// All objects of the game: the list of them, and how many.
pub unsafe fn objects() -> (usize, usize) {
    let base = BASE.load(Relaxed);
    if base == 0 { (0, 0) } else { (read::<usize>(base, OBJECTS), read::<i32>(base, OBJECTS + 8).max(0) as usize) }
}

/// Nobody bumps into it any more. What was taken away for that, to give back.
pub unsafe fn loose(object: usize) -> u32 {
    let before = read::<u32>(object, BUMPS);
    solid(object, false);
    before & !read::<u32>(object, BUMPS)
}

pub unsafe fn tight(object: usize, took: u32) {
    if took != 0 {
        solid(object, true);
        put(object, BUMPS, read::<u32>(object, BUMPS) | took);
    }
}

/// Everything there is in the game right now.
pub unsafe fn every() -> Vec<usize> {
    let (all, many) = objects();
    if all == 0 { Vec::new() } else { (0..many).map(|number| read::<usize>(all, 8 * number)).filter(|object| *object != 0).collect() }
}

/// The same with its number in the list.
pub unsafe fn numbered() -> Vec<(usize, usize)> {
    let base = BASE.load(Relaxed);
    let (all, many) = (read::<usize>(base, OBJECTS), read::<i32>(base, OBJECTS + 8).max(0) as usize);
    if all == 0 { Vec::new() } else { (0..many).map(|number| (number, read::<usize>(all, 8 * number))).filter(|one| one.1 != 0).collect() }
}

/// Whether it still is what that number says, and not on its way out.
pub unsafe fn is_there((number, object): (usize, usize)) -> bool {
    let base = BASE.load(Relaxed);
    let (all, many) = (read::<usize>(base, OBJECTS), read::<i32>(base, OBJECTS + 8).max(0) as usize);
    all != 0 && number < many && read::<usize>(all, 8 * number) == object
}

pub unsafe fn class(object: usize) -> usize {
    read::<usize>(object, CLASS)
}

/// What an object is called.
pub unsafe fn text(name: usize) -> String {
    let (names, many) = (read::<usize>(BASE.load(Relaxed), NAMES), read::<i32>(BASE.load(Relaxed), NAMES + 8));
    let number = read::<u32>(name, NAME) as usize;
    if number >= many as usize {
        return String::new();
    }
    let entry = read::<usize>(names, 8 * number);
    let mut out = String::new();
    for n in 0..64 {
        match if entry == 0 { 0 } else { read::<u8>(entry, TEXT + n) } {
            0 => break,
            letter => out.push(letter as char),
        }
    }
    out
}

/// How large a thing can be by itself, before it was put anywhere: half its size, as the game keeps it with what it looks like. It is
/// looked for: a middle, half a size and how far that reaches all around, which fit each other.
unsafe fn own_sizes(mesh: usize) -> Vec<Vector> {
    if mesh == 0 {
        return Vec::new();
    }
    (0x4c..0x180).step_by(4).filter_map(|place| {
        let all: [f32; 7] = read(mesh, place);
        let (middle, half, around) = ([all[0], all[1], all[2]], [all[3], all[4], all[5]], all[6]);
        let long = half.iter().map(|part| part * part).sum::<f32>().sqrt();
        let fits = middle.iter().all(|part| part.is_finite() && part.abs() < 20_000.) && half.iter().all(|part| (0.2..20_000.).contains(part)) && long > 25. && (0.6..1.02).contains(&(around / long));
        fits.then_some(half)
    }).collect()
}

/// The two sides of something that is turned by `yaw`, from the box around it and what it may be by itself: that says how long one is
/// compared with the other, also where the box alone can't. Only one that fits into this very box is taken.
fn true_sides(half: Vector, yaw: f32, own: &[Vector]) -> [f32; 2] {
    let (c, s) = (yaw.cos().abs(), yaw.sin().abs());
    own.iter().find_map(|own| {
        let grown = (half[0] + half[1]) / ((own[0] + own[1]) * (c + s)).max(0.1);
        let [a, b] = [own[0] * grown, own[1] * grown];
        let near = |is: f32, should: f32| (is - should).abs() < 0.12 * should + 5.;
        (near(a * c + b * s, half[0]) && near(a * s + b * c, half[1]) && near(own[2] * grown, half[2])).then_some([a, b])
    }).unwrap_or_else(|| sides(half, yaw))
}

/// How long the two sides of something are that is turned by `yaw`, from the box around it: along its own two ways.
fn sides(half: Vector, yaw: f32) -> [f32; 2] {
    let (c, s) = (yaw.cos().abs(), yaw.sin().abs());
    let apart = c * c - s * s;
    if apart.abs() < 0.25 {
        return [half[0], half[1]];
    }
    [((half[0] * c - half[1] * s) / apart).max(1.), ((half[1] * c - half[0] * s) / apart).max(1.)]
}

/// What sort of door it is, by what it is called and how big it is.
fn kind(mesh: &str, half: Vector, wide: f32) -> Kind {
    let mesh = mesh.to_uppercase();
    if !["DOOR", "GATE", "HATCH", "SHUTTER", "PORTCULLIS"].iter().any(|word| mesh.contains(word)) {
        return Kind::Fades;
    }
    if wide > 150. || half[2] > 230. { Kind::Sinks } else { Kind::Swings }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Door {
    /// Where it is when it is so far open, and how it is turned.
    fn at(&self, open: f32) -> (Vector, [i32; 3]) {
        let open = smooth(open);
        match self.kind {
            Kind::Fades => (self.place, self.turn),
            Kind::Sinks => ([self.place[0], self.place[1], self.place[2] - 2. * self.half[2] * 0.97 * open], self.turn),
            Kind::Swings => {
                let angle = self.way * open * 1.75;
                let (x, y) = (self.place[0] - self.hinge[0], self.place[1] - self.hinge[1]);
                let (s, c) = angle.sin_cos();
                let turned = self.turn[1].wrapping_add((angle * 65536. / std::f32::consts::TAU) as i32);
                ([self.hinge[0] + x * c - y * s, self.hinge[1] + x * s + y * c, self.place[2]], [self.turn[0], turned, self.turn[2]])
            }
        }
    }

    /// How far somebody stands from it. In the middle of something large nobody stands before a door: then it is as far as the
    /// nearest of its sides.
    fn far(&self, from: Vector) -> f32 {
        const THICK: f32 = 120.;
        /// Half as wide as that both ways, and it is something around a hall; what blocks a passage is smaller.
        const HALL: f32 = 1200.;
        let (s, c) = (self.turn[1] as f32 * std::f32::consts::TAU / 65536.).sin_cos();
        let to = [from[0] - self.middle[0], from[1] - self.middle[1]];
        let out = [(to[0] * c + to[1] * s).abs() - self.sides[0], (to[1] * c - to[0] * s).abs() - self.sides[1]];
        // Its height counts from the feet: a door overhead is not here.
        let above = (self.middle[2] - self.half[2] - from[2] - 120.).max(from[2] - self.middle[2] - self.half[2]).max(0.);
        let deep = -out[0].max(out[1]);
        if deep > THICK && self.sides[0].min(self.sides[1]) > HALL { deep.hypot(above) } else { out[0].max(0.).hypot(out[1].max(0.)).hypot(above) }
    }

    /// How far somebody is out of the box it stood in when it was shut.
    fn out_of(&self, from: Vector) -> f32 {
        let (s, c) = (self.turn[1] as f32 * std::f32::consts::TAU / 65536.).sin_cos();
        let to = [from[0] - self.middle[0], from[1] - self.middle[1]];
        let out = [(to[0] * c + to[1] * s).abs() - self.sides[0], (to[1] * c - to[0] * s).abs() - self.sides[1], (from[2] - self.middle[2]).abs() - self.half[2] - 60.];
        out.iter().map(|part| part.max(0.).powi(2)).sum::<f32>().sqrt()
    }

    /// Whether this is only another layer of the same door, such as what glows in it.
    fn belongs_to(&self, other: &Door) -> bool {
        let wide = |door: &Door| door.sides[0].max(door.sides[1]);
        let apart = (self.middle[0] - other.middle[0]).hypot(self.middle[1] - other.middle[1]);
        apart < 0.55 * wide(self).min(wide(other)) && (self.middle[2] - other.middle[2]).abs() < 0.7 * (self.half[2] + other.half[2]) && wide(self) < 3. * wide(other) && wide(other) < 3. * wide(self)
    }

    /// The hinge is on the side the hero is not nearest to, and it swings away from the hero.
    fn swing_from(&mut self, hero: Vector) {
        let yaw = self.turn[1] as f32 * std::f32::consts::TAU / 65536.;
        let [a, b] = self.sides;
        let along = if a >= b { [yaw.cos(), yaw.sin()] } else { [-yaw.sin(), yaw.cos()] };
        let (wide, to) = (a.max(b), [hero[0] - self.middle[0], hero[1] - self.middle[1]]);
        let side = if to[0] * along[0] + to[1] * along[1] > 0. { -1. } else { 1. };
        self.hinge = [self.middle[0] + along[0] * wide * side, self.middle[1] + along[1] * wide * side];
        // The free edge is at minus `side` from the hinge: turning it the right way round takes it away from the hero.
        let across = along[0] * to[1] - along[1] * to[0];
        self.way = if across * -side > 0. { -1. } else { 1. };
    }
}

impl Seat {
    /// How far somebody stands from it, and the spot on it nearest to them.
    fn far(&self, from: Vector) -> (f32, Vector) {
        let (s, c) = self.yaw.sin_cos();
        // Along the seat, at a right angle to where one looks.
        let along = (from[0] - self.at[0]) * -s + (from[1] - self.at[1]) * c;
        let along = along.clamp(-self.half, self.half);
        let spot = [self.at[0] - s * along, self.at[1] + c * along, self.at[2]];
        let up = self.at[2] - from[2];
        if !(5. ..125.).contains(&up) {
            return (f32::MAX, spot);
        }
        ((from[0] - spot[0]).hypot(from[1] - spot[1]), spot)
    }

    /// Where the hero stands for its bottom to be on the seat, and where it looks. A bench without a back can be sat on from both sides.
    fn sit(&self, from: Vector) -> (Vector, f32) {
        let (_, spot) = self.far(from);
        let (s, c) = self.yaw.sin_cos();
        let other = !self.back && (from[0] - spot[0]) * c + (from[1] - spot[1]) * s < 0.;
        let yaw = if other { self.yaw + std::f32::consts::PI } else { self.yaw };
        let (s, c) = yaw.sin_cos();
        ([spot[0] + c * BEHIND, spot[1] + s * BEHIND, spot[2] - BOTTOM], yaw)
    }
}

impl Things {
    fn new() -> Self {
        Self { doors: Vec::new(), found: Vec::new(), looking: 0, looked: 0, classes: HashMap::new(), borders: Vec::new(), borders_found: Vec::new(), open: Vec::new(), seats: Vec::new(), sitting: Sitting::No, passage: Passage::default(), clock: 0., body: 0 }
    }

    /// The walls and the dome around a map, which nobody sees, hold whoever walks. Whoever flies gets through.
    unsafe fn borders(&mut self, flies: bool) {
        let base = BASE.load(Relaxed);
        for &(number, object) in &self.borders {
            // It may have gone with its map.
            if read::<i32>(base, OBJECTS + 8) as usize <= number || read::<usize>(read::<usize>(base, OBJECTS), 8 * number) != object {
                continue;
            }
            let open = self.open.contains(&object);
            if flies != open {
                solid(object, !flies);
                if flies {
                    self.open.push(object);
                    ways::log::say(&format!("the border {object:x} is open"));
                } else {
                    self.open.retain(|one| *one != object);
                }
            }
        }
    }

    /// Goes through everything there is, some of it in every picture.
    unsafe fn look(&mut self) {
        let base = BASE.load(Relaxed);
        let (all, many) = (read::<usize>(base, OBJECTS), read::<i32>(base, OBJECTS + 8).max(0) as usize);
        if self.looking == 0 && (inside::now() - self.looked < AGAIN && self.looked != 0 || all == 0) {
            return;
        }
        let end = (self.looking + LOOKS_AT).min(many);
        for number in self.looking..end {
            let object = read::<usize>(all, 8 * number);
            if object == 0 {
                continue;
            }
            let class = read::<usize>(object, CLASS);
            let what = if class == 0 { What::Else } else { *self.classes.entry(class).or_insert_with(|| match text(class).as_str() {
                "DCDoorPhysicsObject" => What::Door,
                "DCWorldBorderActor" => What::Border,
                _ => What::Else,
            }) };
            match what {
                What::Else => continue,
                What::Border => {
                    if !text(object).starts_with("Default__") {
                        self.borders_found.push((number, object));
                    }
                    continue;
                }
                What::Door => {}
            }
            if let Some(known) = self.doors.iter().find(|door| door.object == object && door.number == number) {
                self.found.push(known.clone());
            } else if let Some(door) = door(number, object) {
                self.found.push(door);
            }
        }
        self.looking = end;
        if end >= many {
            self.doors = std::mem::take(&mut self.found);
            self.borders = std::mem::take(&mut self.borders_found);
            self.open.retain(|open| self.borders.iter().any(|border| border.1 == *open));
            BORDERS.store(self.borders.len(), Relaxed);
            // Classes come and go with the maps.
            self.classes.retain(|_, what| *what != What::Else);
            (self.looking, self.looked) = (0, inside::now());
        }
    }

    /// The doors that move, a little further.
    unsafe fn swing(&mut self, seconds: f32) {
        let base = BASE.load(Relaxed);
        for door in &mut self.doors {
            let goal = if door.opens { 1. } else { 0. };
            if door.open == goal {
                continue;
            }
            // It may have gone with its map.
            if read::<i32>(base, OBJECTS + 8) as usize <= door.number || read::<usize>(read::<usize>(base, OBJECTS), 8 * door.number) != door.object {
                door.open = goal;
                continue;
            }
            // What was hidden once it was open is seen again when it shuts.
            if !door.opens && door.open == 1. && door.kind == Kind::Sinks {
                call(HIDE, door.object, &[NO]);
            }
            let step = seconds / DOOR_TAKES;
            door.open = if door.opens { (door.open + step).min(1.) } else { (door.open - step).max(0.) };
            if door.kind == Kind::Fades {
                door.open = goal;
                call(HIDE, door.object, &[if door.opens { YES } else { NO }]);
            } else {
                let (place, turn) = door.at(door.open);
                turn_to(door.object, turn);
                place_at(door.object, place);
                // Some don't let themselves be moved. They are simply gone, then.
                let is: Vector = read(door.object, PLACE);
                if door.opens && door.kind == Kind::Sinks && (is[2] - place[2]).abs() > 5. {
                    door.open = 1.;
                }
            }
            if door.opens && door.open == 1. && door.kind == Kind::Sinks {
                call(HIDE, door.object, &[YES]);
            }
            if !door.opens && door.open == 0. {
                blocks(door.object, true);
            }
        }
    }

    /// What the hero is next to: the nearest thing one can do something with.
    fn nearest(&self, hero: Vector) -> Option<(Near, usize, f32)> {
        let doors = self.doors.iter().enumerate().map(|(n, door)| (if door.opens { Near::Open } else { Near::Shut }, n, door.far(hero) / REACH_DOOR));
        let seats = self.seats.iter().enumerate().map(|(n, seat)| (Near::Seat, n, seat.far(hero).0 / REACH_SEAT));
        doors.chain(seats).filter(|one| one.2 < 1.).min_by(|a, b| a.2.total_cmp(&b.2))
    }

    unsafe fn act(&mut self, body: usize, near: Near, which: usize) {
        let hero: Vector = read(body, PLACE);
        if near == Near::Seat {
            let (to, yaw) = self.seats[which].sit(hero);
            put(body, BUMPS, read::<u32>(body, BUMPS) & !IN_WORLD);
            call(MOVES_BY, body, &[BYTE, HANGS]);
            let now = (read::<i32>(body, YAW) & 0xffff) as f32 * std::f32::consts::TAU / 65536.;
            self.sitting = Sitting::Down { since: self.clock, from: hero, to, yaw: [now, yaw] };
            tell("sit");
            return;
        }
        let opens = !self.doors[which].opens;
        self.turns(which, hero, opens);
        let door = &self.doors[which];
        if let Ok(mut told) = TURNED.lock() {
            told.push((door.middle, opens));
        }
        tell(if door.kind == Kind::Fades { "barrier" } else { "open" });
    }

    /// A door opens or shuts, with everything that belongs to it. `from`: where whoever does it stands.
    unsafe fn turns(&mut self, which: usize, from: Vector, opens: bool) {
        let one = self.doors[which].clone();
        for door in self.doors.iter_mut().filter(|door| door.object == one.object || door.belongs_to(&one)) {
            if door.opens == opens {
                continue;
            }
            door.opens = opens;
            if opens {
                if door.kind == Kind::Swings && door.open == 0. {
                    door.swing_from(from);
                }
                // At once: whoever pressed the button goes on.
                blocks(door.object, false);
            }
            ways::log::say(&format!("door {:?} at {:.0} {:.0} {:.0} sides {:.0} {:.0} opens {opens}", door.kind, door.middle[0], door.middle[1], door.middle[2], door.sides[0], door.sides[1]));
        }
    }

    /// What other players did to doors, the newest last. Each counts once.
    unsafe fn others_turn(&mut self) {
        let Ok(mut theirs) = THEIRS.lock() else { return };
        let mut still = Vec::new();
        for (at, opens, tries) in std::mem::take(&mut *theirs) {
            let there = self.doors.iter().position(|door| (0..3).all(|n| (door.middle[n] - at[n]).abs() < 60.));
            match there {
                // From the other side than its middle: it swings some way.
                Some(which) => self.turns(which, [at[0] + 60., at[1] + 60., at[2]], opens),
                // The map may not be there yet.
                None if tries < 600 => still.push((at, opens, tries + 1)),
                None => {}
            }
        }
        *theirs = still;
    }

    /// Leads the hero through a door that is open, if something holds it up there.
    unsafe fn passes(&mut self, body: usize, seconds: f32) {
        let here: Vector = read(body, PLACE);
        let went: Vector = std::array::from_fn(|n| here[n] - self.passage.last[n]);
        self.passage.last = here;
        // The game comes by twice for some pictures, the second time with nothing gone by.
        if seconds < 0.002 {
            return;
        }
        let to = wants_to(body, ways::flies());
        // How fast it gets on the way it wants to.
        let fast = to.map_or(0., |to| (0..3).map(|n| went[n] * to[n]).sum::<f32>() / seconds);
        let inside = self.doors.iter().any(|door| door.opens && door.out_of(here) < DOORWAY);
        match self.passage.through {
            None => {
                let held = inside && to.is_some() && fast < HELD && !crate::toss::goes_on() && !crate::smash::goes_on() && inside::doing(body) == inside::NO_MOVE;
                self.passage.held = if held { self.passage.held + seconds } else { 0. };
                if self.passage.held > PATIENCE {
                    let walks = !ways::flies();
                    if walks { floats(body, true) } else { ghost(body, true) }
                    (self.passage.through, self.passage.held, self.passage.out) = (Some((here, walks, 0.)), 0., None);
                    ways::log::say("something nobody sees is in the doorway: through it");
                }
            }
            Some((from, walks, rests)) => {
                let rests = if to.is_some() { 0. } else { rests + seconds };
                if !inside || rests > 0.4 {
                    if walks { floats(body, false) } else { ghost(body, false) }
                    (self.passage.through, self.passage.out) = (None, Some((from, self.clock, 0.)));
                    ways::log::say(&format!("out of the doorway, {:.0} cm on", far_apart(here, from)));
                    return;
                }
                self.passage.through = Some((from, walks, rests));
                if walks {
                    // The game puts whoever stands on something back on its feet.
                    floats(body, true);
                }
                if let (true, Some(to)) = (walks, to) {
                    put(body, SPEED, [to[0] * LEADS, to[1] * LEADS, 0f32]);
                    place_at(body, [here[0] + to[0] * LEADS * seconds, here[1] + to[1] * LEADS * seconds, here[2]]);
                }
            }
        }
        // It wants to go on and is in the middle of a wall: back to where it came from.
        if let Some((from, since, stuck)) = self.passage.out {
            let stuck = if to.is_some() && fast < HELD { stuck + seconds } else { 0. };
            self.passage.out = (self.clock - since < 1.5).then_some((from, since, stuck));
            if stuck > 0.4 {
                place_at(body, from);
                self.passage.out = None;
                ways::log::say("nothing is behind that door: back");
            }
        }
    }

    /// The hero sits, gets there, or gets up.
    unsafe fn sit(&mut self, body: usize, wants_up: bool) {
        match self.sitting {
            Sitting::No => {}
            Sitting::Down { since, from, to, yaw } => {
                let t = smooth((self.clock - since) / SITS_DOWN);
                let turn = (yaw[1] - yaw[0] + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                self.hold(body, std::array::from_fn(|n| from[n] + (to[n] - from[n]) * t), yaw[0] + turn * t);
                if wants_up && self.clock - since > SITS_DOWN {
                    // Back to where it came from: there is room there, and between a chair and its table there is none.
                    self.sitting = Sitting::Up { since: self.clock, from: to, to: [from[0], from[1], from[2] + 2.] };
                    tell("role-stop");
                }
            }
            Sitting::Up { since, from, to } => {
                let t = (self.clock - since) / GETS_UP;
                let yaw = (read::<i32>(body, YAW) & 0xffff) as f32 * std::f32::consts::TAU / 65536.;
                self.hold(body, std::array::from_fn(|n| from[n] + (to[n] - from[n]) * smooth(t)), yaw);
                if t >= 1. {
                    put(body, BUMPS, read::<u32>(body, BUMPS) | IN_WORLD);
                    call(MOVES_BY, body, &[BYTE, FALLS]);
                    self.sitting = Sitting::No;
                }
            }
        }
    }

    unsafe fn hold(&self, body: usize, at: Vector, yaw: f32) {
        put(body, SPEED, [0f32; 3]);
        place_at(body, at);
        turn_to(body, [0, (yaw * 65536. / std::f32::consts::TAU) as i32, 0]);
    }
}

fn far_apart(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt()
}

/// Which way the player steers a hero, if at all: along the ground, or any way for one who flies.
pub unsafe fn wants_to(body: usize, flies: bool) -> Option<Vector> {
    let way = read::<usize>(body, WAY_NOW);
    let controller = if way == 0 { 0 } else { read::<usize>(way, CONTROLLER) };
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
    if camera == 0 {
        return None;
    }
    let (aside, ahead, looks): (f32, f32, Vector) = (read(way, ASIDE), read(way, AHEAD), read(camera, FORWARD));
    steered(aside, ahead, looks, flies)
}

fn steered(aside: f32, ahead: f32, looks: Vector, flies: bool) -> Option<Vector> {
    let level = looks[0].hypot(looks[1]).max(0.01);
    if aside.hypot(ahead) < 0.3 || !looks.iter().all(|part| part.is_finite()) {
        return None;
    }
    let to = [looks[0] / level * ahead - looks[1] / level * aside, looks[1] / level * ahead + looks[0] / level * aside, if flies { looks[2] * ahead } else { 0. }];
    let long = to.iter().map(|part| part * part).sum::<f32>().sqrt().max(0.01);
    Some(to.map(|part| part / long))
}

/// A door as it stands on the map. None: not there any more, or only the pattern all doors are made from.
unsafe fn door(number: usize, object: usize) -> Option<Door> {
    let piece = read::<usize>(object, PIECE);
    if read::<u32>(object, TRUTHS) & GONE != 0 || piece == 0 {
        return None;
    }
    let (place, turn): (Vector, [i32; 3]) = (read(object, PLACE), read(object, TURN));
    let size: [f32; 6] = read(piece, SIZE);
    let (middle, half) = ([size[0], size[1], size[2]], [size[3], size[4], size[5]]);
    if text(object).starts_with("Default__") || !size.iter().all(|part| part.is_finite()) || half.iter().any(|part| !(0. ..3000.).contains(part)) || half[2] < 20. {
        return None;
    }
    let mesh = read::<usize>(piece, MESH);
    let [a, b] = true_sides(half, turn[1] as f32 * std::f32::consts::TAU / 65536., &own_sizes(mesh));
    let kind = kind(&if mesh == 0 { String::new() } else { text(mesh) }, half, a.max(b));
    Some(Door { number, object, kind, place, turn, middle, half, sides: [a, b], hinge: [place[0], place[1]], way: 1., open: 0., opens: false })
}

/// Once a picture, on the game's own time, for the player's own hero.
pub unsafe fn tick(body: usize, seconds: f32) {
    if BASE.load(Relaxed) == 0 {
        BASE.store(GetModuleHandleW(std::ptr::null()) as usize, Relaxed);
    }
    let Ok(mut things) = THINGS.lock() else { return };
    let things = things.get_or_insert_with(Things::new);
    things.clock += seconds;
    if std::mem::replace(&mut things.body, body) != body {
        things.sitting = Sitting::No;
        things.passage = Passage::default();
    }
    crate::tint::tick();
    crate::energy::tick(body);
    things.look();
    things.others_turn();
    things.swing(seconds);
    things.borders(ways::flies());
    let pressed = PRESSED.swap(false, Relaxed);
    let leaves = LEAVES.swap(false, Relaxed);
    let sits = !matches!(things.sitting, Sitting::No);
    things.sit(body, pressed || leaves);
    if !sits {
        things.passes(body, seconds);
    }
    // Nobody sits down in the middle of the end of the world, and the button is needed for getting away.
    let near = if sits || crate::doom::fights() { None } else { things.nearest(read(body, PLACE)) };
    if let (Some((near, which, _)), true) = (near, pressed && !sits) {
        // Only whoever stands can sit down; a door opens for anybody.
        if near != Near::Seat || read::<u8>(body, PHYSICS) == 1 {
            things.act(body, near, which);
        }
    }
    SITS.store(!matches!(things.sitting, Sitting::No), Relaxed);
    if let Ok(mut now) = NEAR.lock() {
        *now = match things.sitting {
            Sitting::Down { since, .. } if things.clock - since < TOLD => Some(Near::Sits),
            Sitting::No => near.map(|one| one.0).filter(|near| *near != Near::Seat || ways::on_foot()),
            _ => None,
        };
    }
}

/// For checks: what is around the hero.
pub fn told() -> String {
    THINGS.lock().ok().and_then(|things| things.as_ref().map(|things| {
        let doors: Vec<String> = things.doors.iter().map(|door| format!("{:?} at {:.0} {:.0} {:.0} half {:.0} {:.0} {:.0} sides {:.0} {:.0} yaw {:.0} open {:.2}", door.kind, door.middle[0], door.middle[1], door.middle[2], door.half[0], door.half[1], door.half[2], door.sides[0], door.sides[1], door.turn[1] as f32 * 360. / 65536., door.open)).collect();
        format!("things: {} seats, near {:?}, sitting {:?}, {} doors: {}", things.seats.len(), near(), things.sitting, doors.len(), doors.join("; "))
    })).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_door() -> Door {
        // A meter wide, along x, its place in its middle.
        Door { number: 0, object: 0, kind: Kind::Swings, place: [0., 0., 0.], turn: [0; 3], middle: [0., 0., 120.], half: [50., 5., 120.], sides: [50., 5.], hinge: [0.; 2], way: 1., open: 0., opens: false }
    }

    #[test]
    fn a_door_swings_away_from_whoever_opens_it() {
        for hero in [[10., -90., 0.], [10., 90., 0.], [-20., -90., 0.], [-20., 90., 0.]] {
            for turn in [0, 16384, -16384, 32768] {
                let mut door = a_door();
                door.turn[1] = turn;
                if turn.abs() == 16384 {
                    door.half = [5., 50., 120.];
                }
                let to = if turn.abs() == 16384 { [hero[1], hero[0], 0.] } else { hero };
                door.swing_from(to);
                let (place, turned) = door.at(1.);
                // Its middle is behind the wall now, on the other side than the hero, and the hinge stayed where it was.
                let across = if turn.abs() == 16384 { [place[0], to[0]] } else { [place[1], to[1]] };
                assert!(across[0] * across[1] < 0. && across[0].abs() > 35., "{hero:?} {turn} {place:?}");
                let far = (place[0] - door.hinge[0]).hypot(place[1] - door.hinge[1]);
                assert!((far - 50.).abs() < 0.5 && turned[1] != turn);
                assert_eq!(door.at(0.).0, door.place);
            }
        }
    }

    #[test]
    fn a_door_is_what_one_stands_before() {
        // Turned by 45 degrees, five meters wide: the box around it says nothing, what it is by itself does.
        let half = [(250. + 20.) * std::f32::consts::FRAC_1_SQRT_2, (250. + 20.) * std::f32::consts::FRAC_1_SQRT_2, 200.];
        let sides = true_sides(half, std::f32::consts::FRAC_PI_4, &[[300., 300., 9.], [125., 10., 100.]]);
        assert!((sides[0] - 250.).abs() < 1. && (sides[1] - 20.).abs() < 1., "{sides:?}");
        let door = Door { turn: [0, 8192, 0], half, sides, middle: [0., 0., 200.], ..a_door() };
        assert!(door.far([0., 0., 0.]) == 0. && door.far([70., -70., 0.]) < 90. && door.far([170., -20., 0.]) > 80.);
        // A dome around a whole hall is no door for whoever stands in the hall, but is one at its edge.
        let dome = Door { half: [2800., 2800., 2800.], sides: [2800., 2800.], middle: [0., 0., 0.], ..a_door() };
        assert!(dome.far([300., 0., 0.]) > REACH_DOOR && dome.far([2750., 0., 0.]) < REACH_DOOR && dome.far([2900., 0., 0.]) < REACH_DOOR);
        // Its glow stands in the same frame; the next door down the hall does not.
        let glow = Door { middle: [15., 15., 210.], sides: [230., 30.], ..door.clone() };
        assert!(glow.belongs_to(&door) && !Door { middle: [600., 0., 200.], ..door.clone() }.belongs_to(&door) && !dome.belongs_to(&door));
    }

    #[test]
    fn one_goes_where_one_steers() {
        // Looking along y and a little down.
        let ahead = steered(0., 1., [0., 0.9, -0.3], false).unwrap();
        assert!(ahead[1] > 0.99 && ahead[2] == 0.);
        assert!(steered(0., 1., [0., 0.9, -0.3], true).unwrap()[2] < -0.2);
        let aside = steered(1., 0., [1., 0., 0.], false).unwrap();
        assert!(aside[1] > 0.99);
        assert_eq!(steered(0.1, 0.1, [1., 0., 0.], false), None);
        // In the doorway, also when the door is thin; and not two meters before it.
        let door = a_door();
        assert!(door.out_of([0., 90., 20.]) < DOORWAY && door.out_of([0., 0., 100.]) == 0. && door.out_of([0., 205., 20.]) > DOORWAY);
    }

    #[test]
    fn what_others_do_counts_once() {
        let said = serde_json::json!([[901, [1., 2., 3.], true], [902, [1., 2., 3.], false]]);
        others(&said);
        others(&said);
        assert_eq!(THEIRS.lock().unwrap().iter().filter(|one| one.0 == [100., 200., 300.]).map(|one| one.1).collect::<Vec<_>>(), [true, false]);
    }

    #[test]
    fn what_sort_of_door_it_is() {
        assert_eq!(kind("EBLDPYR0183_ROOM_DOOR", [60., 6., 130.], 60.), Kind::Swings);
        assert_eq!(kind("EPRPPYR0352_DOORLARGE_ORNATE", [190., 20., 260.], 190.), Kind::Sinks);
        assert_eq!(kind("EPRPGEN0205_MAGIC_03", [190., 5., 200.], 190.), Kind::Fades);
        // The box around something that is turned half aside says nothing of its sides; otherwise it does.
        let [a, b] = sides([51.5, 22.1, 0.], 20f32.to_radians());
        assert!((a - 50.).abs() < 6. && b < 12., "{a} {b}");
    }

    #[test]
    fn one_sits_on_the_nearest_part_of_a_couch() {
        // Two meters wide, and one looks along x from it.
        let couch = Seat { at: [0., 0., 52.], yaw: 0., half: 100., back: true };
        let (far, spot) = couch.far([80., 60., 0.]);
        assert!((far - 80.).abs() < 0.1 && spot == [0., 60., 52.]);
        let (stands, yaw) = couch.sit([80., 60., 0.]);
        assert!((stands[0] - BEHIND).abs() < 0.1 && stands[1] == 60. && yaw == 0. && stands[2] == 52. - BOTTOM);
        // From behind one still looks away from the back. A bench without one can be sat on from both sides.
        assert_eq!(couch.sit([-80., 0., 0.]).1, 0.);
        let bench = Seat { back: false, ..couch };
        assert!((bench.sit([-80., 0., 0.]).1 - std::f32::consts::PI).abs() < 1e-3 && bench.sit([80., 0., 0.]).1 == 0.);
        // One on the floor above is not here.
        assert_eq!(couch.far([0., 0., -300.]).0, f32::MAX);
    }

    #[test]
    fn a_door_overhead_is_not_here() {
        let door = a_door();
        assert!(door.far([0., 60., 0.]) < 60. && door.far([0., 60., -600.]) > REACH_DOOR && door.far([300., 0., 0.]) > REACH_DOOR);
    }
}
