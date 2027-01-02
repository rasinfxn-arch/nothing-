//! Whose effect the game is drawing right now: one of a power, or another one. For the colours of the powers (`tint`).
//!
//! Everything that burns, glows and flies in DCUO is a "ParticleSystemComponent". The engine has one function that draws such a thing,
//! whatever it is made of: sprites, beams, models, light. That function is found while the game runs, and goes through `draws` then:
//! what the game hands to Direct3D meanwhile belongs to that one effect, and its name and whose it is can be read.
//!
//! How it is found: an effect knows its entry in the scene, and that one knows what draws it. The table of functions of that is known
//! with this; and which of them is the one that draws shows who called when a sprite comes along (`called`).
use crate::hooks;
use crate::inside::{self, read, PLACE};
use crate::tint::{self, Hero};
use crate::{graphics, peers, things, ways};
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
/// And the middle of what there is of it.
const MIDDLE: usize = 0x120;
/// So near to where another player's hero should be is that one's body: it goes on moving in between.
const BESIDE: f32 = 250.;
/// Whoever used a power that many seconds ago may still have something of it flying around.
const ACTS: f32 = 4.;
/// The game's program: how many sections it has and where they are noted.
const NEW_HEADER: usize = 0x3c;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Whose {
    /// Nothing of the kind.
    Nobody,
    /// Of this hero's power: 0 is the hero here, the others go by the numbers of their players (`tint::Hero`).
    Power(u8),
    /// Of an aura that hero wears: an effect of the game, or a skin around its body.
    Aura(u8),
    Skin(u8),
    /// Of the city, of how somebody moves, or of a weapon.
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
static KNOWN: Mutex<Option<HashMap<usize, Known>>> = Mutex::new(None);
/// Which of the functions in such a table draws.
static DRAWS: AtomicUsize = AtomicUsize::new(usize::MAX);
/// The pieces of heroes that are auras, and whose; and the tables of what draws them, with the function that was there.
static SKINS: Mutex<Vec<(usize, u8)>> = Mutex::new(Vec::new());
static TABLES: [(AtomicUsize, AtomicUsize); 4] = [const { (AtomicUsize::new(0), AtomicUsize::new(0)) }; 4];
/// Where a body has its number, the one the servers call it by: 0 as long as nobody knows.
static NUMBER_AT: AtomicUsize = AtomicUsize::new(0);

/// What was found out about an effect: which one it was and what held it then; since when it is drawn, when it was looked at, and when it
/// was drawn last. The game takes the same ones again and again, for anybody.
struct Known {
    /// Whose aura it may turn out to be.
    worn: Option<u8>,
    template: usize,
    holder: usize,
    whose: Whose,
    since: u64,
    looked: u64,
    drawn: u64,
}
/// An effect that was not drawn for so many milliseconds is a new one. In its first moments it is looked at again: the server may only just
/// have said who did something.
const GONE: u64 = 400;
const NEW: u64 = 300;
/// What has been on a hero for so long without a power belongs to what it wears.
const WORN: u64 = 7000;
const AGAIN: u64 = 60;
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
    if STEP.load(Relaxed) == 2 {
        static SOON: AtomicU32 = AtomicU32::new(0);
        if SOON.fetch_add(1, Relaxed) % 120 == 0 {
            skins();
        }
        return;
    }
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
        DRAWS.store(best, Relaxed);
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

/// The same for a skin around somebody's body.
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn draws_skin(drawer: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize) -> usize {
    let table = read::<usize>(drawer, 0);
    let original = TABLES.iter().find(|one| one.0.load(Relaxed) == table).map_or(0, |one| one.1.load(Relaxed));
    let entry = WAYS.get().map_or(0, |ways| read::<usize>(drawer, ways.back));
    let piece = if entry == 0 { 0 } else { read::<usize>(entry, WAYS.get().map_or(0, |ways| ways.effect)) };
    let who = SKINS.lock().ok().and_then(|skins| skins.iter().find(|one| one.0 == piece).map(|one| one.1));
    let before = NOW.get();
    if let Some(who) = who {
        NOW.set(Whose::Skin(who));
    }
    let result = std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize>(original)(drawer, a, b, c, d, e, f, g);
    NOW.set(before);
    result
}

/// Looks which pieces of the heroes are auras, by the names of their meshes, and has them drawn by way of `draws_skin`.
unsafe fn skins() {
    let (Some(ways), Some(body)) = (WAYS.get(), ways::body()) else { return };
    let heroes = tint::heroes();
    let (program, objects) = (program(), things::every());
    let known: HashSet<usize> = objects.iter().copied().collect();
    let mut kinds: HashMap<usize, bool> = HashMap::new();
    let mut found = Vec::new();
    for piece in &objects {
        let class = things::class(*piece);
        if class == 0 || !known.contains(&class) || !*kinds.entry(class).or_insert_with(|| { let name = things::text(class); name.contains("MeshComponent") || name.contains("SkelComponent") }) {
            continue;
        }
        let owner = read::<usize>(*piece, OWNER);
        let who = if owner == body { Some(0) } else if owner == 0 || heroes.is_empty() || !known.contains(&owner) || !things::text(things::class(owner)).to_uppercase().starts_with("DCCHARACTER") { None } else { friend(owner, &heroes) };
        let Some(who) = who else { continue };
        // The mesh it shows is the first thing of that kind it names.
        let Some(own) = peek::<0x400>(*piece) else { continue };
        let mesh = (0x50..0x3f8).step_by(4).map(|at| word(&own, at)).find(|one| known.contains(one) && things::text(things::class(*one)).ends_with("Mesh"));
        let Some(name) = mesh.map(|mesh| things::text(mesh).to_uppercase()) else { continue };
        let is = is_aura(&name);
        if let Ok(mut names) = NAMES.lock() {
            let line = format!("{}{name} worn by {}", if is { "Aura " } else { "" }, if who == 0 { "the hero".to_owned() } else { format!("player {who}") });
            if names.len() < 3000 && !names.contains(&line) {
                graphics::note(&format!("aura colors: {line}"));
                names.push(line);
            }
        }
        if !is {
            continue;
        }
        found.push((*piece, who));
        let entry = word(&own, ways.entry);
        let drawer = if entry == 0 { 0 } else { peek::<0x80>(entry).filter(|there| word(there, ways.effect) == *piece).map_or(0, |there| word(&there, ways.drawer)) };
        let Some(there) = (drawer != 0).then(|| peek::<0x48>(drawer)).flatten().filter(|there| word(there, ways.back) == entry) else { continue };
        let (table, place) = (word(&there, 0), 8 * DRAWS.load(Relaxed));
        if !program.has(table) || program.runs(table) || TABLES.iter().any(|one| one.0.load(Relaxed) == table) {
            continue;
        }
        let function = read::<usize>(table, place);
        if let Some(free) = TABLES.iter().find(|one| one.0.load(Relaxed) == 0).filter(|_| program.runs(function)) {
            free.1.store(function, Relaxed);
            free.0.store(table, Relaxed);
            graphics::note(&format!("aura colors: {name} is drawn by way of table {:x}", table - program.base));
            hooks::write((table + place) as *mut usize, draws_skin as *const () as usize);
        }
    }
    if let Ok(mut skins) = SKINS.lock() {
        *skins = found;
    }
}

/// Whether something somebody wears is an aura, by its name.
fn is_aura(name: &str) -> bool {
    name.contains("AURA")
}

unsafe fn whose(drawer: usize) -> Whose {
    let Some(ways) = WAYS.get() else { return Whose::Nobody };
    let entry = read::<usize>(drawer, ways.back);
    let effect = if entry == 0 { 0 } else { read::<usize>(entry, ways.effect) };
    if effect == 0 {
        return Whose::Nobody;
    }
    let (template, owner, now) = (read::<usize>(effect, TEMPLATE), read::<usize>(effect, OWNER), inside::now());
    let Ok(mut known) = KNOWN.lock() else { return Whose::Nobody };
    let known = known.get_or_insert_with(HashMap::new);
    let mut since = now;
    if let Some(one) = known.get_mut(&effect).filter(|one| (one.template, one.holder) == (template, owner)) {
        let old = now - std::mem::replace(&mut one.drawn, now) < GONE;
        if old && (one.looked >= one.since + NEW || now < one.looked + AGAIN) {
            // What has hung on a hero all the time, and no power was used in a while: that is worn.
            if let Some(who) = one.worn.filter(|who| now - one.since > WORN && tint::idle(*who) * 1000. > WORN as f32) {
                one.whose = Whose::Aura(who);
                one.worn = None;
            }
            return one.whose;
        }
        if old {
            since = one.since;
        }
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
    let heroes = tint::heroes();
    let mine = ways::body().is_none_or(|body| body == holder);
    // Another player's hero is a person of the city for the game (`peers::person` in the server).
    let friend = if mine || heroes.is_empty() || !holds.starts_with("DCCHARACTER") { None } else { friend(holder, &heroes) };
    let mut whose = judge(&packet, &name, &holds, mine || friend.is_some());
    if whose == Whose::Power(0) && !heroes.is_empty() {
        let holder = if mine { Some(0) } else { friend };
        whose = Whose::Power(caster(&heroes, holder, power_of(&packet, &name), |who| far(who, read(effect, MIDDLE))));
    }
    // An aura somebody wears says so, or it is there for long.
    let on = if mine && ways::body().is_some() { Some(0) } else { friend };
    let marked = power_of(&packet, &name).is_some();
    let mut worn = None;
    if let (Whose::Power(_), Some(who), false) = (whose, on, marked) {
        if is_aura(&packet) || is_aura(&name) || packet.contains("TRINKET") || name.contains("TRINKET") {
            whose = Whose::Aura(who);
        } else {
            worn = Some(who);
        }
    }
    if known.len() > 4000 {
        known.clear();
    }
    known.insert(effect, Known { worn, template, holder: owner, whose, since, looked: now, drawn: now });
    if let Ok(mut names) = NAMES.lock() {
        let line = format!("{whose:?} {packet}.{name} of {holds}{}", if mine { " (the hero)".into() } else { friend.map_or(String::new(), |who| format!(" (player {who})")) });
        if names.len() < 3000 && !names.contains(&line) {
            // The first few of another player's are worth a line in the log: so one sees there that it works.
            if matches!(whose, Whose::Aura(_)) {
                graphics::note(&format!("aura colors: {line}"));
            }
            if matches!(whose, Whose::Power(who) if who != 0) && names.iter().filter(|name| name.starts_with("Power(") && !name.starts_with("Power(0)")).count() < 12 {
                graphics::note(&format!("power colors: {line}"));
            }
            names.push(line);
        }
    }
    whose
}

/// How far it is from a hero to there. None: nobody knows where that one is.
fn far(who: u8, there: [f32; 3]) -> Option<f32> {
    let at = if who == 0 { ways::place() } else { peers::place_of(u64::from(who)) }?;
    Some(at.iter().zip(there).map(|(one, other)| (one - other).powi(2)).sum::<f32>().sqrt())
}

/// The other player whose hero this body is. Its number says so; where that stands in a body is found out with the first one that is where
/// another player's hero has to be. Without it, whoever stands there is meant.
unsafe fn friend(body: usize, heroes: &[Hero]) -> Option<u8> {
    let others = || heroes.iter().filter(|hero| hero.who != 0);
    let number_at = NUMBER_AT.load(Relaxed);
    if number_at != 0 {
        let number = peek::<8>(body + number_at)?;
        let number = [0, 4].map(|at| u32::from_le_bytes([number[at], number[at + 1], number[at + 2], number[at + 3]]));
        return others().find(|hero| halves(hero.key).contains(&number)).map(|hero| hero.who);
    }
    let place = read(body, PLACE);
    let near = others().filter_map(|hero| Some((hero, far(hero.who, place)?))).filter(|one| one.1 < BESIDE).min_by(|a, b| a.1.total_cmp(&b.1))?.0;
    static LOOKS: AtomicU32 = AtomicU32::new(0);
    if LOOKS.fetch_add(1, Relaxed) < 200 {
        let words = (0..12).map_while(|n| peek::<0x100>(body + 0x100 * n)).flatten().collect::<Vec<u8>>();
        let word = |at: usize| u32::from_le_bytes(words[at..at + 4].try_into().unwrap_or_default());
        if let Some(at) = (0x20..words.len().saturating_sub(8)).step_by(4).find(|at| halves(near.key).contains(&[word(*at), word(at + 4)])) {
            graphics::note(&format!("power colors: a body has its number at {at:x}"));
            NUMBER_AT.store(at, Relaxed);
        }
    }
    Some(near.who)
}

/// A number of somebody as it can stand in memory: either half first.
fn halves(key: u64) -> [[u32; 2]; 2] {
    let (high, low) = ((key >> 32) as u32, key as u32);
    [[low, high], [high, low]]
}

/// Whose power an effect is part of. `holder`: the hero it hangs on; `power`: the one it is made for, by its name; `far`: how far each of
/// them is from it.
fn caster(heroes: &[Hero], holder: Option<u8>, power: Option<&str>, far: impl Fn(u8) -> Option<f32>) -> u8 {
    let named = |hero: &Hero| POWERS.iter().any(|one| one.0 == hero.power);
    let could = |hero: &Hero| power.is_none_or(|power| hero.power == power || !named(hero));
    let own = |hero: &&Hero| power.is_some_and(|power| hero.power == power);
    if let Some(who) = holder {
        // Somebody else healed or shielded it, with a power it doesn't have.
        let other = heroes.iter().filter(own).filter(|hero| hero.idle < ACTS).min_by(|a, b| a.idle.total_cmp(&b.idle));
        return other.filter(|_| heroes.iter().any(|hero| hero.who == who && !could(hero))).map_or(who, |hero| hero.who);
    }
    fn only<'a>(from: Vec<&'a Hero>, which: impl Fn(&&'a Hero) -> bool) -> Vec<&'a Hero> {
        let some: Vec<_> = from.iter().copied().filter(&which).collect();
        if some.is_empty() { from } else { some }
    }
    let left = only(only(only(heroes.iter().collect(), |hero| could(hero)), |hero| hero.idle < ACTS), |hero| own(hero));
    left.into_iter().min_by(|a, b| far(a.who).unwrap_or(f32::MAX).total_cmp(&far(b.who).unwrap_or(f32::MAX))).map_or(0, |hero| hero.who)
}

/// DCUO's powers, and how its effects for each of them are marked.
const POWERS: [(&str, &str); 18] = [
    ("Ice", "ICE"), ("Electricity", "LIGHTNING"), ("Electricity", "ELE"), ("Fire", "FIR"), ("Light", "LIT"), ("Light", "LIGHT"), ("Earth", "EAR"), ("Atomic", "ATM"), ("Mental", "MEN"), ("Nature", "NAT"),
    ("Gadgets", "GAD"), ("Sorcery", "SOR"), ("Quantum", "QTM"), ("Celestial", "CEL"), ("Rage", "RAG"), ("Munitions", "MUN"), ("Water", "WTR"), ("Water", "WAT"),
];

/// The power an effect is made for, by its name. None: for several, or it doesn't say.
fn power_of(packet: &str, name: &str) -> Option<&'static str> {
    // Everybody blocks with this one.
    if name.ends_with("PWRMENGEN101_FX_SHIELD01") {
        return None;
    }
    let marked = |text: &str, mark: &str| ["PWR", "POW", "SET_", "FX_"].iter().any(|before| text.match_indices(before).any(|(at, _)| text[at + before.len()..].starts_with(mark)));
    let of = |text: &str| POWERS.iter().find(|one| marked(text, one.1)).map(|one| one.0);
    of(packet).or_else(|| of(name))
}

/// What is not of a power, by its name: how one runs, flies, jumps, lands and comes in, what a weapon leaves in the air, levels, and
/// the city.
const OTHERS: [&str; 14] = ["FXENV", "SMASH_GROUND_PLAYER", "FX_ENTRY", "TRAIL_RUN", "LIGHTNING_LIMBS", "HANDED_TRAIL", "WEAPON", "FXWPN", "SPEEDFORCE", "FLIGHT", "ACROBAT", "LEVELUP", "TELEPORT", "MOVEMENT"];

fn judge(packet: &str, name: &str, holder: &str, mine: bool) -> Whose {
    let power = packet.starts_with("DCFXPOW") || name.starts_with("FXPOW") || name.starts_with("FXPWR");
    let other = holder == "EMITTER" || holder.starts_with("DCCHARACTERPLAYER") && !mine || !power && OTHERS.iter().any(|word| packet.contains(word) || name.contains(word));
    if other { Whose::Other } else { Whose::Power(0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hero(who: u8, power: &str, idle: f32) -> Hero {
        tint::Hero { who, power: power.into(), idle, ..Hero::default() }
    }

    #[test]
    fn an_effect_says_which_power_it_is_made_for() {
        for (packet, name, power) in [
            ("DFXPWRFIRGEN101", "FXPWRFIRGEN101_FX_FIREBALL01", Some("Fire")), ("DFXPWRWAT102", "FXPWRWAT102_FX_DEHYDRATE", Some("Water")), ("DFXPWRMENGEN102", "FXPWRMENGEN102_FX_FIRE_AOE_IN", Some("Mental")),
            ("DFXX", "FX_LIGHT_BOXING_GLOVE_L_GREEN", Some("Light")), ("DFXX", "POWERSET_QTM_GRAVITY_WELL_AOE_01", Some("Quantum")), ("DFXX", "POWERSET_FX_SOR_NOVA_IMPACT_01", Some("Sorcery")),
            ("DFXGEN116", "FXGEN116_FX_IMPACT_POWER_COLORED", None), ("DFXPWRMENGEN101", "FXPWRMENGEN101_FX_SHIELD01", None),
        ] {
            assert_eq!(power_of(packet, name), power, "{packet}.{name}");
        }
    }

    #[test]
    fn an_aura_says_so() {
        assert!(is_aura("TRINKETBLUEAURASTRIKER") && is_aura("DTRINKETAURASKULLSSTK") && !is_aura("TRINKETSWORDSTRIKER"));
    }

    #[test]
    fn everybody_has_its_own_colour() {
        let places = |mine: f32, theirs: f32| move |who: u8| Some(if who == 0 { mine } else { theirs });
        let two = [hero(0, "Fire", 0.2), hero(2, "Light", 0.2)];
        // What hangs on a hero is that hero's, whatever it looks like; and what flies or burns elsewhere is whose power it is.
        assert_eq!(caster(&two, Some(2), None, places(1., 900.)), 2);
        assert_eq!(caster(&two, Some(2), Some("Light"), places(1., 900.)), 2);
        assert_eq!(caster(&two, None, Some("Light"), places(1., 900.)), 2);
        assert_eq!(caster(&two, None, Some("Fire"), places(900., 1.)), 0);
        // One healed the other.
        assert_eq!(caster(&two, Some(0), Some("Light"), places(1., 900.)), 2);
        assert_eq!(caster(&two, Some(0), Some("Ice"), places(1., 900.)), 0);
        // The same power: whoever just used it, and of two who did the nearer one.
        assert_eq!(caster(&[hero(0, "Fire", 30.), hero(2, "Fire", 0.5)], None, Some("Fire"), places(1., 900.)), 2);
        assert_eq!(caster(&[hero(0, "Fire", 0.1), hero(2, "Fire", 0.5)], None, Some("Fire"), places(900., 300.)), 2);
        // A power of our own can look like any other, and nobody else's is taken for it.
        assert_eq!(caster(&[hero(0, "Hope", 0.1), hero(2, "Ice", 0.5)], None, Some("Light"), places(900., 300.)), 0);
        assert_eq!(caster(&[hero(0, "Fire", 0.1)], None, Some("Ice"), |_| None), 0);
        assert!(halves(0x0004_7e58_0000_0002).contains(&[2, 0x0004_7e58]));
    }
}
