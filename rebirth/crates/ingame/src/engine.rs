//! Quality beyond the game's own menu. DCUO keeps its graphics settings in one object and has one function that takes new
//! ones over: sizes of shadows, how far away their updates go, how sharp the ground stays. The menu's highest level is far
//! below what a graphics card of today can do, so the same function gets larger numbers here.
//!
//! This only happens in the version of DCGAME.EXE it was written for, and only with values in it that make sense. The file
//! `trying-engine` is there while a change is fresh: when the game closes on it, the next start leaves the engine alone.
use crate::graphics::{note, Try};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Diagnostics::Debug::IMAGE_NT_HEADERS64;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemServices::IMAGE_DOS_HEADER;

/// When the program was built, where it keeps its settings, and the function that takes new ones with its first bytes.
const BUILT: u32 = 0x6b0f_a230;
const SETTINGS: usize = 0x1fe_fa30;
const APPLY: usize = 0x37_a720;
const APPLY_BEGINS: [u8; 24] = [0x48, 0x8b, 0xc4, 0x44, 0x89, 0x40, 0x18, 0x53, 0x55, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x81, 0xec, 0x68, 0x04];
/// The values start this far into the object, and are so many bytes.
const VALUES: usize = 8;
const SIZE: usize = 0x508;

const DETAIL_MODE: usize = 0;
const DECAL_DISTANCE: usize = 0x18;
const ANISOTROPY: usize = 0x460;
const FOLIAGE: usize = 0x468;
const WIDTH: usize = 0x478;
const FILTER_QUALITY: usize = 0x494;
const SHADOW_LEAST: usize = 0x498;
const SHADOW_MOST: usize = 0x49c;
const SHADOW_TEXELS: usize = 0x4a0;
/// Distances up to which shadows are redrawn often, and between which they fade. After each comes its square.
const DISTANCES: [usize; 3] = [0x4cc, 0x4d4, 0x4dc];
/// Seconds between two updates of a shadow, near and far.
const UPDATE_NEAR: usize = 0x4e4;
const UPDATE_FAR: usize = 0x4e8;

/// What each level asks for: pixels along the side of a shadow, how many for each on the screen, better edges, how much
/// further away, seconds between updates near and far, and how much further decals and plants are seen.
struct Level(i32, f32, i32, f32, f32, f32, f32);
const LEVELS: [Level; 3] = [Level(512, 1.4, 0, 1.25, 0.3, 2.5, 1.25), Level(1024, 1.7, 1, 1.6, 0.1, 1.0, 1.75), Level(2048, 2.2, 1, 2.2, 0.034, 0.4, 2.5)];

static WANTED: AtomicU8 = AtomicU8::new(0);
/// The scene has been on screen for a while.
pub static STEADY: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<State> = Mutex::new(State { known: None, own: None, ours: None, last: None, trying: None, given_up: false });

struct State {
    known: Option<bool>,
    /// The values the game had by itself, and what was made of them.
    own: Option<Vec<u8>>,
    ours: Option<Vec<u8>>,
    last: Option<Instant>,
    trying: Option<Instant>,
    given_up: bool,
}

/// 0: as the game has it.
pub fn want(level: u8) {
    WANTED.store(level.min(LEVELS.len() as u8), Relaxed);
}

/// Whether this is the version of the game all of this was written for.
pub unsafe fn check(base: *const u8) -> bool {
    let header = base.add((*base.cast::<IMAGE_DOS_HEADER>()).e_lfanew as usize).cast::<IMAGE_NT_HEADERS64>();
    (*header).FileHeader.TimeDateStamp == BUILT && std::slice::from_raw_parts(base.add(APPLY), APPLY_BEGINS.len()) == APPLY_BEGINS
}

fn number(values: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([values[at], values[at + 1], values[at + 2], values[at + 3]])
}

fn part(values: &[u8], at: usize) -> f32 {
    f32::from_bits(number(values, at) as u32)
}

fn put(values: &mut [u8], at: usize, four: [u8; 4]) {
    values[at..at + 4].copy_from_slice(&four);
}

/// Whether these are the settings of a running game and not something else at that place.
fn sensible(values: &[u8]) -> bool {
    (0..=2).contains(&number(values, DETAIL_MODE)) && (0..=16).contains(&number(values, ANISOTROPY)) && (320..=16384).contains(&number(values, WIDTH)) && (16..=8192).contains(&number(values, SHADOW_MOST))
        && (1..=number(values, SHADOW_MOST)).contains(&number(values, SHADOW_LEAST)) && (0.1..100.).contains(&part(values, SHADOW_TEXELS)) && (1. ..1e7).contains(&part(values, DISTANCES[0]))
}

/// The game's values with a level's larger ones. Nothing gets worse than the game had it.
fn better(own: &[u8], level: &Level) -> Vec<u8> {
    let mut new = own.to_vec();
    let whole = |new: &mut Vec<u8>, at: usize, value: i32| put(new, at, value.max(number(own, at)).to_le_bytes());
    let real = |new: &mut Vec<u8>, at: usize, value: f32| put(new, at, value.to_le_bytes());
    whole(&mut new, SHADOW_MOST, level.0);
    whole(&mut new, FILTER_QUALITY, level.2);
    whole(&mut new, ANISOTROPY, 16);
    real(&mut new, SHADOW_TEXELS, level.1.max(part(own, SHADOW_TEXELS)));
    for at in DISTANCES {
        let far = part(own, at) * level.3;
        real(&mut new, at, far);
        real(&mut new, at + 4, far * far);
    }
    real(&mut new, UPDATE_NEAR, level.4.min(part(own, UPDATE_NEAR)));
    real(&mut new, UPDATE_FAR, level.5.min(part(own, UPDATE_FAR)));
    for at in [DECAL_DISTANCE, FOLIAGE] {
        real(&mut new, at, part(own, at) * level.6);
    }
    new
}

/// Once a second, on the thread that runs the game: only there its settings may change.
pub unsafe fn tick() {
    // Never waits for it: what is applied below may change the window, and the game then gets this very message again while it is at it.
    // (It stood still for good when somebody chose another resolution in DCUO's menu.)
    let Ok(mut state) = STATE.try_lock() else { return };
    let state = &mut *state;
    let base = GetModuleHandleW(std::ptr::null()) as *mut u8;
    let known = *state.known.get_or_insert_with(|| {
        let known = check(base);
        note(&format!("engine: {}", if known { "this version of the game is known" } else { "another version of the game: its engine is left alone" }));
        known
    });
    if state.trying.is_some_and(|since| since.elapsed() > Duration::from_secs(25)) {
        state.trying = None;
        Try::Engine.worked();
        note("engine: the new settings hold");
    }
    if !known || state.given_up || !STEADY.load(Relaxed) || state.last.is_some_and(|last| last.elapsed() < Duration::from_secs(4)) {
        return;
    }
    let now = std::slice::from_raw_parts(base.add(SETTINGS + VALUES), SIZE).to_vec();
    if !sensible(&now) {
        state.given_up = true;
        note("engine: what is in the place of the settings makes no sense, so they are left alone");
        return;
    }
    if state.ours.as_ref() != Some(&now) {
        // The game set them itself: at its start, or in its own menu.
        (state.own, state.ours) = (Some(now.clone()), None);
    }
    let Some(own) = &state.own else { return };
    let new = match WANTED.load(Relaxed) {
        0 => own.clone(),
        level => better(own, &LEVELS[level as usize - 1]),
    };
    if new == now {
        return;
    }
    note(&format!("engine: shadows {} -> {}, updates every {:.2} -> {:.2} s, texels {:.2} -> {:.2}, filter {} -> {}", number(&now, SHADOW_MOST), number(&new, SHADOW_MOST), part(&now, UPDATE_NEAR), part(&new, UPDATE_NEAR),
        part(&now, SHADOW_TEXELS), part(&new, SHADOW_TEXELS), number(&now, FILTER_QUALITY), number(&new, FILTER_QUALITY)));
    Try::Engine.begins();
    (state.last, state.trying) = (Some(Instant::now()), Some(Instant::now()));
    // 0 at the end: they are for now, and are not written to the game's files.
    std::mem::transmute::<*mut u8, unsafe extern "system" fn(*mut u8, *const u8, i32)>(base.add(APPLY))(base.add(SETTINGS), new.as_ptr(), 0);
    let after = std::slice::from_raw_parts(base.add(SETTINGS + VALUES), SIZE).to_vec();
    note(&format!("engine: shadows are now {}", number(&after, SHADOW_MOST)));
    // The game may correct some of them. What it made of them is what is ours.
    state.ours = Some(after);
}
