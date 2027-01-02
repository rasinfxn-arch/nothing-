//! Better graphics than the game has by itself: Low, Medium, High and Epic, and a switch for each part. `shade` draws the
//! picture effects, `engine` raises the game's own settings, and textures are read more sharply (`sampler`).
//!
//! The effects belong under the health bars and texts, not over them. So this watches what the game draws: the scene goes
//! into pictures of the game's own, the finished one onto the screen, and the first see-through thing on the screen after
//! that is the start of the texts. Right before it, the effects are drawn. What is far away and what is near comes from the
//! game's depth buffer, which it gets from here in a kind that can be read.
//!
//! Nothing here may ever cost somebody the game. Every error only skips a picture, too many switch the effects off, and if
//! the game closes while something is new, the next start leaves that out (`Try`).
use crate::shade::{self, Camera, Deep, More, Shade};
use crate::{blur, board, cars, clock, doom, charge, energy, engine, force, inside, rush, sound, space, sprites, weather};
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D9::*;

pub const LEVELS: [&str; 4] = ["Low", "Medium", "High", "Epic"];

/// What the picture gets. A 0 or `false` costs nothing.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    /// Shading in corners and creases: 0 none, 1 half as fine, 2 fine. And how strong.
    pub corners: u8,
    pub corner_strength: f32,
    /// Things throw their colour on what is near them.
    pub bounce: bool,
    pub glow: f32,
    pub colour: f32,
    pub contrast: f32,
    /// Smooth edges.
    pub smooth: bool,
    pub sharp: f32,
    /// Textures that stay sharp at an angle.
    pub textures: bool,
    /// The engine's own shadows, 0 as the game has them, up to 3.
    pub shadows: u8,
    /// Only for those who like it: dark corners, a soft background, lines like in a comic.
    pub edges: f32,
    pub soft: bool,
    pub ink: f32,
    /// What speed does to the picture.
    pub rush: f32,
    /// How much the picture smears when the camera moves (`blur`), at any speed.
    pub blur: f32,
    /// Which weather (0 clear, 1 changing, 2 rain, 3 storm), how much streets and floors reflect, and how loud rain, wind and speed are.
    pub weather: u8,
    pub reflect: f32,
    /// How much every surface feels like what it is made of: bumps, gloss, light on edges. And light that is seen in the air.
    pub surface: f32,
    pub beams: f32,
    /// How much it looks as if seen through a camera.
    pub film: f32,
    pub sound: f32,
    /// Day and night (`clock`): 0 as the server says, 3 as DCUO has it.
    pub time: u8,
}

impl Look {
    pub fn of(level: usize) -> Self {
        let none = Self { corners: 0, corner_strength: 0.9, bounce: false, glow: 0., colour: 0., contrast: 0., smooth: false, sharp: 0., textures: false, shadows: 0, edges: 0., soft: false, ink: 0., rush: 0., blur: 0., weather: 0, reflect: 0., surface: 0., beams: 0., film: 0., sound: 0., time: clock::DCUOS };
        match level {
            0 => none,
            // The numbers are those of the buttons in the menu, so the right ones are lit.
            1 => Self { time: clock::CYCLE, rush: 1., blur: 1., weather: 1, film: 0.7, sound: 0.6, colour: 0.18, contrast: 0.1, smooth: true, sharp: 0.35, textures: true, shadows: 1, ..none },
            2 => Self { time: clock::CYCLE, rush: 1., blur: 1., weather: 1, reflect: 0.5, surface: 0.6, beams: 0.5, film: 1., sound: 0.6, corners: 1, glow: 0.25, colour: 0.32, contrast: 0.2, smooth: true, sharp: 0.6, textures: true, shadows: 2, ..none },
            _ => Self { time: clock::CYCLE, rush: 1., blur: 1., weather: 1, reflect: 1., surface: 1., beams: 1., film: 1., sound: 0.6, corners: 2, bounce: true, glow: 0.45, colour: 0.32, contrast: 0.2, smooth: true, sharp: 0.6, textures: true, shadows: 3, ..none },
        }
    }

    /// Whether anything has to be drawn for it.
    fn draws(&self) -> bool {
        self.corners > 0 || self.glow > 0. || self.colour != 0. || self.contrast != 0. || self.smooth || self.sharp > 0. || self.edges > 0. || self.soft || self.ink > 0. || self.blur > 0. || self.weather > 0 || self.reflect > 0. || self.surface > 0. || self.beams > 0. || self.film > 0. || self.time != clock::DCUOS
    }

    fn needs_depth(&self) -> bool {
        self.corners > 0 || self.soft || self.ink > 0. || self.blur > 0. || self.weather > 0 || self.reflect > 0. || self.surface > 0. || self.beams > 0. || self.time != clock::DCUOS
    }

    /// The level this is, if somebody did not change parts of it.
    pub fn level(&self) -> Option<usize> {
        (0..LEVELS.len()).find(|level| *self == Self::of(*level))
    }

    fn write(&self) -> Value {
        json!({ "corners": self.corners, "corner_strength": self.corner_strength, "bounce": self.bounce, "glow": self.glow, "colour": self.colour, "contrast": self.contrast, "smooth": self.smooth, "sharp": self.sharp,
            "textures": self.textures, "shadows": self.shadows, "edges": self.edges, "soft": self.soft, "ink": self.ink, "rush": self.rush, "blur": self.blur, "weather": self.weather, "reflect": self.reflect, "surface": self.surface, "beams": self.beams, "film": self.film, "sound": self.sound, "time": self.time })
    }

    fn read(kept: &Value) -> Self {
        // What is new since somebody last played comes from the level everything else is that of.
        let same = |level: &usize| {
            let all = Self::of(*level).write();
            kept.as_object().is_some_and(|kept| kept.iter().all(|(name, value)| match (all[name].as_f64(), value.as_f64()) {
                (Some(a), Some(b)) => (a - b).abs() < 0.01,
                _ => all[name] == *value,
            }))
        };
        let base = Self::of((0..LEVELS.len()).find(same).unwrap_or(3));
        let real = |name: &str, usual: f32, most: f64| kept[name].as_f64().map_or(usual, |value| value.clamp(0., most) as f32);
        let whole = |name: &str, usual: u8, most: u64| kept[name].as_u64().map_or(usual, |value| value.min(most) as u8);
        let yes = |name: &str, usual: bool| kept[name].as_bool().unwrap_or(usual);
        Self {
            corners: whole("corners", base.corners, 2), corner_strength: real("corner_strength", base.corner_strength, 1.), bounce: yes("bounce", base.bounce), glow: real("glow", base.glow, 1.5), colour: real("colour", base.colour, 1.),
            contrast: real("contrast", base.contrast, 1.), smooth: yes("smooth", base.smooth), sharp: real("sharp", base.sharp, 1.), textures: yes("textures", base.textures), shadows: whole("shadows", base.shadows, 3),
            edges: real("edges", base.edges, 1.), soft: yes("soft", base.soft), ink: real("ink", base.ink, 1.), rush: real("rush", base.rush, 1.5), blur: real("blur", base.blur, 2.),
            weather: whole("weather", base.weather, 1), reflect: real("reflect", base.reflect, 1.5), surface: real("surface", base.surface, 1.5), beams: real("beams", base.beams, 1.5), film: real("film", base.film, 1.), sound: real("sound", base.sound, 1.), time: if whole("time", base.time, 3) == clock::DCUOS { clock::DCUOS } else { clock::CYCLE },
        }
    }
}

/// What the player set, and what the menu shows.
#[derive(Clone)]
pub struct Set {
    /// Off: the game's own picture, for a look at the difference.
    pub on: bool,
    pub look: Look,
    /// The player chose something. Until then the level goes down by itself on a slow graphics card.
    pub picked: bool,
    /// What was switched off because the game closed on it, or went wrong.
    pub no_effects: bool,
    pub no_engine: bool,
    /// A flying hero looks ahead and moves any way (`inside`). Kept here because this file is the layer's own.
    pub omni: bool,
    /// The same for one on foot (`ways`).
    pub walks: bool,
    /// Our own display in the place of DCUO's (`hud`).
    pub hud: bool,
    /// How loud the tracks of the bosses are, and the city around them.
    pub music: f32,
    /// How loud the powers are that are heard from here (`energy`).
    pub powers: f32,
    pub news: String,
}

static SET: LazyLock<Mutex<Set>> = LazyLock::new(|| Mutex::new(start()));

pub fn folder() -> Option<PathBuf> {
    // The tests never touch the settings of whoever runs them.
    let own = if cfg!(test) { Some(std::env::temp_dir().join("dcuo-rp-tests").into_os_string()) } else { std::env::var_os("DCUO_GRAPHICS") };
    let folder = PathBuf::from(own.or_else(|| std::env::var_os("APPDATA").map(|roaming| PathBuf::from(roaming).join("dcuo-rebirth").into_os_string()))?);
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder)
}

/// Something that could close the game the first time it runs. A small file is there while it is fresh.
#[derive(Clone, Copy, PartialEq)]
pub enum Try {
    Effects,
    Engine,
    /// The game is asked where the hero's arms are (`energy`).
    Bones,
}

impl Try {
    fn file(self) -> Option<PathBuf> {
        Some(folder()?.join(match self {
            Try::Effects => "trying-effects",
            Try::Engine => "trying-engine",
            Try::Bones => "trying-bones",
        }))
    }

    pub fn begins(self) {
        if let Some(file) = self.file() {
            let _ = std::fs::write(file, "The game closes while this is here? Then the next start leaves it out.");
        }
    }

    pub fn worked(self) {
        if let Some(file) = self.file() {
            let _ = std::fs::remove_file(file);
        }
    }

    /// Somebody closes the game: whatever is fresh is not to blame.
    pub fn closes() {
        Try::Effects.worked();
        Try::Engine.worked();
        Try::Bones.worked();
    }

    /// The last start ended while it was fresh.
    pub fn failed(self) -> bool {
        let there = self.file().is_some_and(|file| file.is_file());
        self.worked();
        there
    }
}

fn start() -> Set {
    let kept: Option<Value> = folder().and_then(|folder| std::fs::read_to_string(folder.join("graphics.json")).ok()).and_then(|text| serde_json::from_str(&text).ok());
    if let Some(folder) = folder() {
        // One file for each start: this is what somebody reads who wants to know what happened.
        let _ = std::fs::rename(folder.join("graphics.log"), folder.join("graphics-before.log"));
    }
    let kept = kept.unwrap_or(Value::Null);
    let mut set = Set {
        on: kept["on"].as_bool().unwrap_or(true), look: Look::read(&kept["look"]), picked: kept["picked"].as_bool().unwrap_or(false), no_effects: kept["no_effects"].as_bool().unwrap_or(false),
        no_engine: kept["no_engine"].as_bool().unwrap_or(false), omni: kept["omni"].as_bool().unwrap_or(true), walks: kept["walks"].as_bool().unwrap_or(true), hud: kept["hud"].as_bool().unwrap_or(true), music: kept["music"].as_f64().map_or(0.8, |loud| loud.clamp(0., 1.) as f32), powers: kept["powers"].as_f64().map_or(0.8, |loud| loud.clamp(0., 1.) as f32), news: String::new(),
    };
    // Before "fair" was written a game that was only closed quickly counted as well: those get another chance.
    if !kept["fair"].as_bool().unwrap_or(false) {
        (set.no_effects, set.no_engine) = (false, false);
        Try::closes();
    }
    if Try::Effects.failed() {
        set.no_effects = true;
        set.news = "DCUO closed right after the picture effects started, so they are off. Pick a level to try again.".into();
    }
    if Try::Engine.failed() {
        set.no_engine = true;
        set.news = "DCUO closed right after its shadows were raised, so they are as DCUO has them. Pick a level to try again.".into();
    }
    keep(&set);
    follow(&set);
    // For tests: the settings change while the game runs, by writing the file.
    if std::env::var_os("DCUO_GRAPHICS").is_some() && !cfg!(test) {
        std::thread::spawn(rereads);
    }
    set
}

fn rereads() {
    let Some(file) = folder().map(|folder| folder.join("graphics-now.json")) else { return };
    loop {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let Some(said) = std::fs::read_to_string(&file).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()) else { continue };
        let _ = std::fs::remove_file(&file);
        if let Ok(mut set) = SET.lock() {
            let mut look = set.look.write();
            if let (Some(look), Some(said)) = (look.as_object_mut(), said.as_object()) {
                look.extend(said.clone());
            }
            set.look = Look::read(&look);
            set.on = said["on"].as_bool().unwrap_or(set.on);
            follow(&set);
        }
    }
}

fn keep(set: &Set) {
    if let Some(folder) = folder() {
        let _ = std::fs::write(folder.join("graphics.json"), json!({ "on": set.on, "look": set.look.write(), "picked": set.picked, "no_effects": set.no_effects, "fair": true, "no_engine": set.no_engine, "omni": set.omni, "walks": set.walks, "hud": set.hud, "music": set.music, "powers": set.powers }).to_string());
    }
}

/// What the rest of the game's calls look at, which happen thousands of times a picture.
fn follow(set: &Set) {
    inside::OMNI.store(set.omni, Relaxed);
    crate::ways::WALKS.store(set.walks, Relaxed);
    crate::hud::WANTED.store(set.hud, Relaxed);
    doom::volume(set.music);
    ACTIVE.store(set.on && !set.no_effects && set.look.draws(), Relaxed);
    let sharp = set.on && set.look.textures;
    if SHARP.swap(sharp, Relaxed) != sharp {
        AGAIN.store(true, Relaxed);
    }
    sound::volume(if set.on { set.look.sound } else { 0. }, set.powers);
    engine::want(if set.on && !set.no_engine { set.look.shadows } else { 0 });
}

pub fn set() -> Set {
    SET.lock().unwrap_or_else(|broken| broken.into_inner()).clone()
}

pub fn change(by: impl FnOnce(&mut Set)) {
    let mut set = SET.lock().unwrap_or_else(|broken| broken.into_inner());
    by(&mut set);
    follow(&set);
    keep(&set);
}

/// For checks: some of the settings, and "on".
pub fn try_out(what: &Value) {
    change(|set| {
        let mut kept = set.look.write();
        if let (Some(kept), Some(what)) = (kept.as_object_mut(), what.as_object()) {
            kept.extend(what.iter().map(|(name, value)| (name.clone(), value.clone())));
        }
        set.look = Look::read(&kept);
        set.on = what["on"].as_bool().unwrap_or(set.on);
    });
}

/// A line in `graphics.log`.
pub fn note(what: &str) {
    static LINES: AtomicU32 = AtomicU32::new(0);
    if LINES.fetch_add(1, Relaxed) > 400 {
        return;
    }
    static BEGAN: LazyLock<Instant> = LazyLock::new(Instant::now);
    let since = BEGAN.elapsed().as_secs_f32();
    if let Some(mut file) = folder().and_then(|folder| std::fs::OpenOptions::new().create(true).append(true).open(folder.join("graphics.log")).ok()) {
        let _ = writeln!(file, "{since:8.1} {what}");
    }
}

/// Whether anything of this is wanted at all. Without it the game's calls are not even watched.
pub fn wanted() -> bool {
    // The menu can switch it on later, so it is.
    let _ = set();
    std::env::var_os("DCUO_NO_GRAPHICS").is_none()
}

// --- what the game draws -------------------------------------------------------------------------------------

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The super jump gathers, or the hero is fast: that is drawn on top of every level.
static CHARGING: AtomicBool = AtomicBool::new(false);
/// These calls are our own.
static OURS: AtomicBool = AtomicBool::new(false);
/// The picture that is shown, where the game draws now, and its depth buffer if that is one we can read.
static SCREEN: AtomicUsize = AtomicUsize::new(0);
static TARGET: AtomicUsize = AtomicUsize::new(0);
static DEEP: AtomicUsize = AtomicUsize::new(0);
/// Things drawn with that depth buffer since it was last wiped, and in this whole picture.
static DRAWN: AtomicU32 = AtomicU32::new(0);
static SCENE: AtomicU32 = AtomicU32::new(0);
static DONE: AtomicBool = AtomicBool::new(false);
/// A picture with fewer things than this is no scene but a menu or a loading screen.
const A_SCENE: u32 = 60;
static WATCH: Mutex<Watch> = Mutex::new(Watch { depths: Vec::new(), kept: None, shade: None, failures: 0, pictures: 0, frames: 0, since: None, drew: None, slow: 0, fps: 0., cost: 0., last: String::new(), deep_seen: false, tried: false, turn: 0. });

struct Depth {
    texture: IDirect3DTexture9,
    /// The surface the game holds.
    surface: usize,
    size: (u32, u32),
    /// The largest part of it that was drawn on in this picture.
    drawn: (u32, u32, u32, u32),
    /// How often something was seen drawn on it in this picture: the scene is on the one with most.
    looks: u32,
}

struct Kept {
    texture: IDirect3DTexture9,
    size: (u32, u32),
    /// How many things were on it, and whose it is; 0: nothing of this picture.
    drawn: u32,
    part: (u32, u32, u32, u32),
}

struct Watch {
    /// When the last picture was made.
    drew: Option<std::time::Instant>,
    depths: Vec<Depth>,
    kept: Option<Kept>,
    shade: Option<Shade>,
    failures: u32,
    /// Pictures that got their effects, and pictures shown since `since`.
    pictures: u32,
    frames: u32,
    since: Option<Instant>,
    slow: u32,
    fps: f32,
    cost: f32,
    last: String,
    deep_seen: bool,
    tried: bool,
    turn: f32,
}

// Only ever used behind the lock, with calls the game makes one after the other.
unsafe impl Send for Watch {}

/// Pictures a second, what the effects take of each in milliseconds, and whether the depth can be read.
pub fn measured() -> (f32, f32, bool) {
    WATCH.lock().map(|watch| (watch.fps, watch.cost, watch.deep_seen)).unwrap_or_default()
}

fn ours() -> bool {
    OURS.load(Relaxed)
}

/// Marks calls as our own while it exists.
struct Own;
impl Own {
    fn begin() -> Own {
        OURS.store(true, Relaxed);
        Own
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        OURS.store(false, Relaxed);
    }
}

/// The game wants a depth buffer. When it is one for a whole picture, it gets one that can be read. None: it makes its own.
pub unsafe fn depth_wanted(device: &IDirect3DDevice9, size: (u32, u32), format: D3DFORMAT, samples: i32) -> Option<IDirect3DSurface9> {
    if ours() {
        return None;
    }
    note(&format!("depth buffer {}x{} format {} samples {samples}", size.0, size.1, format.0));
    let picture = size.0 >= 640 && size.1 >= 360 && size.0 > size.1;
    if !picture || samples > 1 || ![D3DFMT_D24S8, D3DFMT_D24X8].contains(&format) || set().no_effects {
        return None;
    }
    let texture = match shade::readable_depth(device, size) {
        Ok(texture) => texture,
        Err(why) => {
            note(&format!("this graphics card has no depth buffer that can be read: {why}"));
            return None;
        }
    };
    let surface = texture.GetSurfaceLevel(0).ok()?;
    let mut watch = WATCH.lock().ok()?;
    watch.depths.push(Depth { surface: surface.as_raw() as usize, texture, size, drawn: (0, 0, 0, 0), looks: 0 });
    note("it can be read");
    Some(surface)
}

/// Another depth buffer is in use.
pub fn depth_set(surface: usize) {
    if ours() {
        return;
    }
    let known = surface != 0 && WATCH.try_lock().is_ok_and(|watch| watch.depths.iter().any(|depth| depth.surface == surface));
    if known && DEEP.load(Relaxed) != surface {
        // Another scene, or the same after a shadow was drawn.
        DEEP.store(surface, Relaxed);
    } else if !known {
        DEEP.store(0, Relaxed);
    }
}

pub fn target_set(surface: usize) {
    if !ours() {
        TARGET.store(surface, Relaxed);
    }
}

/// The depth is about to be wiped. If the scene was on it, it is kept: some things are drawn in front with a depth of their
/// own.
pub unsafe fn wiped(device: &IDirect3DDevice9) {
    let deep = DEEP.load(Relaxed);
    if ours() || deep == 0 {
        return;
    }
    let drawn = DRAWN.swap(0, Relaxed);
    if drawn < A_SCENE || !ACTIVE.load(Relaxed) && !CHARGING.load(Relaxed) || DONE.load(Relaxed) {
        return;
    }
    let Ok(mut watch) = WATCH.lock() else { return };
    let watch = &mut *watch;
    let (Some(shade), Some(depth)) = (&watch.shade, watch.depths.iter().find(|depth| depth.surface == deep)) else { return };
    if watch.kept.as_ref().is_some_and(|kept| kept.drawn >= drawn) {
        return;
    }
    let _own = Own::begin();
    if watch.kept.as_ref().is_none_or(|kept| kept.size != depth.size) {
        watch.kept = shade::kept_depth(device, depth.size).ok().map(|texture| Kept { texture, size: depth.size, drawn: 0, part: (0, 0, 0, 0) });
    }
    if let Some(kept) = &mut watch.kept {
        let done = shade.keep_depth(&depth.texture, &kept.texture, depth.size);
        crate::hooks::again(device);
        if done.is_ok() {
            (kept.drawn, kept.part) = (drawn, depth.drawn);
        }
    }
}

/// Whether the game itself draws now, with the depth of a scene.
pub fn in_scene() -> bool {
    !ours() && DEEP.load(Relaxed) != 0
}

pub fn target() -> usize {
    TARGET.load(Relaxed)
}

/// How large the picture is that goes on the screen: with a smaller window DCUO still draws on its large one, in the upper left. 0: all of it.
static SHOWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// What of its picture DCUO is about to show: left, top, right and bottom.
pub unsafe fn shows(from: *const [i32; 4]) {
    let part = from.as_ref().filter(|part| part[0] == 0 && part[1] == 0 && part[2] > 0 && part[3] > 0);
    SHOWN.store(part.map_or(0, |part| (part[2] as u64) << 32 | part[3] as u64), Relaxed);
}

/// DCUO's picture, how large it is as far as anybody sees it, and what its dots are made of.
pub unsafe fn picture(device: &IDirect3DDevice9) -> windows::core::Result<(IDirect3DSurface9, (u32, u32), D3DFORMAT)> {
    let screen = device.GetBackBuffer(0, 0, D3DBACKBUFFER_TYPE_MONO)?;
    let mut about = D3DSURFACE_DESC::default();
    screen.GetDesc(&mut about)?;
    let shown = SHOWN.load(Relaxed);
    let (w, h) = ((shown >> 32) as u32, shown as u32);
    Ok((screen, if shown == 0 || w > about.Width || h > about.Height { (about.Width, about.Height) } else { (w, h) }, about.Format))
}

/// The game draws one more thing.
#[inline]
pub unsafe fn draws(device: &IDirect3DDevice9) {
    let effects_too = ACTIVE.load(Relaxed) || CHARGING.load(Relaxed);
    if ours() || !effects_too && !crate::hud::WANTED.load(Relaxed) {
        return;
    }
    let deep = DEEP.load(Relaxed);
    if deep != 0 {
        SCENE.fetch_add(1, Relaxed);
        if DRAWN.fetch_add(1, Relaxed) % 32 == 8 {
            looks_at(device, deep);
        }
    }
    let target = TARGET.load(Relaxed);
    if target != 0 && target == SCREEN.load(Relaxed) && !DONE.load(Relaxed) && SCENE.load(Relaxed) >= A_SCENE {
        // The scene is there. What can be seen through now is no more part of it.
        let mut through = 0;
        if device.GetRenderState(D3DRS_ALPHABLENDENABLE, &mut through).is_ok() && through != 0 {
            if effects_too {
                effects(device, false);
            }
            DONE.store(true, Relaxed);
            // DCUO's texts come next: this is how the picture looks without them.
            {
                let _own = Own::begin();
                crate::hud::keep(device);
            }
            crate::hooks::again(device);
        }
    }
}

/// What the game tells the shaders while it draws the scene, for a check: (first, count) -> how often, and the last one.
pub static TOLD: Mutex<std::collections::BTreeMap<(u32, u32), (u32, Vec<f32>)>> = Mutex::new(std::collections::BTreeMap::new());

/// How often it was told anything: by the game or here, without and with a scene.
pub static CALLS: [[AtomicU32; 2]; 2] = [const { [const { AtomicU32::new(0) }; 2] }; 2];

/// The camera of the scene, from the last numbers that were one.
static SEEN_FROM: Mutex<Camera> = Mutex::new(Camera::USUAL);

/// The depth buffer of the scene, as the last picture had it: what is drawn on others, such as shadows, has a camera of its own.
static MAIN: AtomicUsize = AtomicUsize::new(0);

/// How the camera moves through the world, in a sixtieth of a second, evened out over a few pictures.
fn moved(at: [f32; 3]) -> [f32; 3] {
    // For the test program: "x,y,z".
    static TEST: LazyLock<Option<[f32; 3]>> = LazyLock::new(|| std::env::var("DCUO_MOVE").ok()?.split(',').filter_map(|word| word.parse().ok()).collect::<Vec<f32>>().try_into().ok());
    if let Some(test) = *TEST {
        return test;
    }
    static LAST: Mutex<Option<(Instant, [f32; 3], [f32; 3])>> = Mutex::new(None);
    let Ok(mut last) = LAST.lock() else { return [0.; 3] };
    let now = Instant::now();
    let (before, from, moves) = last.unwrap_or((now, at, [0.; 3]));
    let seconds = (now - before).as_secs_f32();
    if last.is_some() && seconds < 0.001 {
        return moves;
    }
    let step: [f32; 3] = std::array::from_fn(|n| (at[n] - from[n]) / seconds.max(0.001) / 60.);
    // Another place all at once is no movement.
    let far = step.iter().map(|part| part * part).sum::<f32>().sqrt();
    let new = if last.is_none() || seconds > 0.5 || !far.is_finite() || far > 700. { [0.; 3] } else { std::array::from_fn(|n| moves[n] + (step[n] - moves[n]) * 0.45) };
    *last = Some((now, at, new));
    new
}

/// Where the hero is. (The camera of a check's little city follows nobody.)
fn hero_at(camera: Camera) -> Option<[f32; 3]> {
    // `inside` only knows heroes who can fly; `ways` knows every other as well.
    let at = crate::ways::place().or_else(crate::inside::place)?;
    // A camera that is somewhere else altogether, as in a film of the game, doesn't show it.
    at.iter().zip(camera.at).all(|(one, other)| (one - other).abs() < 6000.).then_some(at)
}

/// For the log: whether the camera the effects know turns in every picture in which the game's own does. Otherwise the sky they paint lags.
fn keeps_up(camera: &Camera) {
    #[derive(Default)]
    struct Count {
        began: Option<Instant>,
        last: [[f32; 3]; 2],
        pictures: u32,
        turns: [u32; 2],
        late: u32,
        apart: [f32; 2],
        mains: Vec<usize>,
        told: u32,
    }
    static COUNT: Mutex<Option<Count>> = Mutex::new(None);
    let Ok(mut count) = COUNT.try_lock() else { return };
    let count = count.get_or_insert_default();
    let game = crate::inside::camera_looks();
    if count.told >= 30 || game == [0.; 3] {
        return;
    }
    let apart = |a: [f32; 3], b: [f32; 3]| (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt().to_degrees();
    let turned = [apart(game, count.last[0]) > 0.02, apart(camera.ahead, count.last[1]) > 0.02];
    count.pictures += 1;
    (0..2).for_each(|n| count.turns[n] += u32::from(turned[n]));
    count.late += u32::from(turned[0] && !turned[1]);
    count.apart[0] += apart(game, camera.ahead);
    count.apart[1] += apart(count.last[0], camera.ahead);
    count.last = [game, camera.ahead];
    let main = MAIN.load(Relaxed);
    if !count.mains.contains(&main) {
        count.mains.push(main);
    }
    let began = *count.began.get_or_insert_with(Instant::now);
    if began.elapsed() >= Duration::from_secs(1) {
        if count.turns[0] > 15 {
            let many = count.pictures as f32;
            note(&format!("camera: {} pictures in {:.2} s, the game's turned in {}, ours in {}, {} times not with it; apart {:.2} degrees, from the one before {:.2}; {} depth buffers", count.pictures, began.elapsed().as_secs_f32(), count.turns[0], count.turns[1], count.late, count.apart[0] / many, count.apart[1] / many, count.mains.len()));
            count.told += 1;
        }
        *count = Count { last: count.last, told: count.told, ..Count::default() };
    }
}

/// Whether what is drawn on this depth buffer is the scene, as far as that is known.
fn scenic(deep: usize) -> bool {
    let main = MAIN.load(Relaxed);
    deep != 0 && (main == 0 || main == deep)
}

pub fn seen_from() -> Camera {
    SEEN_FROM.lock().map_or(Camera::USUAL, |camera| *camera)
}

#[inline]
pub unsafe fn numbers(first: u32, numbers: *const f32, count: u32) {
    // The first four are how the world becomes the picture, the sixth how far the world was moved for that.
    // Once the scene is there its camera is known; what comes after that is texts and the like.
    if (first == 0 && count >= 4 || first == 5 && count == 1) && !numbers.is_null() && !ours() && scenic(DEEP.load(Relaxed)) && !DONE.load(Relaxed) {
        if let Ok(mut camera) = SEEN_FROM.try_lock() {
            // Passes over the whole picture tell a camera of their own, which is none, and a place that is none either.
            static REAL: AtomicBool = AtomicBool::new(false);
            if first == 5 {
                if REAL.swap(false, Relaxed) {
                    camera.at = [-*numbers, -*numbers.add(1), -*numbers.add(2)];
                }
            } else {
                let new = Camera::read(std::slice::from_raw_parts(numbers, 16));
                REAL.store(new.is_some(), Relaxed);
                if let Some(new) = new {
                    *camera = Camera { at: camera.at, ..new };
                }
            }
        }
    }
    if !crate::snap::wanted() {
        return;
    }
    CALLS[usize::from(ours())][usize::from(DEEP.load(Relaxed) != 0)].fetch_add(1, Relaxed);
    if ours() || DEEP.load(Relaxed) == 0 || numbers.is_null() {
        return;
    }
    if let Ok(mut told) = TOLD.try_lock() {
        let one = told.entry((first, count)).or_default();
        one.0 += 1;
        if one.0 > 1 && one.0 % 97 != 0 {
            return;
        }
        one.1 = std::slice::from_raw_parts(numbers, (count as usize * 4).min(48)).to_vec();
    }
}

/// How large the last picture was.
static SIZE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Which part of its pictures the game draws the scene on: often they are a little larger than the screen. Shadows are drawn on the same ones,
/// and with a small window on a larger part than the scene: what is as large as the screen is right.
unsafe fn looks_at(device: &IDirect3DDevice9, deep: usize) {
    let mut view = D3DVIEWPORT9::default();
    if device.GetViewport(&mut view).is_err() {
        return;
    }
    if let Ok(mut watch) = WATCH.try_lock() {
        if let Some(depth) = watch.depths.iter_mut().find(|depth| depth.surface == deep) {
            depth.looks += 1;
            let is_scene = |w: u32, h: u32| u64::from(w) << 32 | u64::from(h) == SIZE.load(Relaxed);
            if is_scene(view.Width, view.Height) || !is_scene(depth.drawn.2, depth.drawn.3) && view.Width * view.Height > depth.drawn.2 * depth.drawn.3 {
                depth.drawn = (view.X, view.Y, view.Width, view.Height);
            }
        }
    }
}

fn share(part: (u32, u32, u32, u32), size: (u32, u32)) -> [f32; 4] {
    if part.2 == 0 || part.3 == 0 {
        return [1., 1., 0., 0.];
    }
    let (w, h) = (size.0 as f32, size.1 as f32);
    [part.2 as f32 / w, part.3 as f32 / h, part.0 as f32 / w, part.1 as f32 / h]
}

unsafe fn effects(device: &IDirect3DDevice9, own_scene: bool) {
    if DONE.swap(true, Relaxed) {
        return;
    }
    let look = match SET.try_lock() {
        Ok(set) if set.on && !set.no_effects => set.look.clone(),
        // Only what gathers for the jump, on the game's own picture.
        Ok(_) => Look::of(0),
        Err(_) => return,
    };
    let Ok(mut watch) = WATCH.lock() else { return };
    let watch = &mut *watch;
    let _own = Own::begin();
    if !watch.tried {
        watch.tried = true;
        Try::Effects.begins();
    }
    let result = (|| -> windows::core::Result<()> {
        let (screen, size, format) = picture(device)?;
        SIZE.store(u64::from(size.0) << 32 | u64::from(size.1), Relaxed);
        if watch.shade.as_ref().is_none_or(|shade| !shade.fits(device, size)) {
            watch.shade = None;
            watch.shade = Some(Shade::new(device, size, format)?);
            note(&format!("effects for {}x{} format {}: {look:?}", size.0, size.1, format.0));
        }
        let Some(shade) = &mut watch.shade else { return Ok(()) };
        let deep = DEEP.load(Relaxed);
        let deep_now = deep;
        // Not the one in use now: DCUO has several, and by the time the texts begin it holds an empty one.
        let depth = watch.depths.iter().filter(|depth| depth.drawn.2 != 0).max_by_key(|depth| (depth.looks, depth.surface == deep));
        MAIN.store(depth.map_or(0, |depth| depth.surface), Relaxed);
        let kept = watch.kept.as_ref().filter(|kept| kept.drawn > DRAWN.load(Relaxed));
        let deep = match (kept, depth) {
            _ if !look.needs_depth() && !crate::scene::any() && doom::shown().is_none() && !sprites::any() && !force::any() && !energy::any() && !board::any() && !crate::webs::any() && space::shown().is_none() && !crate::water::wet() && !CHARGING.load(Relaxed) => None,
            (Some(kept), _) => Some(Deep { texture: &kept.texture, size: kept.size, part: share(kept.part, kept.size) }),
            (None, Some(depth)) => Some(Deep { texture: &depth.texture, size: depth.size, part: share(depth.drawn, depth.size) }),
            _ => None,
        };
        watch.deep_seen = deep.is_some() || !look.needs_depth() && !watch.depths.is_empty();
        watch.turn = (watch.turn + 0.7) % std::f32::consts::TAU;
        // Now and then the log gets a look at the depth.
        let probe = [120, 1800, 9000].contains(&watch.pictures);
        if probe {
            let all = watch.depths.iter().map(|depth| format!("{}x{} seen {} times{}", depth.size.0, depth.size.1, depth.looks, if depth.surface == deep_now { ", in use" } else { "" })).collect::<Vec<_>>().join("; ");
            note(&format!("depth buffers: {all}; found one: {}", deep.is_some()));
        }
        let about_depth = deep.as_ref().map(|deep| format!("{}x{} part {:?} {}", deep.size.0, deep.size.1, deep.part, if kept.is_some() { "kept" } else { "as it is" }));
        let camera = seen_from();
        weather::looking(camera.ahead);
        keeps_up(&camera);
        if crate::ways::log::on() {
            crate::ways::log::say(&format!("camera ahead {:.4} {:.4} {:.4} at {:.0} {:.0} {:.0} game {:?}", camera.ahead[0], camera.ahead[1], camera.ahead[2], camera.at[0], camera.at[1], camera.at[2], crate::inside::camera_looks()));
        }
        let up = space::shown();
        let water = crate::water::shown(&camera);
        let mut now = weather::now();
        // It doesn't rain up there, and not in a room.
        now.outside *= if water.is_some() || crate::solid::in_room() { 0. } else { up.map_or(1., |up| (1. - 2. * up.much).max(0.)) };
        let sky = (now.rain > 0.005 || now.wet > 0.005 || now.flash > 0. || look.reflect > 0.).then_some((now, look.reflect, look.corners == 2));
        if probe {
            note(&format!("camera {camera:?}; weather {now:?}"));
        }
        let deep_there = deep.is_some();
        let light = clock::light(clock::hour());
        let mut built = if deep_there { crate::scene::shown(&camera, light) } else { Default::default() };
        // In a room of ours: how high the floor is that the hero stands on, or stood on before a jump.
        let floor = crate::solid::in_room().then(crate::ways::place).flatten().map(|at| crate::solid::floor(at, at[2] + 40., at[2] - 500., true).unwrap_or(at[2]));
        let sky = sky.filter(|_| floor.is_none());
        // What rolls through the water in the street.
        let wheels: Vec<([f32; 3], f32)> = if sky.is_some_and(|sky| sky.0.wet > 0.02) { hero_at(camera).map(|hero| cars::wheels(hero).into_iter().chain(crate::scene::wheels(hero)).collect()).unwrap_or_default() } else { Vec::new() };
        let passed = watch.drew.replace(std::time::Instant::now()).map_or(0., |since| since.elapsed().as_secs_f32()).min(0.1);
        // The pattern stands still: a moving one would flicker without older pictures to mix it with.
        shade.run(&screen, deep, &look, More { day: clock::shown(&weather::map(), look.time, camera.at, camera.ahead).filter(|_| deep_there && floor.is_none()), charge: charge::shown(), rush: rush::shown(look.rush), motion: blur::shown(&camera, look.blur).filter(|_| deep_there), weather: sky, doom: doom::shown().filter(|_| deep_there).and_then(|end| end.under(water.as_ref().map_or(f32::MIN, |water| water.how[0]))), space: up.filter(|_| deep_there), water: water.filter(|_| deep_there), force: force::shown().filter(|_| deep_there), flats: if deep_there { sprites::shown(&camera).into_iter().chain(force::flats(&camera, hero_at(camera)).into_iter().filter(|_| sprites::files().is_some())).chain(energy::flats(&camera)).collect() } else { Vec::new() }, cars: if deep_there { let day = clock::light(clock::hour()); (cars::shown(&camera, day), day) } else { Default::default() }, boards: if deep_there { board::shown(&camera, clock::light(clock::hour())) } else { Vec::new() }, built: if deep_there { (std::mem::take(&mut built.corners), light, std::mem::take(&mut built.placed)) } else { Default::default() }, lamps: built.near, pond: crate::pond::shown(&camera, hero_at(camera), &wheels, sky.is_some_and(|sky| sky.0.wet * sky.0.outside > 0.02) && deep_there, passed), room: floor.filter(|_| deep_there), webs: if deep_there { let day = clock::light(clock::hour()); (crate::webs::shown(&camera, day), day) } else { Default::default() }, lights: if deep_there { energy::solids(&camera) } else { Default::default() }, camera, moves: moved(camera.at), hero: hero_at(camera) }, own_scene, probe)?;
        watch.cost = shade.cost;
        if let Some(seen) = shade.probe.take() {
            let row = |from: usize| seen[from..from + 16].iter().map(|far| if *far > 200_000. { "sky".to_owned() } else { format!("{far:.0}") }).collect::<Vec<_>>().join(" ");
            note(&format!("depth {}; things in the scene {}; effects before the texts: {}; {:.2} ms\n    upper  {}\n    middle {}\n    lower  {}", about_depth.unwrap_or_default(), SCENE.load(Relaxed), !own_scene, shade.cost, row(16), row(64), row(112)));
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            watch.pictures += 1;
            watch.failures = 0;
            if watch.pictures == 600 {
                Try::Effects.worked();
                note(&format!("the effects hold: {:.2} ms a picture, depth {}", watch.cost, watch.deep_seen));
            }
        }
        Err(why) => {
            let said = why.to_string();
            if said != watch.last {
                note(&format!("effects: {said}"));
                watch.last = said;
            }
            watch.failures += 1;
            watch.shade = None;
        }
    }
}

/// The picture is finished and goes on the screen.
pub unsafe fn shown(device: &IDirect3DDevice9) {
    let scene = SCENE.swap(0, Relaxed);
    if (ACTIVE.load(Relaxed) || CHARGING.load(Relaxed)) && scene >= A_SCENE && !DONE.load(Relaxed) {
        effects(device, true);
    }
    DONE.store(false, Relaxed);
    let seconds = charge::tick();
    rush::tick(seconds);
    weather::tick(set().look.weather, seconds);
    doom::tick(seconds);
    space::tick(seconds);
    sprites::tick(seconds, hero_at(seen_from()));
    force::tick(seconds);
    energy::shown_tick(seconds, hero_at(seen_from()), &seen_from());
    crate::tint::shown();
    let now = set();
    CHARGING.store(!now.no_effects && (crate::scene::any() || charge::shown().is_some() || doom::shown().is_some() || sprites::any() || force::any() || energy::any() || board::any() || crate::webs::any() || space::shown().is_some() || now.on && rush::shown(now.look.rush).is_some()), Relaxed);
    DRAWN.store(0, Relaxed);
    if AGAIN.swap(false, Relaxed) {
        sampler_again(device);
    }
    {
        let _own = Own::begin();
        // Only the number is needed, to tell whether the game draws on it.
        SCREEN.store(device.GetBackBuffer(0, 0, D3DBACKBUFFER_TYPE_MONO).map_or(0, |screen| screen.as_raw() as usize), Relaxed);
        TARGET.store(device.GetRenderTarget(0).map_or(0, |target| target.as_raw() as usize), Relaxed);
    }
    let mut lower = None;
    if let Ok(mut watch) = WATCH.lock() {
        let watch = &mut *watch;
        // The game let go of a depth buffer: so does this.
        watch.depths.retain(|depth| shade::holders(&depth.texture) > 1);
        watch.depths.iter_mut().for_each(|depth| (depth.drawn, depth.looks) = ((0, 0, 0, 0), 0));
        if let Some(kept) = &mut watch.kept {
            kept.drawn = 0;
        }
        watch.frames += 1;
        let since = *watch.since.get_or_insert_with(Instant::now);
        if since.elapsed() >= Duration::from_secs(1) {
            watch.fps = watch.frames as f32 / since.elapsed().as_secs_f32();
            (watch.frames, watch.since) = (0, Some(Instant::now()));
            engine::STEADY.store(scene >= A_SCENE, Relaxed);
            watch.slow = if scene >= A_SCENE && watch.cost > 6. { watch.slow + 1 } else { 0 };
            if watch.slow >= 12 {
                watch.slow = 0;
                lower = Some(watch.cost);
            }
        }
        if watch.failures > 60 {
            watch.failures = 0;
            lower = None;
            note("the effects went wrong too often and are off");
            ACTIVE.store(false, Relaxed);
        }
    }
    // A friend's slower card gets a lower level by itself, unless somebody chose one.
    if let Some(cost) = lower {
        change(|set| {
            if let Some(level) = set.look.level().filter(|level| !set.picked && *level > 0) {
                set.look = Look::of(level - 1);
                set.news = format!("{} was slow on this graphics card ({cost:.0} ms a picture), so this is {} now.", LEVELS[level], LEVELS[level - 1]);
                note(&set.news);
            }
        });
    }
}

/// The device is about to be made anew, for example for another size of the window. Whatever lives on the card has to go first.
pub fn lost() {
    crate::stage::clears();
    if let Ok(mut watch) = WATCH.lock() {
        (watch.shade, watch.kept) = (None, None);
        watch.depths.clear();
    }
    for place in [&SCREEN, &TARGET, &DEEP] {
        place.store(0, Relaxed);
    }
    crate::hud::lost();
    crate::menu::lost();
    note("the game made its picture anew");
}

// --- textures ------------------------------------------------------------------------------------------------

/// Textures are read more sharply.
static SHARP: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);
const STAGES: usize = 16;
const NOBODY_SAID: u32 = u32::MAX;
/// What the game last asked for, by stage: between sizes, turn of the sizes, sharpness at an angle.
static ASKED: [[AtomicU32; 3]; STAGES] = [const { [const { AtomicU32::new(NOBODY_SAID) }; 3] }; STAGES];
const KINDS: [D3DSAMPLERSTATETYPE; 3] = [D3DSAMP_MIPFILTER, D3DSAMP_MIPMAPLODBIAS, D3DSAMP_MAXANISOTROPY];
/// How much larger a version of a texture is used than usual.
const SHARPER: f32 = -0.6;

fn better(kind: usize, value: u32) -> u32 {
    match kind {
        // From one size of a texture to the next without a line on the ground.
        0 if value == D3DTEXF_POINT.0 as u32 => D3DTEXF_LINEAR.0 as u32,
        // Some cards get orders this way; those are no numbers like this.
        1 if f32::from_bits(value).abs() < 16. => (f32::from_bits(value) + SHARPER).to_bits(),
        2 if value > 1 => value.max(16),
        _ => value,
    }
}

/// What to tell the card when the game sets how a texture is read.
#[inline]
pub fn sampler(stage: u32, what: D3DSAMPLERSTATETYPE, value: u32) -> u32 {
    if ours() || stage as usize >= STAGES {
        return value;
    }
    let Some(kind) = KINDS.iter().position(|kind| *kind == what) else { return value };
    ASKED[stage as usize][kind].store(value, Relaxed);
    if SHARP.load(Relaxed) { better(kind, value) } else { value }
}

/// After the switch was used: the game only says such things when they change.
unsafe fn sampler_again(device: &IDirect3DDevice9) {
    let _own = Own::begin();
    for (stage, asked) in ASKED.iter().enumerate() {
        for (kind, value) in asked.iter().enumerate() {
            let value = value.load(Relaxed);
            if value != NOBODY_SAID {
                let _ = device.SetSamplerState(stage as u32, KINDS[kind], if SHARP.load(Relaxed) { better(kind, value) } else { value });
            }
        }
    }
}

/// How the game made its device.
pub fn made(flags: u32) {
    note(&format!("device made, flags {flags:#x}; {:?}", set().look));
}
