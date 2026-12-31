//! Whose effect the game is drawing right now: one of a power, or another one. For the colours of the powers (`tint`).
//!
//! Everything that burns, glows and flies in DCUO is a "ParticleSystemComponent". The engine has one function that draws such a thing,
//! whatever it is made of: sprites, beams, models, light. That function is found while the game runs, and goes through `draws` then:
//! what the game hands to Direct3D meanwhile belongs to that one effect, and its name and whose it is can be read.
//!
//! How it is found: an effect knows its entry in the scene, and that one knows what draws it. The table of functions of that is known
//! with this; and which of them is the one that draws shows who called when a sprite comes along (`called`).
use crate::hooks;
use crate::inside::read;
use crate::{graphics, things, ways};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, RtlCaptureStackBackTrace};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// In an effect: what it stands in, whose it is, and which one it is.
const IN: usize = 0x3c;
const OWNER: usize = 0x74;
const TEMPLATE: usize = 0x224;
/// The game's program: how many sections it has and where they are noted.
const NEW_HEADER: usize = 0x3c;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Whose {
    /// Nothing of the kind.
    Nobody,
    Power,
    /// Of the city, of how somebody moves, of a weapon, or of another player.
    Other,
}

/// Where things are: the entry in the scene, in an effect; in the entry the effect, and what draws it; and there the entry again.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Ways {
    entry: usize,
    effect: usize,
    drawer: usize,
    back: usize,
    table: usize,
}

struct Found {
    ways: Ways,
    /// The functions of that table, by where they begin in the program; and how often each was seen to draw.
    functions: Vec<usize>,
    votes: Vec<u32>,
}

/// 0: looks for the table; 1: for the function; 2: works; 3: can't.
static STEP: AtomicU32 = AtomicU32::new(0);
static FOUND: Mutex<Option<Found>> = Mutex::new(None);
static WAYS: OnceLock<Ways> = OnceLock::new();
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static KNOWN: Mutex<Option<HashMap<usize, (usize, usize, Whose)>>> = Mutex::new(None);
/// The names of what was drawn, for finding out (`tint::spy`).
static NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());

thread_local! {
    static NOW: Cell<Whose> = const { Cell::new(Whose::Nobody) };
}

pub fn now() -> Whose {
    NOW.get()
}

pub fn works() -> bool {
    STEP.load(Relaxed) == 2
}

pub fn names() -> Vec<String> {
    NAMES.lock().map(|names| names.clone()).unwrap_or_default()
}

// --- the game's program --------------------------------------------------------------------------------------

struct Program {
    base: usize,
    size: usize,
    code: Vec<(usize, usize)>,
    /// What the program says of its functions: where they begin, end, and more.
    list: (usize, usize),
}

fn program() -> &'static Program {
    static PROGRAM: OnceLock<Program> = OnceLock::new();
    PROGRAM.get_or_init(|| unsafe {
        let base = GetModuleHandleW(std::ptr::null()) as usize;
        let header = base + read::<u32>(base, NEW_HEADER) as usize;
        let (many, optional) = (usize::from(read::<u16>(header, 6)), usize::from(read::<u16>(header, 20)));
        let sections = header + 24 + optional;
        let code = (0..many).map(|n| sections + 40 * n).filter(|one| read::<u32>(*one, 36) & 0x2000_0000 != 0).map(|one| (read::<u32>(one, 12) as usize, read::<u32>(one, 8) as usize)).collect();
        // The fourth of its tables is that of the functions.
        let list = (read::<u32>(header, 24 + 112 + 8 * 3) as usize, read::<u32>(header, 24 + 112 + 8 * 3 + 4) as usize / 12);
        Program { base, size: read::<u32>(header, 24 + 56) as usize, code, list }
    })
}

impl Program {
    fn has(&self, at: usize) -> bool {
        (self.base..self.base + self.size).contains(&at)
    }

    fn runs(&self, at: usize) -> bool {
        at > self.base && self.code.iter().any(|(first, long)| (*first..first + long).contains(&(at - self.base)))
    }

    /// Where the function begins that this place is in.
    unsafe fn begin(&self, at: usize) -> Option<usize> {
        let at = u32::try_from(at.checked_sub(self.base)?).ok()?;
        let row = |n: usize| read::<[u32; 3]>(self.base + self.list.0, 12 * n);
        let (mut low, mut high) = (0, self.list.1);
        while low < high {
            let middle = (low + high) / 2;
            if row(middle)[0] <= at { low = middle + 1 } else { high = middle }
        }
        let mut one = row(low.checked_sub(1)?);
        if at >= one[1] {
            return None;
        }
        // A function can be in several parts, each of which says which one comes before it.
        for _ in 0..32 {
            let about = self.base + (one[2] & !1) as usize;
            if one[2] & 1 == 0 && read::<u8>(about, 0) >> 3 & 4 == 0 {
                break;
            }
            one = if one[2] & 1 != 0 { read(about, 0) } else { read(about, 4 + 2 * ((usize::from(read::<u8>(about, 2)) + 1) & !1)) };
        }
        Some(self.base + one[0] as usize)
    }
}

/// Looks at memory nobody promised to be there.
unsafe fn peek<const N: usize>(at: usize) -> Option<[u8; N]> {
    if !(0x1_0000..0x7fff_ffff_0000).contains(&at) {
        return None;
    }
    let (mut bytes, mut read) = ([0u8; N], 0);
    (ReadProcessMemory(GetCurrentProcess(), at as *const _, bytes.as_mut_ptr().cast(), N, &mut read) != 0 && read == N).then_some(bytes)
}

fn word(bytes: &[u8], at: usize) -> usize {
    usize::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or_default())
}

// --- finding it ----------------------------------------------------------------------------------------------

/// On the game's own time, until it works.
pub unsafe fn tick() {
    static TRIES: AtomicU32 = AtomicU32::new(0);
    static TURN: AtomicU32 = AtomicU32::new(0);
    if STEP.load(Relaxed) != 0 || ways::body().is_none() || TURN.fetch_add(1, Relaxed) % 90 != 0 {
        return;
    }
    let program = program();
    let objects = things::every();
    let known: HashSet<usize> = objects.iter().copied().collect();
    let mut classes = HashMap::<usize, bool>::new();
    let mut votes = HashMap::<Ways, u32>::new();
    let (mut effects, mut entries) = (0, 0);
    for effect in &objects {
        let class = things::class(*effect);
        if class == 0 || !known.contains(&class) || !*classes.entry(class).or_insert_with(|| things::text(class).eq_ignore_ascii_case("ParticleSystemComponent")) || !known.contains(&read(*effect, OWNER)) {
            continue;
        }
        effects += 1;
        if entries >= 60 {
            break;
        }
        let Some(own) = peek::<0x240>(*effect) else { continue };
        let mut any = false;
        for entry in (0x50..0x238).step_by(4) {
            let place = word(&own, entry);
            if known.contains(&place) || program.has(place) {
                continue;
            }
            let Some(there) = peek::<0x80>(place) else { continue };
            for of in (0..0x40).step_by(4).filter(|of| word(&there, *of) == *effect) {
                for drawer in (0..0x78).step_by(4).filter(|drawer| *drawer != of) {
                    let who = word(&there, drawer);
                    if known.contains(&who) || program.has(who) || who == place {
                        continue;
                    }
                    let Some(who) = peek::<0x48>(who) else { continue };
                    let table = word(&who, 0);
                    if !program.has(table) || program.runs(table) {
                        continue;
                    }
                    for back in (8..0x40).step_by(4).filter(|back| word(&who, *back) == place) {
                        any = true;
                        *votes.entry(Ways { entry, effect: of, drawer, back, table: table - program.base }).or_default() += 1;
                    }
                }
            }
        }
        entries += u32::from(any);
    }
    let mut votes: Vec<_> = votes.into_iter().collect();
    votes.sort_by_key(|one| std::cmp::Reverse(one.1));
    let tries = TRIES.fetch_add(1, Relaxed);
    if tries % 10 == 0 || votes.first().is_some_and(|one| one.1 >= 3) {
        graphics::note(&format!("power colors: {effects} effects, {entries} of them drawn; ways {:x?}", &votes[..votes.len().min(5)]));
    }
    match votes.first() {
        Some((ways, many)) if *many >= 3 => {
            let table = program.base + ways.table;
            let functions: Vec<usize> = (0..96).map(|n| read::<usize>(table, 8 * n)).take_while(|there| program.runs(*there)).collect();
            graphics::note(&format!("power colors: {} functions in the table", functions.len()));
            if let Ok(mut found) = FOUND.lock() {
                *found = Some(Found { ways: *ways, votes: vec![0; functions.len()], functions });
                STEP.store(1, Relaxed);
            }
        }
        _ if tries > 120 => STEP.store(3, Relaxed),
        _ => {}
    }
}

/// The game draws a sprite: who told it to?
pub unsafe fn called() {
    if STEP.load(Relaxed) != 1 {
        return;
    }
    static LOOKS: AtomicU32 = AtomicU32::new(0);
    let Ok(mut found) = FOUND.lock() else { return };
    let Some(found) = &mut *found else { return };
    let program = program();
    let mut frames = [std::ptr::null_mut(); 60];
    let many = RtlCaptureStackBackTrace(0, 60, frames.as_mut_ptr(), std::ptr::null_mut());
    for frame in frames.iter().take(usize::from(many)).map(|frame| *frame as usize).filter(|frame| program.runs(*frame)) {
        if let Some(n) = program.begin(frame - 1).and_then(|begin| found.functions.iter().position(|one| *one == begin)) {
            found.votes[n] += 1;
        }
    }
    let looks = LOOKS.fetch_add(1, Relaxed) + 1;
    if looks < 60 {
        return;
    }
    let best = (0..found.votes.len()).max_by_key(|n| found.votes[*n]).filter(|n| found.votes[*n] >= 20);
    if looks == 60 || looks % 2000 == 0 || best.is_some() {
        let seen: Vec<_> = found.votes.iter().enumerate().filter(|one| *one.1 > 0).collect();
        graphics::note(&format!("power colors: {many} calls deep, drawn by {seen:?} of {looks}"));
    }
    if let Some(best) = best {
        let _ = WAYS.set(found.ways);
        ORIGINAL.store(found.functions[best], Relaxed);
        STEP.store(2, Relaxed);
        hooks::write((program.base + found.ways.table + 8 * best) as *mut usize, draws as *const () as usize);
    } else if looks > 20_000 {
        STEP.store(3, Relaxed);
    }
}

// --- and what it is good for ---------------------------------------------------------------------------------

/// The game draws one effect. What it is told is none of our business, and goes on as it came.
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn draws(drawer: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize) -> usize {
    let before = NOW.replace(whose(drawer));
    let result = std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize>(ORIGINAL.load(Relaxed))(drawer, a, b, c, d, e, f, g);
    NOW.set(before);
    result
}

unsafe fn whose(drawer: usize) -> Whose {
    let Some(ways) = WAYS.get() else { return Whose::Nobody };
    let entry = read::<usize>(drawer, ways.back);
    let effect = if entry == 0 { 0 } else { read::<usize>(entry, ways.effect) };
    if effect == 0 {
        return Whose::Nobody;
    }
    let (template, owner) = (read::<usize>(effect, TEMPLATE), read::<usize>(effect, OWNER));
    let Ok(mut known) = KNOWN.lock() else { return Whose::Nobody };
    let known = known.get_or_insert_with(HashMap::new);
    if let Some((_, _, whose)) = known.get(&effect).filter(|one| (one.0, one.1) == (template, owner)) {
        return *whose;
    }
    let of = |object: usize| if object == 0 { String::new() } else { things::text(object).to_uppercase() };
    let kind = |object: usize| if object == 0 { String::new() } else { of(things::class(object)) };
    let (name, holder) = (of(template), if owner == 0 { read::<usize>(effect, IN) } else { owner });
    let mut packet = template;
    for _ in 0..8 {
        match if packet == 0 { 0 } else { read::<usize>(packet, IN) } {
            0 => break,
            next => packet = next,
        }
    }
    let (packet, holds) = (of(packet), kind(holder));
    let mine = ways::body().is_none_or(|body| body == holder);
    let whose = judge(&packet, &name, &holds, mine);
    if known.len() > 4000 {
        known.clear();
    }
    known.insert(effect, (template, owner, whose));
    if let Ok(mut names) = NAMES.lock() {
        let line = format!("{whose:?} {packet}.{name} of {holds}{}", if mine { " (the hero)" } else { "" });
        if names.len() < 3000 && !names.contains(&line) {
            names.push(line);
        }
    }
    whose
}

/// What is not of a power, by its name: how one runs, flies, jumps, lands and comes in, what a weapon leaves in the air, levels, and
/// the city.
const OTHERS: [&str; 14] = ["FXENV", "SMASH_GROUND_PLAYER", "FX_ENTRY", "TRAIL_RUN", "LIGHTNING_LIMBS", "HANDED_TRAIL", "WEAPON", "FXWPN", "SPEEDFORCE", "FLIGHT", "ACROBAT", "LEVELUP", "TELEPORT", "MOVEMENT"];

fn judge(packet: &str, name: &str, holder: &str, mine: bool) -> Whose {
    let power = packet.starts_with("DCFXPOW") || name.starts_with("FXPOW") || name.starts_with("FXPWR");
    let other = holder == "EMITTER" || holder.starts_with("DCCHARACTERPLAYER") && !mine || !power && OTHERS.iter().any(|word| packet.contains(word) || name.contains(word));
    if other { Whose::Other } else { Whose::Power }
}
