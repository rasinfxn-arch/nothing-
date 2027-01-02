//! The Power Color Changer: every power in the colour the player wants, so the light of the Green Lanterns can be that of the yellow,
//! blue or red ones. Kept in a file of its own, and the page of the menu for it is at the end of this one (`page`).
//!
//! Nothing of DCUO's effects is changed. While the game draws one, its shader is swapped for the same one with one more step at the
//! end that puts our colour in place of the one that came out (`dye`), and right after it the game's own is back.
use crate::whose::{self, Whose};
use crate::{dye, graphics, inside, things, ways};
use egui::{pos2, vec2, Color32, Mesh, Pos2, Rect, Sense, Stroke, StrokeKind, Ui};
use look::{heading, small_button, switch, Paint, AMBER, MUTED, PICKED, TEAL, TEXT};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D9::*;

/// The colours of the Lantern Corps, for the power of light; and what the same ones are called with every other power.
const COLOURS: [(&str, &str, [u8; 3]); 12] = [
    ("Green Lantern", "Green", [30, 255, 60]), ("Yellow Lantern", "Yellow", [255, 205, 0]), ("Blue Lantern", "Blue", [20, 110, 255]), ("Red Lantern", "Red", [255, 20, 10]),
    ("Orange Lantern", "Orange", [255, 105, 0]), ("Star Sapphire", "Pink", [255, 40, 200]), ("Indigo Tribe", "Purple", [120, 40, 255]), ("White Lantern", "White", [255, 255, 255]),
    ("Black Lantern", "Black", [38, 38, 48]), ("Cyan", "Cyan", [0, 235, 255]), ("Gold", "Gold", [255, 170, 60]), ("Crimson", "Crimson", [190, 0, 40]),
];
/// DCUO's number of the power of light.
const LIGHT: &str = "Light";

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pick {
    colour: [u8; 3],
    /// It goes through all colours.
    rainbow: bool,
}

#[derive(Clone, Debug)]
struct Set {
    on: bool,
    /// By the number of the power. One that is not here looks as DCUO made it.
    picks: BTreeMap<u32, Pick>,
    /// The one for auras: those the hero wears, and the one of the layer's own (`shots`).
    aura: Option<Pick>,
    /// How much of what is white gets the colour too.
    white: f32,
    /// The hero's power, and the names of all there are. Kept, so the colour is there from the first moment.
    power: u32,
    powers: Vec<(u32, String)>,
    /// The power that is open in the menu; none: the hero's.
    open: Option<u32>,
}

static SET: LazyLock<Mutex<Set>> = LazyLock::new(|| Mutex::new(read()));
/// What the game's calls look at: whether anything is coloured, and the numbers for the shaders: those of the hero here first, then those
/// of every player by its number. None: that one's power looks as DCUO made it.
static ACTIVE: AtomicBool = AtomicBool::new(false);
type Numbers = [[f32; 4]; 2];
/// The second half is for everybody's auras.
static NUMBERS: Mutex<[Option<Numbers>; 2 * PLAYERS]> = Mutex::new([None; 2 * PLAYERS]);
static COLOURED: AtomicU32 = AtomicU32::new(0);
/// The hero here, and one place for each player there can be.
pub const PLAYERS: usize = 9;

/// How much of what is white in an aura gets its colour.
const AURAS_WHITE: f32 = 0.7;

/// Somebody with a power on this map: a player's hero, as the servers say.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Hero {
    /// 0 is the hero here, and everybody else has the number of its player.
    pub who: u8,
    /// Its number in the game here.
    pub key: u64,
    pub power: String,
    /// So many seconds it has not used it.
    pub idle: f32,
    pub dye: Option<(Pick, f32)>,
    pub aura: Option<Pick>,
    /// How wide and how high its player made it (`shape`), in hundredths.
    pub shape: [u16; 2],
}

/// Everybody on this map, the hero here first; the number of its player; and when that was said.
static HEROES: Mutex<(Vec<Hero>, u64, u64)> = Mutex::new((Vec::new(), 0, 0));
/// After so many milliseconds without a word nothing is known of the others any more.
const FRESH: u64 = 2000;

fn file() -> Option<PathBuf> {
    Some(graphics::folder()?.join("power-colors.json"))
}

fn read() -> Set {
    let kept: Value = file().and_then(|file| std::fs::read_to_string(file).ok()).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
    let pick = |one: &Value| Some(Pick { colour: serde_json::from_value(one["color"].clone()).ok()?, rainbow: one["rainbow"].as_bool().unwrap_or(false) });
    Set {
        on: kept["on"].as_bool().unwrap_or(true),
        aura: pick(&kept["aura"]),
        picks: kept["powers"].as_object().into_iter().flatten().filter_map(|(power, one)| Some((power.parse().ok()?, pick(one)?))).collect(),
        white: kept["white"].as_f64().map_or(0.45, |white| white.clamp(0., 1.) as f32),
        power: kept["power"].as_u64().unwrap_or(0) as u32, powers: Vec::new(), open: None,
    }
}

fn keep(set: &Set) {
    let powers: serde_json::Map<String, Value> = set.picks.iter().map(|(power, pick)| (power.to_string(), json!({"color": pick.colour, "rainbow": pick.rainbow}))).collect();
    if let Some(file) = file() {
        let _ = std::fs::write(file, json!({"on": set.on, "white": set.white, "power": set.power, "powers": powers, "aura": set.aura.map(|pick| json!({"color": pick.colour, "rainbow": pick.rainbow}))}).to_string());
    }
}

/// What the server says of the hero.
pub fn told(state: &Value) {
    let Ok(mut set) = SET.lock() else { return };
    if set.powers.is_empty() {
        set.powers = state["powers"].as_array().into_iter().flatten().filter_map(|one| Some((one[0].as_u64()? as u32, one[1].as_str()?.to_owned()))).collect();
    }
    if let Some(power) = state["hero_power"].as_u64().map(|power| power as u32).filter(|power| *power != set.power) {
        set.power = power;
        keep(&set);
    }
}

/// Whether anybody has to ask the server for the hero's power.
pub fn asks() -> bool {
    SET.lock().is_ok_and(|set| set.on && !set.picks.is_empty()) || HEROES.lock().is_ok_and(|heroes| inside::now() - heroes.2 > FRESH)
}

/// Who on this map has the power of a Lantern, and so a ring: 0 is the hero here, everybody else has the number of its player.
pub fn lanterns() -> Vec<u64> {
    const NAME: &str = "Lanterns Light";
    const NUMBER: u32 = 1_979_000_003;
    if let Some(heroes) = HEROES.lock().ok().filter(|heroes| !heroes.0.is_empty() && inside::now() - heroes.2 < FRESH) {
        return heroes.0.iter().filter(|hero| hero.power == NAME).map(|hero| u64::from(hero.who)).collect();
    }
    if SET.lock().is_ok_and(|set| set.power == NUMBER) { vec![0] } else { Vec::new() }
}

/// What the server is told ten times a second, for the other players' pictures: the colour of the hero's power.
pub fn says() -> Value {
    let Ok(set) = SET.lock() else { return Value::Null };
    set.picks.get(&set.power).filter(|_| set.on).map_or(Value::Null, |pick| json!({"color": pick.colour, "rainbow": pick.rainbow, "white": set.white}))
}

/// The same for its auras.
pub fn says_aura() -> Value {
    SET.lock().ok().and_then(|set| set.aura).map_or(Value::Null, |pick| json!({"color": pick.colour, "rainbow": pick.rainbow, "white": AURAS_WHITE}))
}

fn heroes_of(said: &Value) -> Vec<Hero> {
    said.as_array().into_iter().flatten().enumerate().filter_map(|(n, one)| {
        let who = one[0].as_u64().filter(|who| (1..PLAYERS as u64).contains(who))? as u8;
        let dye = serde_json::from_value(one[4]["color"].clone()).ok().map(|colour| (Pick { colour, rainbow: one[4]["rainbow"].as_bool().unwrap_or(false) }, one[4]["white"].as_f64().unwrap_or(0.45).clamp(0., 1.) as f32));
        let aura = serde_json::from_value(one[5]["color"].clone()).ok().map(|colour| Pick { colour, rainbow: one[5]["rainbow"].as_bool().unwrap_or(false) });
        Some(Hero { who: if n == 0 { 0 } else { who }, key: one[1].as_u64()?, power: one[2].as_str()?.to_owned(), idle: one[3].as_f64()? as f32, dye, aura, shape: [0, 1].map(|n| (one[6][n].as_f64().unwrap_or(1.).clamp(0.5, 2.) * 100.).round() as u16) })
    }).collect()
}

/// The server says whose hero is on this map, with which power, and in which colour.
pub fn dyes(said: &Value) {
    let (now, own) = (inside::now(), said[0][0].as_u64().unwrap_or(0));
    let new = heroes_of(said);
    let Ok(mut heroes) = HEROES.lock() else { return };
    for hero in new.iter().filter(|hero| hero.who != 0) {
        if heroes.0.iter().find(|one| one.who == hero.who).is_none_or(|one| (one.dye, &one.power, one.key) != (hero.dye, &hero.power, hero.key)) {
            graphics::note(&format!("power colors: player {} has {:?} in {:?}, number {:x}", hero.who, hero.power, hero.dye, hero.key));
        }
    }
    *heroes = (new, own, now);
}

/// How wide and how high everybody on this map is, the hero here (0) too.
pub fn shapes() -> Vec<(u8, [f32; 2])> {
    HEROES.lock().ok().filter(|heroes| inside::now() - heroes.2 < FRESH).map(|heroes| heroes.0.iter().map(|one| (one.who, one.shape.map(|part| f32::from(part) / 100.))).collect()).unwrap_or_default()
}

/// Everybody with a power on this map, the hero here first. Empty: nobody else is there.
pub fn heroes() -> Vec<Hero> {
    HEROES.lock().ok().filter(|heroes| heroes.0.len() > 1 && inside::now() - heroes.2 < FRESH).map(|heroes| heroes.0.clone()).unwrap_or_default()
}

/// The same place in the rainbow on everybody's screen, as far as their clocks agree.
fn rainbow() -> [f32; 3] {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis());
    hue((since % 6000) as f32 / 6000.)
}

/// A full colour from its place on the wheel, 0 to 1.
fn hue(at: f32) -> [f32; 3] {
    std::array::from_fn(|n| (((at * 6. + [0., 4., 2.][n]).rem_euclid(6.) - 3.).abs() - 1.).clamp(0., 1.))
}

/// Once a picture.
pub fn shown() {
    let Ok(set) = SET.lock() else { return };
    let mut all = [None; 2 * PLAYERS];
    all[PLAYERS] = set.aura.map(|pick| numbers_of(pick, AURAS_WHITE));
    all[0] = set.picks.get(&set.power).filter(|_| set.on).map(|pick| numbers_of(*pick, set.white));
    drop(set);
    for hero in heroes().iter().filter(|hero| hero.who != 0) {
        all[usize::from(hero.who)] = hero.dye.map(|(pick, white)| numbers_of(pick, white));
        all[PLAYERS + usize::from(hero.who)] = hero.aura.map(|pick| numbers_of(pick, AURAS_WHITE));
    }
    if let Ok(mut numbers) = NUMBERS.lock() {
        *numbers = all;
    }
    ACTIVE.store(all.iter().any(Option::is_some), Relaxed);
    spy::shown();
}

fn numbers_of(pick: Pick, white: f32) -> Numbers {
    // The numbers of a screen are not those of light.
    let colour = if pick.rainbow { rainbow() } else { pick.colour.map(|part| (f32::from(part) / 255.).powf(1.6)) };
    [[colour[0], colour[1], colour[2], 0.], [white, 1. - white, 0., 0.]]
}

fn numbers(who: u8) -> Option<Numbers> {
    NUMBERS.lock().ok()?.get(usize::from(who)).copied().flatten()
}

/// The colour the player picked for the hero's power, as light. None: it looks as it was made. For powers whose effects are the layer's
/// own (`energy`).
pub fn colour() -> Option<[f32; 3]> {
    numbers(0).map(|numbers| [numbers[0][0], numbers[0][1], numbers[0][2]])
}

/// The same for any player on this map, by its number (`peers::Friend::who`): for what the layer itself draws of the others' powers.
pub fn colour_of(who: u64) -> Option<[f32; 3]> {
    let own = HEROES.lock().map_or(0, |heroes| heroes.1);
    if who == own { colour() } else { numbers(u8::try_from(who).ok()?).map(|numbers| [numbers[0][0], numbers[0][1], numbers[0][2]]) }
}

/// The colour a player picked for auras, as light; 0 is the hero here as well. None: they look as they were made.
pub fn aura_of(who: u64) -> Option<[f32; 3]> {
    let own = HEROES.lock().map_or(0, |heroes| heroes.1);
    let who = if who == own { 0 } else { u8::try_from(who).ok().filter(|who| usize::from(*who) < PLAYERS)? };
    numbers(who + PLAYERS as u8).map(|numbers| [numbers[0][0], numbers[0][1], numbers[0][2]])
}

/// For how many seconds somebody on this map has not used its power: 0 is the hero here.
pub fn idle(who: u8) -> f32 {
    HEROES.lock().ok().and_then(|heroes| heroes.0.iter().find(|hero| hero.who == who).map(|hero| hero.idle)).unwrap_or(0.)
}

// --- what the game draws -------------------------------------------------------------------------------------

/// Something the game draws from numbers it hands over right then, as it does with everything that flies, glows and burns.
#[derive(Clone, Copy)]
pub struct Loose {
    pub first: usize,
    pub size: u32,
}

struct Shaders {
    /// Each of the game's shaders, by its address, and the one that takes its place. The game's own is held, so nobody else gets that
    /// address.
    known: HashMap<usize, (IDirect3DPixelShader9, Option<(IDirect3DPixelShader9, u32)>)>,
}
unsafe impl Send for Shaders {}
static SHADERS: LazyLock<Mutex<Shaders>> = LazyLock::new(|| Mutex::new(Shaders { known: HashMap::new() }));

pub struct Undo(IDirect3DPixelShader9);

unsafe fn state(device: &IDirect3DDevice9, what: D3DRENDERSTATETYPE) -> u32 {
    let mut value = 0;
    let _ = device.GetRenderState(what, &mut value);
    value
}

unsafe fn code_of(shader: &IDirect3DPixelShader9) -> Option<Vec<u32>> {
    let mut size = 0;
    shader.GetFunction(std::ptr::null_mut(), &mut size).ok()?;
    let mut code = vec![0u32; size as usize / 4];
    shader.GetFunction(code.as_mut_ptr().cast(), &mut size).ok()?;
    Some(code)
}

/// Whether the game draws on the picture of the scene itself, and not on one of its helpers (how the air shimmers, shadows).
unsafe fn on_the_scene(device: &IDirect3DDevice9) -> bool {
    static LAST: AtomicUsize = AtomicUsize::new(0);
    let target = graphics::target();
    let last = LAST.load(Relaxed);
    // Its lowest part is free: surfaces are at even places.
    if last & !1 == target && target != 0 {
        return last & 1 != 0;
    }
    let mut about = D3DSURFACE_DESC::default();
    let is = device.GetRenderTarget(0).and_then(|target| target.GetDesc(&mut about)).is_ok() && about.Format == D3DFMT_A16B16G16R16F;
    LAST.store(target | usize::from(is), Relaxed);
    is
}

/// Whose power this is part of, if it is of one. With the engine's word for it everything of an effect is: sprites, models, beams and the
/// light on them. Without it only what flies around loose, near the hero.
unsafe fn belongs(device: &IDirect3DDevice9, loose: Option<Loose>) -> Option<u8> {
    if whose::works() {
        return match whose::now() {
            Whose::Power(who) if on_the_scene(device) => Some(who),
            // An aura without a colour of its own goes with the power, as long as it is one of the game's effects.
            Whose::Aura(who) if on_the_scene(device) => Some(if numbers(who + PLAYERS as u8).is_some() { who + PLAYERS as u8 } else { who }),
            Whose::Skin(who) if on_the_scene(device) => Some(who + PLAYERS as u8),
            _ => None,
        };
    }
    if loose.is_some() {
        whose::called();
    }
    loose.filter(|loose| state(device, D3DRS_ALPHABLENDENABLE) != 0 && state(device, D3DRS_ZWRITEENABLE) == 0 && near(*loose)).map(|_| 0)
}

/// The game is about to draw something. If it is part of a power it gets the colour; what comes back is for `after`.
#[inline]
pub unsafe fn before(device: &IDirect3DDevice9, kind: u8, loose: Option<Loose>, many: u32) -> Option<Undo> {
    let (spying, active) = (spy::ON.load(Relaxed), ACTIVE.load(Relaxed));
    if !spying && !active || whose::works() && whose::now() == Whose::Nobody && !spying || !graphics::in_scene() {
        return None;
    }
    let belongs = belongs(device, loose);
    let undo = belongs.filter(|_| active).and_then(numbers).and_then(|numbers| swap(device, &numbers));
    if spying {
        spy::sees(device, kind, loose, many, belongs.is_some(), undo.as_ref());
    }
    undo
}

/// Puts the coloured shader in the place of the game's.
unsafe fn swap(device: &IDirect3DDevice9, numbers: &Numbers) -> Option<Undo> {
    // What only darkens has no colour.
    if state(device, D3DRS_ALPHABLENDENABLE) != 0 && matches!(state(device, D3DRS_SRCBLEND) as i32, 1 | 9) || state(device, D3DRS_COLORWRITEENABLE) & 7 != 7 {
        return None;
    }
    let shader = device.GetPixelShader().ok()?;
    let mut shaders = SHADERS.lock().ok()?;
    let (_, ours) = shaders.known.entry(shader.as_raw() as usize).or_insert_with(|| {
        let ours = code_of(&shader).and_then(|code| dye::dyed(&code)).and_then(|(code, first)| match device.CreatePixelShader(code.as_ptr()) {
            Ok(made) => Some((made, first)),
            Err(why) => {
                graphics::note(&format!("power colors: a shader can't be coloured: {why}"));
                None
            }
        });
        (shader.clone(), ours)
    });
    let (ours, first) = ours.as_ref()?;
    device.SetPixelShaderConstantF(*first, numbers.as_ptr().cast(), 2).ok()?;
    device.SetPixelShader(ours).ok()?;
    COLOURED.fetch_add(1, Relaxed);
    Some(Undo(shader))
}

pub unsafe fn after(device: &IDirect3DDevice9, undo: Undo) {
    let _ = device.SetPixelShader(&undo.0);
}

/// Whether it is where the hero's powers reach.
unsafe fn near(loose: Loose) -> bool {
    let Some(hero) = ways::place() else { return false };
    let at: [f32; 3] = (loose.first as *const [f32; 3]).read_unaligned();
    at.iter().zip(hero).map(|(one, other)| (one - other).powi(2)).sum::<f32>() < 4500f32.powi(2)
}

// --- for finding out what the game does ----------------------------------------------------------------------

/// With a file "power-look-now" beside the settings, holding a number of seconds, this writes down what the game draws and which
/// effects there are, into the folder "power-look". Players never have that file.
mod spy {
    use super::*;
    use std::collections::HashSet;
    use std::fmt::Write;

    pub static ON: AtomicBool = AtomicBool::new(false);
    static UNTIL: Mutex<Option<(Instant, Instant, u32)>> = Mutex::new(None);
    static WANTS: AtomicBool = AtomicBool::new(false);
    static PART: AtomicUsize = AtomicUsize::new(0);
    const EVERY: f32 = 5.;

    #[derive(Default)]
    struct Seen {
        /// What it was drawn with, as text: how often, how much, and where.
        draws: BTreeMap<String, (u32, u64, String)>,
        shaders: HashMap<usize, u64>,
        saved: HashSet<u64>,
    }
    static SEEN: LazyLock<Mutex<Seen>> = LazyLock::new(|| Mutex::new(Seen::default()));

    fn hash(words: &[u32]) -> u64 {
        words.iter().fold(0xcbf2_9ce4_8422_2325, |all, word| (all ^ u64::from(*word)).wrapping_mul(0x100_0000_01b3))
    }

    fn folder() -> Option<PathBuf> {
        let folder = graphics::folder()?.join("power-look");
        std::fs::create_dir_all(&folder).ok()?;
        Some(folder)
    }

    pub fn shown() {
        static TURN: AtomicU32 = AtomicU32::new(0);
        let Ok(mut until) = UNTIL.lock() else { return };
        if TURN.fetch_add(1, Relaxed) % 60 == 0 {
            if let Some(file) = graphics::folder().map(|folder| folder.join("power-look-now")).filter(|file| file.is_file()) {
                let seconds: f32 = std::fs::read_to_string(&file).ok().and_then(|text| text.trim_matches(|one: char| !one.is_ascii_digit()).parse().ok()).unwrap_or(30.);
                let _ = std::fs::remove_file(file);
                *until = Some((Instant::now() + std::time::Duration::from_secs_f32(seconds.min(900.)), Instant::now(), 0));
                ON.store(true, Relaxed);
            }
        }
        let Some((end, last, _)) = &mut *until else { return };
        if last.elapsed().as_secs_f32() < EVERY {
            return;
        }
        *last = Instant::now();
        let part = PART.fetch_add(1, Relaxed);
        WANTS.store(true, Relaxed);
        if let (Some(folder), Ok(mut seen)) = (folder(), SEEN.lock()) {
            let mut text = format!("hero {:?}, coloured {}\n", ways::place(), COLOURED.swap(0, Relaxed));
            for (what, (times, many, at)) in std::mem::take(&mut seen.draws) {
                let _ = writeln!(text, "{times:6} x {many:8} | {what} | {at}");
            }
            let _ = std::fs::write(folder.join(format!("draws-{part:03}.txt")), text);
            let _ = std::fs::write(folder.join("names.txt"), whose::names().join("\n"));
        }
        if Instant::now() > *end {
            *until = None;
            ON.store(false, Relaxed);
        }
    }

    unsafe fn save(seen: &mut Seen, address: usize, kind: &str, code: Vec<u32>) -> u64 {
        let own = hash(&code);
        seen.shaders.insert(address, own);
        if seen.saved.insert(own) && seen.saved.len() < 1500 {
            if let Some(folder) = folder() {
                let bytes: Vec<u8> = code.iter().flat_map(|word| word.to_le_bytes()).collect();
                let _ = std::fs::write(folder.join(format!("{kind}-{own:016x}.bin")), bytes);
            }
        }
        own
    }

    pub unsafe fn sees(device: &IDirect3DDevice9, kind: u8, loose: Option<Loose>, many: u32, belongs: bool, undo: Option<&Undo>) {
        // Solid things are only worth a look if they are part of an effect.
        let blends = state(device, D3DRS_ALPHABLENDENABLE);
        if blends == 0 && whose::now() == Whose::Nobody || state(device, D3DRS_COLORWRITEENABLE) & 7 == 0 {
            return;
        }
        let Ok(mut seen) = SEEN.try_lock() else { return };
        let seen = &mut *seen;
        let mut of = [0u64; 2];
        if let Some(shader) = undo.map(|undo| undo.0.clone()).or_else(|| device.GetPixelShader().ok()) {
            let address = shader.as_raw() as usize;
            of[0] = match seen.shaders.get(&address) {
                Some(known) => *known,
                None => code_of(&shader).map_or(0, |code| save(seen, address, "ps", code)),
            };
        }
        if let Ok(shader) = device.GetVertexShader() {
            let address = shader.as_raw() as usize;
            of[1] = match seen.shaders.get(&address) {
                Some(known) => *known,
                None => {
                    let mut size = 0;
                    let _ = shader.GetFunction(std::ptr::null_mut(), &mut size);
                    let mut code = vec![0u32; size as usize / 4];
                    let _ = shader.GetFunction(code.as_mut_ptr().cast(), &mut size);
                    save(seen, address, "vs", code)
                }
            };
        }
        let states = [D3DRS_SRCBLEND, D3DRS_DESTBLEND, D3DRS_ZENABLE, D3DRS_ZFUNC, D3DRS_ZWRITEENABLE, D3DRS_COLORWRITEENABLE, D3DRS_STENCILENABLE].map(|what| state(device, what));
        let mut about = D3DSURFACE_DESC::default();
        if let Ok(target) = device.GetRenderTarget(0) {
            let _ = target.GetDesc(&mut about);
        }
        let what = format!("{:?} belongs {belongs} coloured {} blends {blends} draw {kind} size {:3} ps {:016x} vs {:016x} states {states:?} target {:x} {}x{} f{}", whose::now(), undo.is_some(), loose.map_or(0, |loose| loose.size), of[0], of[1], graphics::target(), about.Width, about.Height, about.Format.0);
        let one = seen.draws.entry(what).or_default();
        one.0 += 1;
        one.1 += u64::from(many);
        if one.0 == 1 || one.0 % 200 == 0 {
            one.2 = match loose {
                Some(loose) => {
                    let words: Vec<f32> = (0..(loose.size as usize / 4).min(24)).map(|n| ((loose.first + 4 * n) as *const f32).read_unaligned()).collect();
                    format!("{words:?}")
                }
                None => {
                    let mut numbers = [0f32; 40];
                    let _ = device.GetVertexShaderConstantF(0, numbers.as_mut_ptr(), 10);
                    format!("c {numbers:?}")
                }
            };
        }
    }

    /// On the game's own time: which effects there are now, and what their objects hold.
    pub unsafe fn tick() {
        if !WANTS.swap(false, Relaxed) {
            return;
        }
        let part = PART.load(Relaxed).saturating_sub(1);
        let body = ways::body().unwrap_or(0);
        let objects = things::every();
        let known: HashSet<usize> = objects.iter().copied().collect();
        let mut classes = HashMap::<usize, (String, u32)>::new();
        let mut text = String::new();
        let mut shown = HashMap::<String, u32>::new();
        for object in &objects {
            let class = things::class(*object);
            if class == 0 || !known.contains(&class) {
                continue;
            }
            let one = classes.entry(class).or_insert_with(|| (things::text(class), 0));
            one.1 += 1;
            // What the hero has on: a power can also be a model that is no effect.
            let worn = one.0.ends_with("Component") && body != 0 && inside::read::<usize>(*object, 0x74) == body;
            if !(worn || one.0.contains("ParticleSystemComponent") || one.0.contains("DCFX") || one.0.contains("Emitter") && !one.0.contains("Particle")) {
                continue;
            }
            let name = one.0.clone();
            let mut holds = Vec::new();
            for place in (0x20..0x480).step_by(4) {
                let there = inside::read::<usize>(*object, place);
                if known.contains(&there) && there != class {
                    holds.push(format!("{place:x}={}:{}", things::text(things::class(there)), things::text(there)));
                }
            }
            let bounds: [f32; 7] = inside::read(*object, 0x120);
            let many = shown.entry(name.clone()).or_default();
            *many += 1;
            if worn || *many <= 150 {
                let _ = writeln!(text, "{object:x} {name}:{} bounds {bounds:.0?} | {}", things::text(*object), holds.join(" "));
            }
        }
        let mut all: Vec<_> = classes.into_values().collect();
        all.sort_by_key(|one| std::cmp::Reverse(one.1));
        let _ = writeln!(text, "\nclasses: {all:?}");
        if let Some(folder) = folder() {
            let _ = std::fs::write(folder.join(format!("objects-{part:03}.txt")), text);
        }
    }
}

pub unsafe fn tick() {
    if ACTIVE.load(Relaxed) || spy::ON.load(Relaxed) {
        whose::tick();
    }
    spy::tick();
}

// --- the page of the menu ------------------------------------------------------------------------------------

fn paint_of(colour: [u8; 3]) -> Paint {
    let share = |much: f32| {
        let [r, g, b] = colour.map(|part| (f32::from(part) * much) as u8);
        Color32::from_rgb(r, g, b)
    };
    [share(1.), share(0.68), share(0.42)]
}

/// A button in the colour it stands for, with a light frame if that is the one in use.
fn colour_button(ui: &mut Ui, label: &str, wide: f32, colour: [u8; 3], picked: bool) -> bool {
    let place = Rect::from_min_size(ui.cursor().min, vec2(wide, 28.0));
    let clicked = small_button(ui, label, wide, true, paint_of(colour));
    if picked {
        ui.painter().rect_stroke(place.expand(1.5), 0.0, Stroke::new(2.5, Color32::WHITE), StrokeKind::Outside);
    }
    clicked
}

/// A bar of colours to pick from by hand. Answers with the place that was clicked, 0 to 1.
fn bar(ui: &mut Ui, now: Option<f32>, colour: impl Fn(f32) -> [f32; 3]) -> Option<f32> {
    let (place, felt) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click_and_drag());
    let mut mesh = Mesh::default();
    const STEPS: u32 = 36;
    for n in 0..=STEPS {
        let at = n as f32 / STEPS as f32;
        let [r, g, b] = colour(at).map(|part| (part * 255.) as u8);
        let x = place.left() + place.width() * at;
        mesh.colored_vertex(pos2(x, place.top()), Color32::from_rgb(r, g, b));
        mesh.colored_vertex(pos2(x, place.bottom()), Color32::from_rgb(r, g, b));
        if n > 0 {
            mesh.add_triangle(2 * n - 2, 2 * n - 1, 2 * n);
            mesh.add_triangle(2 * n - 1, 2 * n, 2 * n + 1);
        }
    }
    ui.painter().add(mesh);
    ui.painter().rect_stroke(place, 0.0, Stroke::new(1.0, MUTED), StrokeKind::Inside);
    if let Some(now) = now {
        let x = place.left() + place.width() * now;
        let knob = Rect::from_center_size(pos2(x.clamp(place.left() + 4.0, place.right() - 4.0), place.center().y), vec2(8.0, 30.0));
        ui.painter().rect(knob, 2.0, TEXT, Stroke::new(1.5, Color32::BLACK), StrokeKind::Outside);
    }
    felt.interact_pointer_pos().filter(|_| felt.clicked() || felt.dragged()).map(|at: Pos2| ((at.x - place.left()) / place.width()).clamp(0., 1.))
}

/// Where a colour is on the wheel, and how full it is.
fn wheel(colour: [u8; 3]) -> (f32, f32) {
    let [r, g, b] = colour.map(|part| f32::from(part) / 255.);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let wide = most - least;
    if wide <= 0. {
        return (0., 0.);
    }
    let at = if most == r { (g - b) / wide } else if most == g { 2. + (b - r) / wide } else { 4. + (r - g) / wide };
    ((at / 6.).rem_euclid(1.), wide / most)
}

fn mixed(at: f32, full: f32) -> [u8; 3] {
    hue(at).map(|part| ((1. - full + part * full) * 255.).round() as u8)
}

/// Buttons and bars for one colour: what is picked now, or something else from now on. None: as it was made.
fn picker(ui: &mut Ui, now: Option<Pick>, lanterns: bool) -> Option<Pick> {
    let mut pick = now;
    for row in COLOURS.chunks(4) {
        ui.horizontal(|ui| {
            let wide = (ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0;
            for (lantern, plain, colour) in row {
                let this = Pick { colour: *colour, rainbow: false };
                if colour_button(ui, if lanterns { lantern } else { plain }, wide, *colour, now == Some(this)) {
                    pick = Some(this);
                }
            }
        });
    }
    ui.horizontal(|ui| {
        let wide = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
        if small_button(ui, "Original Color", wide, true, if now.is_none() { PICKED } else { TEAL }) {
            pick = None;
        }
        if small_button(ui, "Rainbow", wide, true, if now.is_some_and(|now| now.rainbow) { PICKED } else { TEAL }) {
            pick = Some(Pick { colour: [255, 255, 255], rainbow: true });
        }
    });
    ui.add_space(2.0);
    ui.label("Or mix your own: click or drag on the bars.");
    let plain = now.filter(|now| !now.rainbow).map(|now| wheel(now.colour));
    let (at, full) = plain.unwrap_or((0.33, 1.));
    if let Some(at) = bar(ui, plain.map(|plain| plain.0), hue) {
        pick = Some(Pick { colour: mixed(at.min(0.999), full.max(0.35)), rainbow: false });
    }
    if let Some(full) = bar(ui, plain.map(|plain| plain.1), |full| mixed(at, full).map(|part| f32::from(part) / 255.)) {
        // Something is left of it, or the bar above would not know where it was.
        pick = Some(Pick { colour: mixed(at, full.max(0.03)), rainbow: false });
    }
    pick
}

/// The colour of auras.
pub fn aura_page(ui: &mut Ui) {
    let Ok(mut set) = SET.lock() else { return };
    heading(ui, "Color of auras");
    ui.label(egui::RichText::new("For the aura above and for auras you wear from the Wardrobe. Your friends see it too.").size(12.5).color(MUTED));
    let pick = ui.push_id("auras", |ui| picker(ui, set.aura, false)).inner;
    if pick != set.aura {
        set.aura = pick;
        keep(&set);
    }
}

pub fn page(ui: &mut Ui) {
    let Ok(mut set) = SET.lock() else { return };
    let before = (set.on, set.picks.clone(), set.white);
    heading(ui, "Power Color Changer");
    let on = set.on;
    if switch(ui, "Color My Powers", "Off: every power looks the way DCUO made it.", on) {
        set.on = !on;
    }
    if set.powers.is_empty() {
        ui.label("Your powers show up here once your character is in the world.");
        return;
    }
    let power = set.open.unwrap_or(set.power);
    let name = set.powers.iter().find(|one| one.0 == power).map_or("Your power".to_owned(), |one| one.1.clone());
    ui.add_space(4.0);
    heading(ui, &if power == set.power { format!("{name}  (your power now)") } else { name.clone() });
    let now = set.picks.get(&power).copied();
    let pick = picker(ui, now, name == LIGHT);
    if pick != now {
        match pick {
            Some(pick) => drop(set.picks.insert(power, pick)),
            None => drop(set.picks.remove(&power)),
        }
        set.on = true;
    }
    ui.horizontal(|ui| {
        let wide = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
        if small_button(ui, "Use This for Every Power", wide, true, TEAL) {
            let all: Vec<u32> = set.powers.iter().map(|one| one.0).collect();
            set.picks = pick.map(|pick| all.into_iter().map(|power| (power, pick)).collect()).unwrap_or_default();
        }
        if small_button(ui, "Every Power Back to Original", wide, !set.picks.is_empty(), look::DANGER) {
            set.picks.clear();
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("White sparks and glows:");
        for (label, white) in [("Stay White", 0.), ("Tinted", 0.45), ("Full Color", 1.)] {
            if small_button(ui, label, 118.0, true, if (set.white - white).abs() < 0.02 { PICKED } else { TEAL }) {
                set.white = white;
            }
        }
    });
    ui.add_space(4.0);
    heading(ui, "Pick another power");
    ui.label(egui::RichText::new("Each power keeps its own color. It shows when you use that power.").size(12.5).color(MUTED));
    let all = set.powers.clone();
    for row in all.chunks(4) {
        ui.horizontal(|ui| {
            let wide = (ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0;
            for (number, called) in row {
                let place = Rect::from_min_size(ui.cursor().min, vec2(wide, 28.0));
                if small_button(ui, called, wide, true, if *number == power { PICKED } else { TEAL }) {
                    set.open = (*number != set.power).then_some(*number);
                }
                if let Some(pick) = set.picks.get(number) {
                    let [r, g, b] = if pick.rainbow { rainbow().map(|part| (part * 255.) as u8) } else { pick.colour };
                    ui.painter().circle(place.left_center() + vec2(10.0, 0.0), 5.0, Color32::from_rgb(r, g, b), Stroke::new(1.0, TEXT));
                }
            }
        });
    }
    if set.on && set.picks.contains_key(&set.power) && ways::place().is_none() {
        ui.label(egui::RichText::new("You'll see it once your character is in the world.").size(12.5).color(AMBER));
    }
    if (set.on, set.picks.clone(), set.white) != before {
        keep(&set);
    }
}
