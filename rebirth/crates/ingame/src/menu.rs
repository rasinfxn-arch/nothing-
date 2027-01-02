//! The developer menu: F9, or both sticks pressed in. Go anywhere, change the character, start a scene over.
use crate::draw::Painter;
use crate::graphics::{self, Look};
use crate::hooks::{free_cursor, OPEN, WINDOW};
use crate::link::{Group, Link, Somebody};
use crate::pad;
use egui::{pos2, vec2, Align2, Color32, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, ScrollArea, Shape, Stroke, Ui, UiBuilder, ViewportId};
use look::pad::{Buttons, Pad};
use look::*;
use crate::shout::{Kind, Shouts};
use crate::speedo::Speedo;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct3D9::{IDirect3DDevice9};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Input::XboxController::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, WM_CHAR, WM_KEYDOWN};

/// The buttons in the Speed Force.
const FORCE: Paint = [rgb(255, 176, 66), rgb(206, 84, 20), rgb(140, 34, 12)];
const SIZE: egui::Vec2 = vec2(800.0, 600.0);
/// How often the menu asks where the player is while it is open.
const ASK: Duration = Duration::from_millis(700);
const TABS: [&str; 13] = ["Go To", "Spawn", "Build", "Hero", "Colors", "Material", "RP", "Play As", "Custom", "Moves", "Mission", "Graphics", "Crew"];
/// Nothing on, only the body.
const PLAIN: &str = "Plain Body";
const SPAWN: usize = 1;
const BUILD: usize = 2;
const HERO: usize = 3;
const COLOURS: usize = 4;
const MATERIAL: usize = 5;
const RP: usize = 6;
const PLAY_AS: usize = 7;
const CUSTOM: usize = 8;
const MOVES: usize = 9;
const GRAPHICS: usize = 11;
const CREW: usize = 12;
/// How high a line of the list of characters is, with the space under it.
const LINE: f32 = 34.0;
/// Keys the player typed for looking somebody up. The last one is Backspace.
static TYPED: Mutex<String> = Mutex::new(String::new());
const BACK: char = '\u{8}';

/// After the menu closes the game gets no controller until everything is let go, or B would also dodge.
pub static HOLD: AtomicBool = AtomicBool::new(false);
/// What the window and the mouse did since the last picture.
static WAITING: Mutex<Waiting> = Mutex::new(Waiting { events: Vec::new(), moved: (0, 0) });
static MENU: Mutex<Option<Menu>> = Mutex::new(None);

struct Waiting {
    events: Vec<Event>,
    moved: (i32, i32),
}

/// The Wardrobe has the whole picture instead of the menu's window.
static DRESSES: AtomicBool = AtomicBool::new(false);

/// Opens the Wardrobe, from wherever one is.
pub fn wardrobe() {
    DRESSES.store(true, Relaxed);
    crate::camera::dresses(true);
    if !OPEN.load(Relaxed) {
        toggle();
    }
}

/// The key for the Wardrobe: opens it, or closes it.
pub fn wardrobe_key() {
    if dresses() {
        return toggle();
    }
    crate::wheel::closes_all();
    wardrobe();
}

/// The Wardrobe is open.
pub fn dresses() -> bool {
    OPEN.load(Relaxed) && DRESSES.load(Relaxed)
}

pub fn toggle() {
    if crate::roster::shows() {
        return;
    }
    let open = !OPEN.load(Relaxed);
    if !open && DRESSES.swap(false, Relaxed) {
        crate::camera::dresses(false);
    }
    HOLD.store(!open, Relaxed);
    OPEN.store(open, Relaxed);
}

/// A key pressed while the menu is open.
pub fn key(message: u32, code: usize) {
    if message == WM_CHAR {
        if let (Some(letter), Ok(mut typed)) = (char::from_u32(code as u32), TYPED.lock()) {
            if letter == BACK || !letter.is_control() {
                typed.push(letter);
            }
        }
        return;
    }
    if message != WM_KEYDOWN {
        return;
    }
    let key = match code as u16 {
        VK_ESCAPE => return toggle(),
        VK_UP => Key::ArrowUp,
        VK_DOWN => Key::ArrowDown,
        VK_LEFT => Key::ArrowLeft,
        VK_RIGHT => Key::ArrowRight,
        VK_TAB => Key::Tab,
        VK_RETURN => Key::Enter,
        _ => return,
    };
    if let Ok(mut waiting) = WAITING.lock() {
        waiting.events.extend([true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }));
    }
}

pub fn scroll(notches: f32) {
    if let Ok(mut waiting) = WAITING.lock() {
        waiting.events.push(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, notches), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE });
    }
}

/// Mouse movement the game was told about while the pointer itself stood still.
pub fn moved(x: i32, y: i32) {
    if let Ok(mut waiting) = WAITING.lock() {
        waiting.moved.0 += x;
        waiting.moved.1 += y;
    }
}

fn buttons(g: &XINPUT_GAMEPAD) -> Buttons {
    let on = |bit: u16| g.wButtons & bit != 0;
    Buttons {
        up: on(XINPUT_GAMEPAD_DPAD_UP), down: on(XINPUT_GAMEPAD_DPAD_DOWN), left: on(XINPUT_GAMEPAD_DPAD_LEFT), right: on(XINPUT_GAMEPAD_DPAD_RIGHT),
        confirm: on(XINPUT_GAMEPAD_A), back: on(XINPUT_GAMEPAD_B), previous: on(XINPUT_GAMEPAD_LEFT_SHOULDER), next: on(XINPUT_GAMEPAD_RIGHT_SHOULDER),
    }.stick(g.sThumbLX as f32 / 32768.0, g.sThumbLY as f32 / 32768.0)
}

/// The menu's arrow, in the game's own pixels.
#[derive(Default)]
struct Arrow {
    place: Pos2,
    /// Where the system's pointer was, and when it was last seen to move.
    system: Option<((i32, i32), Duration)>,
}

impl Arrow {
    /// It is where the system's pointer is. Only while the game holds that still does the movement itself count. The game is told of
    /// a movement up to a picture later than the pointer makes it: added to a pointer that had just stopped, it made the arrow slide on.
    fn step(&mut self, system: (i32, i32), moved: (i32, i32), now: Duration, screen: egui::Vec2) -> Pos2 {
        match self.system {
            Some((was, when)) if was == system => {
                if now.saturating_sub(when) > Duration::from_millis(300) {
                    self.place += vec2(moved.0 as f32, moved.1 as f32);
                }
            }
            _ => (self.system, self.place) = (Some((system, now)), pos2(system.0 as f32, system.1 as f32)),
        }
        self.place = self.place.clamp(Pos2::ZERO, screen.to_pos2());
        self.place
    }
}

struct Menu {
    roster: crate::roster::Roster,
    ctx: egui::Context,
    painter: Painter,
    link: Link,
    start: Instant,
    pad: Pad,
    sticks: bool,
    was_open: bool,
    mouse: Pos2,
    arrow: Arrow,
    clicked: bool,
    asked: Option<Instant>,
    /// The city from above: of which map it is, and its picture; when it was asked for; and whether only what is near is shown.
    city: Option<(String, Option<egui::TextureHandle>)>,
    wanted_city: Option<Instant>,
    near: bool,
    tab: usize,
    level: i64,
    /// Who is being looked for, and the group that is open.
    search: String,
    group: Option<usize>,
    /// When the list of characters was asked for.
    wanted: Option<Instant>,
    /// The same for the list of animations, which part of that tab is open, and which group.
    wanted_moves: Option<Instant>,
    part: usize,
    sort: Option<usize>,
    /// The part of the RP tab that is open.
    act: usize,
    /// The same for the maps.
    wanted_maps: Option<Instant>,
    region: Option<usize>,
    /// When the hero's speed was asked for.
    paced: Option<Instant>,
    /// The same for the list of materials, and which part of the hero gets the next one.
    wanted_materials: Option<Instant>,
    dresses: usize,
    /// Only materials that begin with this: a controller can't type.
    letter: Option<char>,
    /// When it was asked for which screen the game shows.
    screen: Option<Instant>,
    /// The hero's own display, and when the ground around it was asked for.
    display: crate::hud::Display,
    ground: Option<Instant>,
    speedo: Speedo,
    shouts: Shouts,
    /// The Wardrobe, whether it was open in the last picture, when what is in it was asked for, and what was typed for it.
    wardrobe: crate::wardrobe::Wardrobe,
    dressed: bool,
    wanted_closet: Option<Instant>,
    letters: String,
    /// Who is brought: as what (enemy, friend, dummy), how many, and how strong. Which props are open, and their color.
    brings: (usize, u64, u64),
    /// What whoever is brought wears instead of its own suit, whether in the hero's colours, and whether one is picking it.
    suit: Option<(String, Vec<u32>)>,
    mine: bool,
    picks_suit: bool,
    /// Play As: everybody there is a plain body of, and only those.
    bare: bool,
    /// Whether the allies fight along.
    defends: bool,
    props: (usize, u8),
}

// Only ever used behind the lock, from whichever thread shows the game's picture.
unsafe impl Send for Menu {}

/// The device is about to be made anew.
pub fn lost() {
    if let Ok(mut menu) = MENU.try_lock() {
        if let Some(menu) = menu.as_mut() {
            menu.painter.give_back();
        }
    }
}

/// Runs before every picture the game shows.
pub unsafe fn frame(device: &IDirect3DDevice9) {
    let Ok(mut menu) = MENU.lock() else { return };
    let menu = menu.get_or_insert_with(|| {
        let ctx = egui::Context::default();
        apply(&ctx);
        Menu {
            ctx, painter: Painter::default(), link: Link::new(std::env::var("DCUO_MENU").unwrap_or_default()), start: Instant::now(), pad: Pad::default(),
            roster: Default::default(), sticks: false, was_open: false, mouse: pos2(200.0, 200.0), arrow: Arrow::default(), clicked: false, asked: None, city: None, wanted_city: None, near: false, tab: 0, level: 0, search: String::new(), group: None, wanted: None, wanted_moves: None, part: 0, sort: None, act: 0, wanted_maps: None, region: None, paced: None, wanted_materials: None, dresses: 0, letter: None, screen: None, display: Default::default(), ground: None, speedo: Speedo::default(), shouts: Shouts::default(), wardrobe: Default::default(), dressed: false, wanted_closet: None, letters: String::new(), brings: (0, 1, 1), suit: None, mine: false, picks_suit: false, bare: false, defends: false, props: (0, 0),
        }
    });
    menu.frame(device);
}

/// The button for what the hero is next to, and what it does, under the middle of the picture.
fn prompt(ui: &mut Ui, near: crate::things::Near, seconds: f64) {
    use crate::things::Near;
    let does = match near {
        Near::Seat => "Sit Down",
        Near::Shut => "Open",
        Near::Open => "Close",
        Near::Sits => "Stand Up",
        Near::Beaten => "Arrest",
        Near::Water => "Dive",
    };
    let button = match pad::in_hand() {
        None => "E",
        Some(crate::prompts::Kind::Xbox) => "B",
        Some(_) => "O",
    };
    crate::badges::draw(ui, button, does, 0.68, seconds);
}

fn key_name(key: u8) -> String {
    char::from(key).to_string()
}

/// What is behind the doors near the hero, over each of them.
fn signs(ui: &mut Ui, camera: &crate::shade::Camera, seconds: f64) {
    let (all, paint) = (ui.max_rect(), ui.painter());
    for (at, text, good) in crate::scene::labels() {
        let (on, seen) = crate::life::spot(camera, at, all);
        if !seen {
            continue;
        }
        let away = (0..3).map(|n| (at[n] - camera.at[n]).powi(2)).sum::<f32>().sqrt();
        let fade = ((2600. - away) / 700.).clamp(0., 1.);
        let ink = if good { Color32::from_rgb(120, 236, 160) } else { Color32::from_rgb(214, 232, 255) };
        crate::badges::sign(paint, on, &text, ink, text.ends_with("FOR SALE"), fade, seconds);
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// How mighty the hero is, and what that is good for.
fn show_might(ui: &mut Ui, might: &Value) {
    let number = |name: &str| might[name].as_i64().unwrap_or(0);
    heading(ui, &format!("Might level {}", number("level").max(1)));
    let next = if number("needs") > 0 { format!("{} of {} for the next.   ", number("have"), number("needs")) } else { String::new() };
    ui.label(format!("{next}You hit {}% harder and are {}% tougher.", number("hits"), number("takes")));
    ui.label(egui::RichText::new("Stop crimes and beat bosses to grow.").size(12.5).color(MUTED));
    ui.add_space(4.0);
}

fn list(all: &[String]) -> Vec<&str> {
    all.iter().map(String::as_str).collect()
}

/// A part of the picture with four buttons, the one in use lit. Answers with the one that was clicked.
fn four(ui: &mut Ui, name: &str, note: &str, labels: [&str; 4], now: Option<usize>) -> Option<usize> {
    let mut picked = None;
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let rest = ui.available_width() - 4.0 * (54.0 + gap);
        ui.allocate_ui(vec2(rest, 30.0), |ui| ui.vertical(|ui| {
            ui.set_width(rest);
            ui.label(egui::RichText::new(name).size(14.0).color(TEXT));
            ui.label(egui::RichText::new(note).size(11.5).color(MUTED));
        }));
        for (at, label) in labels.into_iter().enumerate() {
            if small_button(ui, label, 54.0, true, if now == Some(at) { PICKED } else { TEAL }) {
                picked = Some(at);
            }
        }
    });
    picked
}

/// How strong a part of the picture is, in steps for a button.
fn strength(ui: &mut Ui, name: &str, note: &str, now: f32, steps: [f32; 3]) -> Option<f32> {
    let all = [0.0, steps[0], steps[1], steps[2]];
    four(ui, name, note, ["Off", "Soft", "Usual", "Strong"], all.iter().position(|step| (step - now).abs() < 0.02)).map(|at| all[at])
}

/// Low, Medium, High and Epic, and a switch for every part of them.
fn graphics_page(ui: &mut Ui) {
    let set = graphics::set();
    let (fps, cost, deep) = graphics::measured();
    let mut look = set.look.clone();
    heading(ui, "Graphics");
    ui.horizontal(|ui| {
        let quarter = (ui.available_width() - 24.0) / 4.0;
        for (level, name) in graphics::LEVELS.into_iter().enumerate() {
            if small_button(ui, name, quarter, true, if set.look.level() == Some(level) { PICKED } else { TEAL }) {
                look = Look::of(level);
            }
        }
    });
    let about = match set.look.level() {
        Some(0) => "DCUO's own picture. For computers that have enough to do already.",
        Some(1) => "Smooth edges, sharper, better colours, better shadows. Easy on nearly every graphics card.",
        Some(2) => "Also shading in corners, a soft glow, real materials and light in the air. For a gaming computer.",
        Some(_) => "Everything at its finest: light that bounces off things, floors that mirror the room, and the largest shadows.",
        None => "Your own mix. Pick a level to go back to one.",
    };
    ui.label(egui::RichText::new(about).size(12.5).color(MUTED));
    if !set.news.is_empty() {
        ui.label(egui::RichText::new(&set.news).size(12.5).color(AMBER));
    }
    ui.label(egui::RichText::new(if cost > 0.0 { format!("{fps:.0} pictures a second. The effects take {cost:.1} ms of each.") } else { format!("{fps:.0} pictures a second.") }).size(12.5).color(SOFT));
    let on = switch(ui, "Better graphics", "Turn this off for a look at DCUO's own picture.", set.on);
    ui.add_space(6.0);
    heading(ui, "Light and shadow");
    let shading = if deep || !set.on { "Darker where things touch." } else { "Waits for a scene with depth." };
    if let Some(value) = strength(ui, "Corner shading", shading, if look.corners > 0 { look.corner_strength } else { 0.0 }, [0.55, 0.9, 1.0]) {
        look.corners = if value > 0.0 { look.corners.max(1) } else { 0 };
        look.corner_strength = if value > 0.0 { value } else { look.corner_strength };
    }
    if look.corners > 0 {
        if switch(ui, "Fine shading", "Twice as fine, and about four times the work.", look.corners == 2) {
            look.corners = 3 - look.corners;
        }
        if switch(ui, "Bounced light", "Bright things throw some of their colour on what is near.", look.bounce) {
            look.bounce = !look.bounce;
        }
    }
    if let Some(value) = strength(ui, "Glow", "Lights and powers shine.", look.glow, [0.25, 0.45, 0.8]) {
        look.glow = value;
    }
    if let Some(value) = strength(ui, "Light in the air", "Shafts past the houses when you look toward the sun, and a glow around lamps.", look.beams, [0.5, 1.0, 1.5]) {
        look.beams = value;
    }
    if let Some(value) = strength(ui, "Materials", "Stone is rough, metal and leather shine, and walls have real bumps.", look.surface, [0.6, 1.0, 1.5]) {
        look.surface = value;
    }
    if let Some(value) = strength(ui, "Film look", "Deep shadows, soft highlights and true materials, like through a camera. Off: DCUO's own comic colors.", look.film, [0.4, 0.7, 1.0]) {
        look.film = value;
    }
    if let Some(level) = four(ui, "Shadows", if set.no_engine { "Off: the game closed on them." } else { "Finer than DCUO's menu goes." }, ["DCUO", "Fine", "Finer", "Finest"], Some(look.shadows.into())) {
        look.shadows = level as u8;
    }
    ui.add_space(6.0);
    heading(ui, "Sharpness");
    if switch(ui, "Smooth edges", "No stairs along lines.", look.smooth) {
        look.smooth = !look.smooth;
    }
    if switch(ui, "Sharper textures", "The ground and walls stay sharp far away and from the side.", look.textures) {
        look.textures = !look.textures;
    }
    if let Some(value) = strength(ui, "Sharpness", "Brings out fine detail.", look.sharp, [0.35, 0.6, 0.95]) {
        look.sharp = value;
    }
    ui.add_space(6.0);
    heading(ui, "Weather");
    if let Some(said) = crate::clock::said() {
        let hint = if said.host { "You are the host: what you pick, everybody gets." } else { "Only the host can change it, for everybody." };
        if let Some(kind) = four(ui, "Weather for Everybody", hint, ["By Itself", "Clear", "Rain", "Storm"], Some(said.weather.into())).filter(|_| said.host) {
            crate::social::tell(json!({"do": "weather", "kind": kind}));
        }
    }
    if switch(ui, "Show weather", "Off: no rain comes by itself. Rain or a storm that the host makes is for everybody.", look.weather != 0) {
        look.weather = u8::from(look.weather == 0);
    }
    if switch(ui, "Day and night", "The light follows the server's clock. Off: always evening in Metropolis and night in Gotham.", look.time != crate::clock::DCUOS) {
        look.time = if look.time == crate::clock::DCUOS { crate::clock::CYCLE } else { crate::clock::DCUOS };
    }
    if let Some(said) = crate::clock::said() {
        for (city, name) in ["Time in Metropolis", "Time in Gotham"].into_iter().enumerate() {
            let hour = crate::clock::hour_in(city);
            let hint = format!("{:02}:{:02}. {}", hour as u32, (hour.fract() * 60.) as u32, if said.host { "You are the host: set it for everybody." } else { "Only the host can change it." });
            // The one it is nearest to is lit.
            const HOURS: [f32; 4] = [7.5, 13., 19.3, 23.5];
            let near = (0..4).filter(|n| (hour - HOURS[*n]).abs() < 1.2).min_by(|a, b| (hour - HOURS[*a]).abs().total_cmp(&(hour - HOURS[*b]).abs()));
            if let Some(n) = four(ui, name, &hint, ["Morning", "Noon", "Evening", "Night"], near).filter(|_| said.host) {
                crate::social::tell(json!({"do": "time", "city": city, "hour": HOURS[n]}));
            }
        }
        if said.host {
            let still = said.cities.iter().all(|city| city.1);
            if switch(ui, "Time goes on", "Off: it stands still in both cities, for as long as a scene takes.", !still) {
                (0..2).for_each(|city| crate::social::tell(json!({"do": "time", "city": city, "stands": !still})));
            }
        }
    }
    if let Some(value) = strength(ui, "Reflections", "Streets and floors mirror what is around them.", look.reflect, [0.5, 1.0, 1.5]) {
        look.reflect = value;
    }
    if let Some(value) = strength(ui, "Sound", "Rain, thunder, and the wind when you are fast.", look.sound, [0.3, 0.6, 1.0]) {
        look.sound = value;
    }
    ui.add_space(6.0);
    heading(ui, "Speed");
    if let Some(value) = strength(ui, "Speed effects", "Streaks, shake and a wider look when you are fast.", look.rush, [0.5, 1.0, 1.5]) {
        look.rush = value;
    }
    if let Some(value) = strength(ui, "Motion blur", "The world smears a little as you walk and look around. While you fly, run or skim only the speed effects do that.", look.blur, [0.5, 1.0, 1.8]) {
        look.blur = value;
    }
    ui.add_space(6.0);
    heading(ui, "Colour");
    if let Some(value) = strength(ui, "Colours", "Pale ones get stronger.", look.colour, [0.18, 0.32, 0.6]) {
        look.colour = value;
    }
    if let Some(value) = strength(ui, "Contrast", "Darker darks and brighter lights.", look.contrast, [0.1, 0.2, 0.4]) {
        look.contrast = value;
    }
    ui.add_space(6.0);
    heading(ui, "Display");
    if switch(ui, "New health bar and map", "Off: DCUO's own ones.", set.hud) {
        graphics::change(|set| set.hud = !set.hud);
    }
    ui.add_space(6.0);
    heading(ui, "For screenshots");
    if switch(ui, "Soft background", "What is far away gets blurry, like in a photo.", look.soft) {
        look.soft = !look.soft;
    }
    if let Some(value) = strength(ui, "Dark corners", "Like in a film.", look.edges, [0.2, 0.35, 0.6]) {
        look.edges = value;
    }
    if let Some(value) = strength(ui, "Comic lines", "Drawn outlines, like on the page.", look.ink, [0.4, 0.7, 1.0]) {
        look.ink = value;
    }
    if on || look != set.look {
        graphics::change(|set| {
            if on {
                set.on = !set.on;
            }
            if look != set.look {
                // Whoever picks something wants to see it, also after it was switched off for a crash.
                (set.look, set.picked, set.no_effects, set.no_engine, set.on) = (look, true, false, false, true);
                set.news.clear();
            }
        });
    }
}

impl Menu {
    unsafe fn frame(&mut self, device: &IDirect3DDevice9) {
        self.ask_pace();
        let pad = pad::read().map(|s| s.Gamepad);
        let both = XINPUT_GAMEPAD_LEFT_THUMB | XINPUT_GAMEPAD_RIGHT_THUMB;
        let sticks = pad.is_some_and(|g| g.wButtons & both == both);
        if sticks && !self.sticks {
            toggle();
        }
        self.sticks = sticks;
        let now = pad.as_ref().map(buttons).unwrap_or_default();
        let open = OPEN.load(Relaxed);
        if open && !self.was_open {
            (self.level, self.asked) = (0, None);
            self.pad.ignore(now);
            free_cursor();
            if let Ok(mut waiting) = WAITING.lock() {
                (waiting.events, waiting.moved) = (Vec::new(), (0, 0));
            }
            // The arrow begins where the system's pointer is.
            self.arrow = Arrow::default();
        }
        self.was_open = open;
        if self.screen.is_none_or(|t| t.elapsed() > Duration::from_millis(if crate::ways::body().is_none() && !crate::doom::choosing() { 40 } else { 500 })) {
            self.screen = Some(Instant::now());
            self.link.send(json!({"do": "screen"}));
        }
        if crate::doom::choosing() || crate::roster::shows() {
            let Ok((_, size, _)) = crate::graphics::picture(device) else { return };
            let (scale, goes) = ((size.1 as f32 / 860.0).max(0.4), self.roster.goes(&self.link, size));
            let screen = vec2(size.0 as f32, size.1 as f32) / scale;
            if goes {
                let events = self.pointer(scale, screen);
                let keys: Vec<Key> = events.iter().filter_map(|event| if let Event::Key { key, pressed: true, .. } = event { Some(*key) } else { None }).collect();
                let clicked = events.iter().any(|event| matches!(event, Event::PointerButton { pressed: true, .. }));
                let turned: f32 = events.iter().map(|event| if let Event::MouseWheel { delta, .. } = event { delta.y } else { 0. }).sum();
                let typed = TYPED.lock().map(|mut typed| std::mem::take(&mut *typed)).unwrap_or_default();
                let (mouse, mut roster) = (self.mouse, std::mem::take(&mut self.roster));
                roster.steers(&self.link, pad.map(|pad| (pad.wButtons, pad.sThumbRX as f32 / 32768.0)), &keys, &typed, mouse, (clicked, turned), screen);
                let controller = pad::in_hand().is_some();
                roster.stage(device);
                let arrow = [mouse, mouse + vec2(0.0, 25.0), mouse + vec2(6.5, 19.0), mouse + vec2(17.5, 17.5)];
                self.over(device, scale, screen, |ui| {
                    roster.draw(ui, controller);
                    if !controller {
                        ui.painter().add(Shape::convex_polygon(vec![arrow[0], arrow[1], arrow[2]], Color32::WHITE, Stroke::NONE));
                        ui.painter().add(Shape::convex_polygon(vec![arrow[0], arrow[2], arrow[3]], Color32::WHITE, Stroke::NONE));
                        ui.painter().add(Shape::closed_line(arrow.to_vec(), Stroke::new(1.6, Color32::from_rgb(160, 24, 20))));
                    }
                });
                self.roster = roster;
                return;
            }
            if self.roster.is_away() {
                self.over(device, scale, screen, |ui| {
                    ui.painter().text(pos2(screen.x / 2.0, 26.0), Align2::CENTER_CENTER, "F8  BACK TO YOUR HEROES", look::tall(26.0), look::TEXT);
                });
                return;
            }
        }
        let hero = crate::ways::body().map(|body| crate::inside::read::<[f32; 3]>(body, crate::inside::PLACE));
        if hero.is_some() && crate::force::runs_on() {
            self.speedo.stays();
        } else {
            self.speedo.update(hero.filter(|_| !crate::doom::choosing()), self.start.elapsed().as_secs_f64());
        }
        let told = if open { None } else { crate::things::near().or(crate::water::near().then_some(crate::things::Near::Water)) };
        let life = if open { None } else { crate::life::now().filter(crate::life::shows) };
        let crew = if open { Vec::new() } else { crate::peers::crew() };
        // Also while this menu is open DCUO's own display is ours: nothing jumps when it opens.
        // In the Wardrobe there is nothing of it at all.
        if crate::hud::photo(device) && !open {
            return;
        }
        let me = crate::hud::me();
        let there = if me.is_some() { crate::hud::ready(device, &mut self.painter) } else { Default::default() };
        let (offers, hints) = (crate::force::offers(), crate::force::hints());
        let foot = crate::force::on_foot();
        let (charges, boosts) = (crate::launch::hints(), crate::force::hints_up());
        let holds = crate::ram::holds();
        // One at a time, the most urgent first; none while the wheel, the phone or a ride has the picture.
        let wants = if crate::wheel::is_busy() || crate::phone::is_open() || crate::carried::goes_on() {
            None
        } else if holds {
            Some((Kind::Throws, key_name(crate::ram::THROWS)))
        } else if offers {
            Some((Kind::Enters, key_name(crate::force::ENTERS)))
        } else if foot {
            Some((Kind::OnFoot, "F".to_owned()))
        } else if hints {
            Some((Kind::Breaks, key_name(crate::force::BREAKS)))
        } else if boosts {
            Some((Kind::Boosts, key_name(crate::force::BREAKS)))
        } else if charges {
            Some((Kind::Launches, "SPACE".to_owned()))
        } else {
            None
        };
        if !open && wants.is_none() && !self.shouts.goes() && !crate::duel::shows() && !self.speedo.shows() && told.is_none() && life.is_none() && crew.is_empty() && there == crate::hud::There::default() && me.is_none() && crate::waypoint::on(&crate::weather::map()).is_none() {
            return;
        }
        let Ok((_, size, _)) = crate::graphics::picture(device) else { return };
        if size.1 == 0 {
            return;
        }
        let scale = (size.1 as f32 / 860.0).max(0.8);
        let screen = vec2(size.0 as f32, size.1 as f32) / scale;
        let hero = crate::ways::body().map(|body| crate::inside::read::<[f32; 3]>(body, crate::inside::PLACE));
        let camera = graphics::seen_from();
        let map = crate::weather::map();
        if there[1] && self.ground.is_none_or(|asked| asked.elapsed() > Duration::from_millis(700)) && hero.is_some_and(|hero| crate::hud::wants_ground(&map, hero)) {
            self.ground = Some(Instant::now());
            self.link.send(json!({"do": "ground"}));
        }
        let looks = crate::ways::body().map(|body| crate::inside::read::<i32>(body, crate::inside::YAW) as f32 / 32768. * std::f32::consts::PI);
        let mut display = std::mem::take(&mut self.display);
        let draws = |ui: &mut Ui, display: &mut crate::hud::Display| {
            if let Some(me) = &me {
                let all = crate::peers::crew();
                let life = crate::life::now();
                display.draw(ui, there, me, &crate::hud::Around { crew: &all, life: life.as_ref(), hero, looks, camera: &camera, map: &map });
            }
        };
        if !open {
            let mut speedo = std::mem::take(&mut self.speedo);
            let mut shouts = std::mem::take(&mut self.shouts);
            let (mph, seconds) = (crate::speedo::current_mph(), self.start.elapsed().as_secs_f64());
            self.over(device, scale, screen, |ui| {
                crate::hud::begin(ui);
                draws(ui, &mut display);
                speedo.paint(ui.ctx());
                if there[0] {
                    crate::jobs::draw(ui, &camera, hero);
                }
                if let Some(life) = &life {
                    crate::life::draw(ui, life, hero, &camera);
                }
                crate::duel::draw(ui, &camera, seconds);
                crate::crew::draw(ui, &crew, hero, &camera, !there[1]);
                crate::waypoint::draw(ui, &map, &crew, hero, &camera, !there[1]);
                let button = match pad::in_hand() { None => "E", Some(crate::prompts::Kind::Xbox) => "B", Some(_) => "O" };
                if let Some(hint) = crate::scene::hint(pad::in_hand().is_some()) {
                    crate::badges::line(ui, "EDIT", &hint, 0.80, seconds);
                } else if crate::view::is_free() && !crate::scene::rides() {
                    crate::badges::line(ui, "FREE CAM", if pad::in_hand().is_some() { "Left Stick  Fly     Right Stick  Turn" } else { "W A S D  Fly     Mouse  Turn     Shift  Faster     X  Leave" }, 0.80, seconds);
                } else if let Some(does) = crate::scene::offers() {
                    crate::badges::draw(ui, button, &does, 0.68, seconds);
                } else if let Some(near) = told {
                    prompt(ui, near, seconds);
                }
                shouts.draw(ui, wants.clone(), mph, seconds);
                signs(ui, &camera, seconds);
                if let Some(reach) = crate::hook::aims() {
                    // Where a grappling hook would go.
                    crate::badges::aim(ui.painter(), ui.ctx().content_rect().center(), reach, seconds);
                }
                crate::social::draw(ui, &camera, hero, told.is_none() && !crate::scene::rides());
                crate::phone::draw(ui);
                crate::wheel::draw(ui);
            });
            self.display = display;
            self.speedo = speedo;
            self.shouts = shouts;
            return;
        }
        let mut events = self.pointer(scale, screen);
        let pressed = self.pad.step(now, Instant::now(), &mut events);
        let dresses = DRESSES.load(Relaxed);
        // With nothing picked yet, the first direction picks the first button. In the Wardrobe the directions try things on.
        if !dresses && self.ctx.memory(|m| m.focused()).is_none() {
            for event in &mut events {
                if let Event::Key { key, .. } = event {
                    if matches!(key, Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight) {
                        *key = Key::Tab;
                    }
                }
            }
        }
        if pressed.back {
            return toggle();
        }
        let typed = TYPED.lock().map(|mut typed| std::mem::take(&mut *typed)).unwrap_or_default();
        if dresses {
            self.letters = typed;
            if pressed.next || pressed.previous {
                self.wardrobe.turns_page(pressed.next);
            }
        } else if matches!(self.tab, PLAY_AS | SPAWN | MOVES | MATERIAL) {
            for letter in typed.chars() {
                if letter == BACK {
                    self.search.pop();
                } else if self.search.len() < 30 {
                    self.search.push(letter);
                }
            }
        }
        if !dresses {
            self.tab = (self.tab + TABS.len() + pressed.next as usize - pressed.previous as usize) % TABS.len();
        }
        if self.asked.is_none_or(|t| t.elapsed() > ASK) {
            self.asked = Some(Instant::now());
            self.link.send(if dresses { json!({"do": "state", "look": true}) } else { json!({"do": "state"}) });
        }

        let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)), time: Some(self.start.elapsed().as_secs_f64()), events, focused: true, ..Default::default() };
        input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let ctx = self.ctx.clone();
        let out = ctx.run_ui(input, |ui| {
            if dresses {
                self.dress(ui);
            } else {
                draws(ui, &mut display);
                self.show(ui);
            }
        });
        self.dressed = dresses;
        self.display = display;
        let shapes = ctx.tessellate(out.shapes, out.pixels_per_point);
        if self.painter.textures(device, &out.textures_delta).is_ok() {
            let _ = self.painter.paint(device, &shapes, out.pixels_per_point);
        }
        self.painter.free(&out.textures_delta);
    }

    /// Draws something over the game while the menu is closed. Nothing on it can be clicked.
    unsafe fn over(&mut self, device: &IDirect3DDevice9, scale: f32, screen: egui::Vec2, what: impl FnMut(&mut Ui)) {
        let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)), time: Some(self.start.elapsed().as_secs_f64()), focused: false, ..Default::default() };
        input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let ctx = self.ctx.clone();
        let out = ctx.run_ui(input, what);
        let shapes = ctx.tessellate(out.shapes, out.pixels_per_point);
        if self.painter.textures(device, &out.textures_delta).is_ok() {
            let _ = self.painter.paint(device, &shapes, out.pixels_per_point);
        }
        self.painter.free(&out.textures_delta);
    }

    /// Where the pointer is and whether it clicks. Follows the system's pointer, or the movement if the game holds that still.
    unsafe fn pointer(&mut self, scale: f32, screen: egui::Vec2) -> Vec<Event> {
        let (mut events, moved) = match WAITING.lock() {
            Ok(mut w) => (std::mem::take(&mut w.events), std::mem::take(&mut w.moved)),
            Err(_) => Default::default(),
        };
        let window = WINDOW.load(Relaxed) as *mut core::ffi::c_void;
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        ScreenToClient(window, &mut at);
        let place = self.arrow.step((at.x, at.y), moved, self.start.elapsed(), screen * scale);
        crate::snap::arrow((at.x, at.y), moved, place);
        self.mouse = place / scale;
        events.push(Event::PointerMoved(self.mouse));
        let clicked = GetForegroundWindow() == window && GetAsyncKeyState(VK_LBUTTON as i32) < 0;
        if clicked != self.clicked {
            self.clicked = clicked;
            events.push(Event::PointerButton { pos: self.mouse, button: PointerButton::Primary, pressed: clicked, modifiers: Modifiers::NONE });
        }
        events
    }

    /// Sends a command. Ones that open a map also close the menu.
    fn run(&mut self, command: Value, close: bool) {
        self.link.send(command);
        self.asked = Some(Instant::now());
        if close {
            // Out of the Speed Force the dome stays until the other map is there.
            crate::force::travels();
            toggle();
        }
    }

    fn show(&mut self, ui: &mut Ui) {
        self.speedo.paint(ui.ctx());
        let all = ui.max_rect();
        if crate::force::is_inside() {
            let size = vec2(430.0, 560.0);
            let place = Rect::from_min_size(pos2(all.left() + 40.0, (all.center().y - size.y / 2.0).max(10.0)), size);
            let room = window(ui.painter(), place, "The Speed Force");
            ui.scope_builder(UiBuilder::new().max_rect(room), |ui| self.places(ui));
            return self.pointer_on_top(ui);
        }
        let place = Rect::from_min_size(pos2(all.left() + 40.0, (all.center().y - SIZE.y / 2.0).max(10.0)), SIZE);
        let room = window(ui.painter(), place, "Developer Menu");
        ui.scope_builder(UiBuilder::new().max_rect(room), |ui| self.inside(ui));
        self.pointer_on_top(ui);
    }

    /// The Wardrobe, over the whole picture.
    fn dress(&mut self, ui: &mut Ui) {
        let (state, closet, look, materials) = self.link.shared.lock().map(|shared| (shared.state.clone().filter(|_| shared.connected), shared.closet.clone(), shared.look.clone(), shared.materials.clone())).unwrap_or_default();
        // What fits is another build's and another weapon's now and then: it is asked for each time it opens.
        if !self.dressed {
            self.wardrobe.opens();
            self.wanted_closet = None;
            if let Ok(mut shared) = self.link.shared.lock() {
                (shared.closet, shared.look) = (None, None);
            }
        }
        let closet = closet.filter(|_| self.dressed);
        if closet.is_none() && self.wanted_closet.is_none_or(|asked| asked.elapsed() > Duration::from_secs(4)) {
            self.wanted_closet = Some(Instant::now());
            self.link.send(json!({"do": "wardrobe"}));
            if materials.is_none() {
                self.link.send(json!({"do": "materials"}));
            }
        }
        let state = state.unwrap_or_default();
        let shut = look.as_ref().is_some_and(|look| !look.open);
        let error = if shut { Some("This hero's wardrobe is not open.") } else { state["error"].as_str() };
        let letters = std::mem::take(&mut self.letters);
        let knows = crate::wardrobe::Knows { closet: closet.as_ref(), look: look.as_ref(), materials: materials.as_ref().map(|all| all.as_slice()), made_of: &state["made_of"], body: &state["body"], guised: !state["playing_as"].is_null(), hero: state["name"].as_str().unwrap_or(""), error, typed: &letters, pad: pad::in_hand().is_some() };
        for wants in self.wardrobe.show(ui, knows) {
            match wants {
                crate::wardrobe::Wants::Tells(command) => {
                    self.run(command, false);
                }
                crate::wardrobe::Wants::Turns(by) => crate::camera::turns(by, 1.),
                crate::wardrobe::Wants::Zooms(far) => crate::camera::turns(0., far),
                crate::wardrobe::Wants::Closes => toggle(),
            }
        }
        self.pointer_on_top(ui);
    }

    /// The game hides the system's pointer, so the menu brings its own.
    fn pointer_on_top(&self, ui: &Ui) {
        let p = self.mouse;
        let arrow = [p, p + vec2(0.0, 17.0), p + vec2(4.5, 13.0), p + vec2(12.0, 12.0)];
        let top = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("pointer")));
        top.add(Shape::convex_polygon(vec![arrow[0], arrow[1], arrow[2]], Color32::WHITE, Stroke::NONE));
        top.add(Shape::convex_polygon(vec![arrow[0], arrow[2], arrow[3]], Color32::WHITE, Stroke::NONE));
        top.add(Shape::closed_line(arrow.to_vec(), Stroke::new(1.2, VOID)));
    }

    /// Where the hero can go from inside the Speed Force: the places everybody knows, the player's own spots, and every other map.
    fn places(&mut self, ui: &mut Ui) {
        let (state, connected) = self.link.shared.lock().map(|s| (s.state.clone(), s.connected)).unwrap_or_default();
        let Some(state) = state.filter(|_| connected) else {
            ui.label("Waiting for the server...");
            return;
        };
        let bottom = ui.max_rect().bottom();
        ui.label("Where do you want to run to?");
        ui.add_space(4.0);
        let height = bottom - ui.cursor().top() - 58.0;
        let before = self.region;
        let mut going = None;
        ScrollArea::vertical().id_salt("speed-force").max_height(height).auto_shrink(false).show(ui, |ui| {
            // One group of the other maps at a time.
            if self.region.is_none() {
                for pair in crate::force::PLACES.chunks(2) {
                    ui.horizontal(|ui| {
                        let half = (ui.available_width() - 8.0) / 2.0;
                        for (name, how, place) in pair {
                            if small_button(ui, name, half, true, FORCE) {
                                going = Some(if *how == "warp" { json!({"do": "warp", "place": place}) } else { json!({"do": "map", "map": place}) });
                            }
                        }
                    });
                }
                let spots: Vec<&str> = state["spots"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                if !spots.is_empty() {
                    ui.add_space(8.0);
                    heading(ui, "Your spots");
                }
                for spot in spots {
                    if small_button(ui, spot, ui.available_width(), true, TEAL) {
                        going = Some(json!({"do": "goto", "spot": spot}));
                    }
                }
            }
            self.maps(ui);
        });
        if self.region != before {
            self.ctx.memory_mut(|memory| memory.stop_text_input());
        }
        if let Some(command) = going {
            self.run(command, true);
        }
        ui.add_space(6.0);
        // `run` closed it if the hero is on its way.
        if OPEN.load(Relaxed) && small_button(ui, "Back to Where I Was", ui.available_width(), true, DANGER) {
            toggle();
        }
        ui.painter().text(pos2(ui.max_rect().left(), bottom - 8.0), Align2::LEFT_CENTER, "Esc leaves the Speed Force.", egui::FontId::proportional(12.0), MUTED);
    }

    fn inside(&mut self, ui: &mut Ui) {
        let (state, connected) = self.link.shared.lock().map(|s| (s.state.clone(), s.connected)).unwrap_or_default();
        ui.horizontal(|ui| {
            // Each as wide as its name needs.
            ui.spacing_mut().item_spacing.x = 2.0;
            let room = (ui.available_width() - 2.0 * (TABS.len() - 1) as f32 - 18.0 * TABS.len() as f32) / TABS.iter().map(|name| name.len()).sum::<usize>() as f32;
            for (i, name) in TABS.iter().enumerate() {
                if tab_of(ui, name, self.tab == i, None, 18.0 + room * name.len() as f32) {
                    self.search.clear();
                    self.tab = i;
                }
            }
        });
        ui.add_space(6.0);
        let bottom = ui.max_rect().bottom();
        // The picture has nothing to do with the server.
        match &state {
            _ if self.tab == GRAPHICS => {
                let height = bottom - ui.cursor().top() - 20.0;
                ScrollArea::vertical().id_salt(self.tab).max_height(height).auto_shrink(false).show(ui, graphics_page);
            }
            _ if self.tab == COLOURS => {
                let height = bottom - ui.cursor().top() - 20.0;
                ScrollArea::vertical().id_salt(self.tab).max_height(height).auto_shrink(false).show(ui, crate::tint::page);
            }
            Some(state) if connected => {
                // The server keeps the character as it was before the first change here, so there is always a way back.
                if state["testing"].as_bool().unwrap_or(false) {
                    ui.horizontal(|ui| {
                        let width = ui.available_width() - 150.0;
                        ui.allocate_ui(vec2(width, 30.0), |ui| ui.label(egui::RichText::new("You changed this character. Your real one is saved.").size(12.5).color(AMBER)));
                        if small_button(ui, "Back to Normal", ui.available_width(), true, PICKED) {
                            self.level = 0;
                            self.run(json!({"do": "normal"}), true);
                        }
                    });
                    ui.add_space(4.0);
                }
                let height = bottom - ui.cursor().top() - 44.0;
                if matches!(self.tab, RP | PLAY_AS | SPAWN | BUILD | CUSTOM | MOVES | MATERIAL | CREW) {
                    let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
                    ui.scope_builder(UiBuilder::new().max_rect(room), |ui| match self.tab {
                        RP => self.role(ui, state),
                        BUILD => self.builds(ui),
                        CREW => self.crew(ui, state),
                        MOVES => self.moves(ui, state),
                        CUSTOM => self.custom(ui, state),
                        MATERIAL => self.materials(ui, state),
                        _ => self.play_as(ui, state),
                    });
                } else { ScrollArea::vertical().id_salt(self.tab).max_height(height).auto_shrink(false).show(ui, |ui| match self.tab {
                    0 => self.go_to(ui, state),
                    HERO => self.character(ui, state),
                    _ => self.mission(ui, state),
                }); }
                if let Some(error) = state["error"].as_str() {
                    ui.painter().text(pos2(ui.max_rect().left(), bottom - 26.0), Align2::LEFT_CENTER, format!("Didn't work: {error}"), egui::FontId::proportional(12.5), AMBER);
                }
            }
            _ => {
                ui.label("Waiting for the server. The menu works once your character is in the world.");
            }
        }
        let hint = match crate::pad::kind() {
            Some(crate::prompts::Kind::Ps4 | crate::prompts::Kind::Ps5) => "F9 or L3 + R3 closes this. L1 / R1 switches tabs.",
            _ => "F9 or both sticks pressed closes this. LB / RB switches tabs.",
        };
        ui.painter().text(pos2(ui.max_rect().left(), bottom - 8.0), Align2::LEFT_CENTER, hint, egui::FontId::proportional(12.0), MUTED);
    }

    /// The rest of the game's maps, by group. None of them has people, and nobody has tried them all.
    fn maps(&mut self, ui: &mut Ui) {
        let Some(all) = self.link.shared.lock().ok().and_then(|shared| shared.maps.clone()) else {
            if self.wanted_maps.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
                self.wanted_maps = Some(Instant::now());
                self.link.send(json!({"do": "maps"}));
            }
            return;
        };
        ui.add_space(8.0);
        heading(ui, "More maps");
        let (mut open, mut going) = (self.region, None);
        match self.region.and_then(|region| all.get(region)) {
            Some((title, maps)) => {
                if small_button(ui, &format!("Back to all groups    ({title})"), ui.available_width(), true, PICKED) {
                    open = None;
                }
                for pair in maps.chunks(2) {
                    ui.horizontal(|ui| {
                        let half = (ui.available_width() - 8.0) / 2.0;
                        for (map, name) in pair {
                            if small_button(ui, name, half, true, TEAL) {
                                going = Some(map.clone());
                            }
                        }
                    });
                }
            }
            None => {
                ui.label(egui::RichText::new("Empty maps, and not all of them may work. If one breaks, start DCUO again: you'll be in Metropolis.").size(12.5).color(MUTED));
                for (index, (title, maps)) in all.iter().enumerate() {
                    if small_button(ui, &format!("{title}  ({})", maps.len()), ui.available_width(), true, TEAL) {
                        open = Some(index);
                    }
                }
            }
        }
        self.region = open;
        if let Some(map) = going {
            self.run(json!({"do": "map", "map": map}), true);
        }
    }

    /// The city with everybody on it.
    fn crew(&mut self, ui: &mut Ui, state: &Value) {
        let city = self.link.shared.lock().ok().and_then(|shared| shared.city.clone());
        // What it looks like stays; the villains come and go.
        if self.wanted_city.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.wanted_city = Some(Instant::now());
            self.link.send(json!({"do": "city"}));
        }
        let (crew, body) = (crate::peers::crew(), crate::ways::body());
        let hero = body.map(|body| unsafe { crate::inside::read::<[f32; 3]>(body, crate::inside::PLACE) });
        let looks = state["facing"].as_array().and_then(|way| Some((way.get(1)?.as_f64()? as f32).atan2(way.first()?.as_f64()? as f32)));
        if let Some(city) = city.filter(|city| Some(city.map.as_str()) == state["map"].as_str()) {
            if self.city.as_ref().is_none_or(|had| had.0 != city.map) {
                self.city = Some((city.map.clone(), crate::crew::texture(ui.ctx(), &city)));
            }
            let high = (ui.available_height() - 134.0 - 34.0 * crew.len().max(1) as f32).max(150.0);
            crate::crew::page(ui, high, &city, self.city.as_ref().and_then(|had| had.1.as_ref()), &crew, hero, looks, self.near);
            crate::waypoint::moves(&city.map, &city.bosses, &crew);
            crate::crew::ways(ui, &city, &crew, hero);
            let way = crate::waypoint::on(&city.map);
            ui.horizontal(|ui| {
                let half = (ui.available_width() - 8.0) / 2.0;
                if small_button(ui, if self.near { "Show the Whole City" } else { "Show What's Around Me" }, half, true, PICKED) {
                    self.near = !self.near;
                }
                let label = way.as_ref().map_or("Click the map or a place above".to_owned(), |way| format!("Clear the Waypoint: {}", way.name));
                if small_button(ui, &label, half, way.is_some(), DANGER) {
                    crate::waypoint::clear();
                }
            });
        } else {
            ui.label("The map is on its way.");
        }
        heading(ui, "Your crew");
        if let Some(who) = crate::crew::list(ui, &crew, hero) {
            self.run(json!({"do": "meet", "who": who}), true);
        }
    }

    fn go_to(&mut self, ui: &mut Ui, state: &Value) {
        heading(ui, "Zones");
        for place in state["places"].as_array().into_iter().flatten() {
            if let (Some(key), Some(title)) = (place[0].as_str(), place[1].as_str()) {
                if small_button(ui, title, ui.available_width(), true, TEAL) {
                    self.run(json!({"do": "warp", "place": key}), true);
                }
            }
        }
        ui.add_space(8.0);
        heading(ui, "Your spots");
        let spots: Vec<&str> = state["spots"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        for spot in &spots {
            ui.horizontal(|ui| {
                let width = ui.available_width() - 88.0;
                if small_button(ui, spot, width, true, TEAL) {
                    self.run(json!({"do": "goto", "spot": spot}), true);
                }
                if small_button(ui, "Remove", 80.0, true, DANGER) {
                    self.run(json!({"do": "forget", "spot": spot}), false);
                }
            });
        }
        if small_button(ui, "Save Where I'm Standing", ui.available_width(), true, PICKED) {
            let map = state["map_title"].as_str().unwrap_or("Spot");
            let name = (1..).map(|n| format!("{map} {n}")).find(|n| !spots.contains(&n.as_str())).unwrap_or_default();
            self.run(json!({"do": "save", "spot": name}), false);
        }
        if let Some([x, y, z]) = state["at"].as_array().map(Vec::as_slice) {
            ui.add_space(6.0);
            if small_button(ui, "Reload This Map", ui.available_width(), true, TEAL) {
                self.run(json!({"do": "reload"}), true);
            }
            ui.label(egui::RichText::new(format!("{}   {x}, {y}, {z}", state["map"].as_str().unwrap_or(""))).size(11.5).color(MUTED));
        }
        self.maps(ui);
    }

    fn character(&mut self, ui: &mut Ui, state: &Value) {
        let level = state["level"].as_i64().unwrap_or(1);
        heading(ui, &format!("{}, level {level} {}", state["name"].as_str().unwrap_or(""), state["power_name"].as_str().unwrap_or("")));
        ui.label(format!("Health {} / {}     Power {} / {}", state["health"][0], state["health"][1], state["power"][0], state["power"][1]));
        ui.add_space(4.0);
        for (key, name, note) in [("god", "God Mode", "Your health stays full."), ("power", "Endless Power", "Your power bar stays full."),
                                  ("cooldowns", "No Cooldowns", "Every ability is ready again right away.")] {
            let on = state["on"][key].as_bool().unwrap_or(false);
            if switch(ui, name, note, on) {
                self.run(json!({"do": key, "on": !on}), false);
            }
        }
        if small_button(ui, "Refill Health and Power", ui.available_width(), true, TEAL) {
            self.run(json!({"do": "heal"}), false);
        }
        if small_button(ui, "Open the Wardrobe: suits, clothes, colors, outfits", ui.available_width(), true, PICKED) {
            wardrobe();
        }
        ui.add_space(8.0);
        heading(ui, "Level");
        let wanted = if self.level == 0 { level } else { self.level };
        ui.horizontal(|ui| {
            for (label, step) in [("-5", -5), ("-1", -1), ("+1", 1), ("+5", 5)] {
                if small_button(ui, label, 48.0, true, TEAL) {
                    self.level = (wanted + step).clamp(1, 30);
                }
            }
            if small_button(ui, &format!("Set to {wanted}"), ui.available_width(), wanted != level, PICKED) {
                self.run(json!({"do": "level", "to": wanted}), false);
                self.level = 0;
            }
        });
        // Two in a line; the one in use is lit. A power nobody has built yet says so.
        for (title, command, all, now) in [("Weapon", "weapon", "weapons", "weapon"), ("Power", "hero-power", "powers", "hero_power"), ("Movement", "movement", "movements", "movement")] {
            ui.add_space(8.0);
            heading(ui, title);
            let all: Vec<&Value> = state[all].as_array().into_iter().flatten().collect();
            for pair in all.chunks(2) {
                ui.horizontal(|ui| {
                    let half = (ui.available_width() - 8.0) / 2.0;
                    for one in pair {
                        let (id, name) = (one[0].as_u64().unwrap_or(0), one[1].as_str().unwrap_or(""));
                        let built = one[2].as_bool().unwrap_or(true);
                        let label = if built { name.to_owned() } else { format!("{name} (not built yet)") };
                        if small_button(ui, &label, half, built, if state[now].as_u64() == Some(id) { PICKED } else { TEAL }) && state[now].as_u64() != Some(id) {
                            self.run(json!({"do": command, "id": id}), false);
                        }
                    }
                });
            }
        }
        self.styles(ui, state);
    }

    /// Asks how fast the hero is, ten times a second as long as the server answers, and now and then when it doesn't.
    fn ask_pace(&mut self) {
        while let Some(what) = crate::charge::event() {
            self.link.send(json!({"do": what}));
        }
        while let Some(what) = crate::things::event() {
            self.link.send(if matches!(what, "role-stop" | "arrest") { json!({"do": what}) } else { json!({"do": "role", "name": what}) });
        }
        while let Some(command) = crate::social::event() {
            self.link.send(command);
        }
        while let Some((at, open)) = crate::things::turned() {
            self.link.send(json!({"do": "door", "at": at.map(|part| part / 100.), "open": open}));
        }
        if let Some(command) = crate::unstick::asks() {
            self.link.send(command);
        }
        if let Some((at, speed)) = crate::smash::told_of() {
            self.link.send(json!({"do": "smash", "at": at, "speed": speed}));
        }
        for what in crate::ram::says().into_iter().chain(crate::swing::says()).chain(crate::hook::says()).chain(crate::follow::says()).chain(crate::scene::says()).chain(crate::wrecks::says()) {
            self.link.send(what);
        }
        if let Some(number) = crate::ways::let_go() {
            self.link.send(json!({"do": "move-over", "move": number}));
        }
        if let Some(speed) = crate::ways::crashed() {
            self.link.send(json!({"do": "crash", "speed": speed}));
        }
        if let Some(at) = crate::toss::down() {
            self.link.send(json!({"do": "tossed", "at": at.map(|part| part / 100.)}));
        }
        if crate::ways::walked_off() {
            self.link.send(json!({"do": "role-stop", "walks": true}));
        }
        for what in crate::water::says() {
            self.link.send(what);
        }
        if crate::water::wants() {
            self.link.send(json!({"do": "sea"}));
        }
        if crate::things::wants_seats() {
            self.link.send(json!({"do": "seats"}));
        }
        if crate::ways::landed() {
            self.link.send(json!({"do": "landed"}));
        }
        if let Some(on) = crate::inside::boost() {
            self.link.send(json!({"do": "boost", "on": on}));
        }
        // The colours go with the power the hero has, also while the menu is closed.
        if crate::tint::asks() && self.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(4)) {
            self.asked = Some(Instant::now());
            self.link.send(json!({"do": "state"}));
        }
        let waited = self.paced.map_or(f32::MAX, |asked| asked.elapsed().as_secs_f32());
        let answered = waited >= 0.1 && self.link.shared.lock().is_ok_and(|mut shared| std::mem::take(&mut shared.paced));
        if waited > 4. || answered {
            self.paced = Some(Instant::now());
            // Whether the hero is on its feet, and whether there is a sky over it.
            let on = [crate::ways::body().is_some_and(|body| unsafe { crate::inside::read::<u8>(body, crate::inside::PHYSICS) } == 1), crate::things::has_sky()];
            self.link.send(json!({"do": "pace", "vfx": crate::sprites::files().is_some(), "on": on, "dye": crate::tint::says(), "aura": crate::tint::says_aura(), "flies": crate::duel::flies(), "duel": crate::duel::whom(), "follows": crate::follow::whom(), "scene": crate::scene::knows().0, "edits": crate::scene::knows().1, "fights": crate::ways::body().is_some_and(|body| unsafe { crate::inside::fights(body) })}));
        }
    }

    /// Animations for the way the hero gets around, and for running. One click changes them at once.
    fn styles(&mut self, ui: &mut Ui, state: &Value) {
        let way = state["movements"].as_array().into_iter().flatten().find(|way| way[0] == state["movement"]).and_then(|way| way[1].as_str()).unwrap_or("Flight");
        let now = state["style"].as_str();
        ui.add_space(8.0);
        heading(ui, "Travel speed");
        if way == "Acrobatics" {
            ui.label("Acrobatics keeps DCUO's own speed.");
        } else {
            let steps = [1.0, 2.0, 3.0, 4.5];
            let speed = state["speed"].as_f64().unwrap_or(1.0);
            if let Some(at) = four(ui, way, "How fast you get around.", ["DCUO", "Fast", "Faster", "Insane"], steps.iter().position(|step| (step - speed).abs() < 0.05)) {
                self.run(json!({"do": "speed", "times": steps[at]}), false);
            }
        }
        if way == "Flight" {
            let omni = graphics::set().omni;
            if switch(ui, "Omni flying", "Look ahead and fly any way: sideways, backwards, up and down.", omni) {
                graphics::change(|set| set.omni = !omni);
            }
        }
        ui.add_space(8.0);
        heading(ui, "Movement style");
        ui.label("Borrowed from characters of the game. Pick one, move around, and keep the one you like.");
        if small_button(ui, "The Usual One", ui.available_width(), true, if now.is_none() { PICKED } else { TEAL }) {
            self.run(json!({"do": "style"}), false);
        }
        let all: Vec<(&str, &str)> = state["styles"].as_array().into_iter().flatten().filter_map(|style| Some((style[0].as_str()?, style[1].as_str()?))).collect();
        for (title, sort) in [(way, way), ("On foot", "On foot")] {
            let some: Vec<&str> = all.iter().filter(|style| style.1 == sort).map(|style| style.0).collect();
            if some.is_empty() {
                ui.label(format!("Nobody in the files has a {title} style of their own."));
                continue;
            }
            ui.label(egui::RichText::new(title).size(12.5).color(MUTED));
            for pair in some.chunks(2) {
                ui.horizontal(|ui| {
                    let half = (ui.available_width() - 8.0) / 2.0;
                    for name in pair {
                        if small_button(ui, name, half, true, if now == Some(*name) { PICKED } else { TEAL }) {
                            self.run(json!({"do": "style", "name": name}), false);
                        }
                    }
                });
            }
        }
    }

    /// Ways to stand and walk, and every animation. None: they are on their way.
    fn all_moves(&mut self, ui: &mut Ui) -> Option<Arc<crate::link::Moves>> {
        let all = self.link.shared.lock().ok().and_then(|shared| shared.moves.clone());
        if all.is_none() {
            ui.label("Getting the animations together...");
            if self.wanted_moves.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
                self.wanted_moves = Some(Instant::now());
                self.link.send(json!({"do": "moves"}));
            }
        }
        all
    }

    /// Buttons two in a line. Answers with the one that was clicked.
    fn pairs<'a>(ui: &mut Ui, all: &[&'a str], now: Option<&str>) -> Option<&'a str> {
        let mut picked = None;
        for pair in all.chunks(2) {
            ui.horizontal(|ui| {
                let half = (ui.available_width() - 8.0) / 2.0;
                for name in pair {
                    if small_button(ui, name, half, true, if now == Some(*name) { PICKED } else { TEAL }) {
                        picked = Some(*name);
                    }
                }
            });
        }
        picked
    }

    /// Playing a role: moves for it, the city's crimes, places to go out to, and how the hero carries itself.
    fn role(&mut self, ui: &mut Ui, state: &Value) {
        let Some(all) = self.all_moves(ui) else { return };
        ui.horizontal(|ui| {
            let sixth = (ui.available_width() - 40.0) / 6.0;
            for (act, name) in ["Animations", "City Life", "Bosses", "Go Out", "Moving", "Effects"].into_iter().enumerate() {
                if small_button(ui, name, sixth, true, if self.act == act { PICKED } else { TEAL }) {
                    self.act = act;
                }
            }
        });
        ui.add_space(4.0);
        ScrollArea::vertical().id_salt(("rp", self.act)).auto_shrink(false).show(ui, |ui| match self.act {
            0 => self.act_out(ui, state, &all),
            1 => self.city_life(ui, &state["life"], state["citizens"].as_bool().unwrap_or(true)),
            2 => self.bosses(ui, &state["bosses"], &state["life"]["might"]),
            3 => self.go_out(ui, &state["life"]),
            5 => self.effects(ui, &state["shine"]),
            _ => self.carries_itself(ui, state, &all),
        });
    }

    fn act_out(&mut self, ui: &mut Ui, state: &Value, all: &crate::link::Moves) {
        let on = state["role"].as_u64();
        ui.label(egui::RichText::new("Walk, jump or fight and your hero stops. Poses hold until then.").size(12.5).color(MUTED));
        if small_button(ui, "Stop", ui.available_width(), on.is_some(), DANGER) {
            self.run(json!({"do": "role-stop"}), false);
        }
        let mut place = 0;
        for (title, moves) in &all.roles {
            heading(ui, title);
            let first = place;
            place += moves.len() as u64;
            let names: Vec<&str> = moves.iter().map(|one| one.0.as_str()).collect();
            let now = on.and_then(|on| names.get(on.checked_sub(first)? as usize)).copied();
            if let Some(name) = Self::pairs(ui, &names, now) {
                self.run(json!({"do": "role", "name": name}), false);
            }
            ui.add_space(4.0);
        }
    }

    /// The colour of what the hero shoots, and the aura around it.
    fn effects(&mut self, ui: &mut Ui, shine: &Value) {
        let aura = shine["aura"].as_bool().unwrap_or(false);
        if switch(ui, "Aura", "Energy rises around your hero. Your friends see it too.", aura) {
            self.run(json!({"do": "shine", "aura": !aura}), false);
        }
        ui.add_space(8.0);
        crate::tint::aura_page(ui);
        ui.add_space(8.0);
        heading(ui, "Color of your powers");
        ui.label(egui::RichText::new("For beams, bolts, blasts, breath and shields. DCUO's own effects keep their colors.").size(12.5).color(MUTED));
        let now = shine["colour"].as_u64().unwrap_or(0) as usize;
        let all: Vec<(&str, [f32; 3])> = shine["all"].as_array().into_iter().flatten().filter_map(|one| Some((one[0].as_str()?, std::array::from_fn(|n| one[1][n].as_f64().unwrap_or(0.) as f32)))).collect();
        for (row, three) in all.chunks(3).enumerate() {
            ui.horizontal(|ui| {
                let third = (ui.available_width() - 16.0) / 3.0;
                for (n, (name, colour)) in three.iter().enumerate() {
                    let place = row * 3 + n;
                    if small_button(ui, name, third, true, if place == now { PICKED } else { TEAL }) {
                        self.run(json!({"do": "shine", "colour": place}), false);
                    }
                    if place != 0 {
                        // What it looks like, on the button's left.
                        let at = ui.min_rect().right_top() + vec2(14.0 - third, 0.0);
                        let [r, g, b] = colour.map(|part| (part.sqrt() * 255.0) as u8);
                        ui.painter().circle_filled(pos2(at.x, ui.min_rect().center().y), 6.0, egui::Color32::from_rgb(r, g, b));
                    }
                }
            });
        }
        ui.add_space(8.0);
        heading(ui, "Try them out");
        let names = ["Beam", "Bolt", "Blast", "Breath", "Orb", "Meteor", "Shockwave", "Aura Burst", "Shield"];
        if let Some(which) = Self::pairs(ui, &names, None).and_then(|name| names.iter().position(|one| *one == name)) {
            self.run(json!({"do": "shot", "which": which}), false);
        }
    }

    fn city_life(&mut self, ui: &mut Ui, life: &Value, people: bool) {
        heading(ui, &format!("{}: {} crimes stopped", life["rank"].as_str().unwrap_or("Rookie"), life["solved"].as_i64().unwrap_or(0)));
        ui.label(format!("{} arrests     ${} earned", life["arrests"].as_i64().unwrap_or(0), life["earned"].as_i64().unwrap_or(0)));
        show_might(ui, &life["might"]);
        let on = life["on"].as_bool().unwrap_or(false);
        if switch(ui, "On Patrol", "The police scanner calls out crimes. Follow the red marker.", on) {
            self.run(json!({"do": "patrol", "on": !on}), !on);
        }
        if switch(ui, "People on the Street", "They walk around, and run when a villain fights nearby.", people) {
            self.run(json!({"do": "citizens", "on": !people}), false);
        }
        ui.add_space(8.0);
        heading(ui, "Secret identity");
        let (suit, civilian) = (life["looks"][0].as_bool().unwrap_or(false), life["looks"][1].as_bool().unwrap_or(false));
        let hidden = life["wears"].as_str() == Some("civilian");
        if small_button(ui, if hidden { "Suit Up" } else { "Change into Civilian" }, ui.available_width(), suit && civilian, PICKED) {
            self.run(json!({"do": "look-change"}), true);
        }
        ui.label(egui::RichText::new("Wear your suit and save it. Then dress as a civilian in DCUO's Style menu and save that too.").size(12.5).color(MUTED));
        ui.horizontal(|ui| {
            let half = (ui.available_width() - 8.0) / 2.0;
            for (look, name, has) in [("suit", "Save as Hero Suit", suit), ("civilian", "Save as Civilian", civilian)] {
                if small_button(ui, &if has { format!("{name} (saved)") } else { name.to_owned() }, half, true, TEAL) {
                    self.run(json!({"do": "look-save", "look": look}), false);
                }
            }
        });
        ui.add_space(8.0);
        heading(ui, "Call somebody");
        ui.label(egui::RichText::new("They come along and fight at your side.").size(12.5).color(MUTED));
        let names: Vec<&str> = life["sidekicks"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if let Some(name) = Self::pairs(ui, &names, None) {
            self.run(json!({"do": "sidekick", "name": name}), true);
        }
        if small_button(ui, "Send Them Home", ui.available_width(), true, TEAL) {
            self.run(json!({"do": "sidekick"}), false);
        }
    }

    fn bosses(&mut self, ui: &mut Ui, bosses: &Value, might: &Value) {
        show_might(ui, might);
        let on = bosses["on"].as_bool().unwrap_or(true);
        if switch(ui, "Open-world bosses", "Villains wait all over Metropolis and Gotham.", on) {
            self.run(json!({"do": "bosses", "on": !on}), false);
        }
        let loud = graphics::set().music;
        if let Some(at) = four(ui, "Boss music", "The tracks, the sirens and the city.", ["Off", "Soft", "Usual", "Loud"], [0.0, 0.4, 0.8, 1.0].iter().position(|one: &f32| (one - loud).abs() < 0.02)) {
            graphics::change(|set| set.music = [0.0, 0.4, 0.8, 1.0][at]);
        }
        let loud = graphics::set().powers;
        if let Some(at) = four(ui, "Energy sounds", "The moves of Energy and of Lanterns Light, yours and other players'.", ["Off", "Soft", "Usual", "Loud"], [0.0, 0.4, 0.8, 1.0].iter().position(|one: &f32| (one - loud).abs() < 0.02)) {
            graphics::change(|set| set.powers = [0.0, 0.4, 0.8, 1.0][at]);
        }
        heading(ui, &format!("{} beaten so far", bosses["won"].as_i64().unwrap_or(0)));
        let track = bosses["track"].as_str();
        let mut list: Vec<&Value> = bosses["list"].as_array().into_iter().flatten().collect();
        if list.is_empty() {
            ui.label("There are none here. Go to Metropolis or Gotham City.");
            return;
        }
        ui.label(egui::RichText::new("Pick one and a gold marker shows you the way. Tier I is the easiest. In red: you're not mighty enough for it yet.").size(12.5).color(MUTED));
        list.sort_by_key(|one| (one[5].as_i64(), one[1].as_i64()));
        let level = might["level"].as_i64().unwrap_or(1);
        for one in list {
            let (name, far, times, back) = (one[0].as_str().unwrap_or(""), one[1].as_i64().unwrap_or(0), one[2].as_i64().unwrap_or(0), one[3].as_i64().unwrap_or(0));
            let where_to = if back > 0 { format!("back in {} min", back / 60 + 1) } else { format!("{far} m") };
            let beaten = if times > 0 { format!("   beaten {times}x") } else { String::new() };
            let tracked = track == Some(name);
            if small_button(ui, &format!("{}   {name}   {where_to}{beaten}", one[4].as_str().unwrap_or("")), ui.available_width(), true, if tracked { PICKED } else if one[5].as_i64().unwrap_or(0) > level { DANGER } else { TEAL }) {
                self.run(if tracked { json!({"do": "boss-track"}) } else { json!({"do": "boss-track", "name": name}) }, false);
            }
        }
    }

    fn go_out(&mut self, ui: &mut Ui, life: &Value) {
        ui.label(egui::RichText::new("These places are empty until you ask people in. Chairs and doors work with the button on your screen.").size(12.5).color(MUTED));
        ui.horizontal(|ui| {
            let half = (ui.available_width() - 8.0) / 2.0;
            if small_button(ui, "Bring People Here", half, true, PICKED) {
                self.run(json!({"do": "guests"}), false);
            }
            if small_button(ui, "Send Everybody Away", half, true, TEAL) {
                self.run(json!({"do": "spawn-clear"}), false);
            }
        });
        for group in life["outings"].as_array().into_iter().flatten() {
            ui.add_space(6.0);
            heading(ui, group[0].as_str().unwrap_or(""));
            let places: Vec<(&str, &str)> = group[1].as_array().into_iter().flatten().filter_map(|one| Some((one[0].as_str()?, one[1].as_str()?))).collect();
            let names: Vec<&str> = places.iter().map(|one| one.0).collect();
            if let Some(map) = Self::pairs(ui, &names, None).and_then(|name| places.iter().find(|one| one.0 == name)).map(|one| one.1) {
                self.run(json!({"do": "map", "map": map}), true);
            }
        }
    }

    fn carries_itself(&mut self, ui: &mut Ui, state: &Value, all: &crate::link::Moves) {
        let strolls = crate::ways::STROLLS.load(Relaxed);
        if switch(ui, "Walk, don't run", "Your hero walks at a normal person's pace.", strolls) {
            crate::ways::STROLLS.store(!strolls, Relaxed);
        }
        let walks = graphics::set().walks;
        if switch(ui, "Omni walking", "Look ahead and walk any way: sideways and backwards.", walks) {
            graphics::change(|set| set.walks = !walks);
        }
        ui.add_space(4.0);
        heading(ui, "How you walk");
        let now = state["walk"].as_str();
        ui.horizontal(|ui| {
            let half = (ui.available_width() - 8.0) / 2.0;
            if small_button(ui, "Zenith", half, true, if now.is_none() { PICKED } else { TEAL }) {
                self.run(json!({"do": "stance", "part": "walk"}), false);
            }
            if small_button(ui, "DCUO's Own", half, true, if now == Some("") { PICKED } else { TEAL }) {
                self.run(json!({"do": "stance", "part": "walk", "name": ""}), false);
            }
        });
        if let Some(name) = Self::pairs(ui, &list(&all.gaits), now) {
            // These are for walking: without that nobody would see them.
            crate::ways::STROLLS.store(true, Relaxed);
            self.run(json!({"do": "stance", "part": "walk", "name": name}), false);
        }
        for (part, title, some) in [("hover", "How you float in the air", &all.hovers), ("landing", "How you land from flying", &all.landings)] {
            ui.add_space(8.0);
            heading(ui, title);
            let now = state[part].as_str();
            if small_button(ui, "The Usual One", ui.available_width(), true, if now.is_none() { PICKED } else { TEAL }) {
                self.run(json!({"do": "stance", "part": part}), false);
            }
            if let Some(name) = Self::pairs(ui, &list(some), now) {
                self.run(json!({"do": "stance", "part": part, "name": name}), false);
            }
        }
    }

    /// How the hero stands, how it walks and runs, and every animation of the game to look at.
    fn moves(&mut self, ui: &mut Ui, state: &Value) {
        let Some(all) = self.all_moves(ui) else { return };
        ui.horizontal(|ui| {
            let third = (ui.available_width() - 16.0) / 3.0;
            for (part, name) in ["Standing", "Walk and Run", "Play One"].into_iter().enumerate() {
                if small_button(ui, name, third, true, if self.part == part { PICKED } else { TEAL }) {
                    self.part = part;
                    self.search.clear();
                }
            }
        });
        ui.add_space(4.0);
        if self.part < 2 {
            let (part, note) = [("stand", "How you stand. Bane's is the first one."), ("walk", "How you walk and run on foot.")][self.part];
            let now = state[part].as_str();
            ui.label(egui::RichText::new(note).size(12.5).color(MUTED));
            if small_button(ui, "The Usual One", ui.available_width(), true, if now.is_none() { PICKED } else { TEAL }) {
                self.run(json!({"do": "stance", "part": part}), false);
            }
            let some: Vec<&str> = all.stances.iter().filter(|one| if self.part == 0 { one.1 } else { one.2 }).map(|one| one.0.as_str()).collect();
            let pairs: Vec<&[&str]> = some.chunks(2).collect();
            let mut picked = None;
            ScrollArea::vertical().id_salt(part).auto_shrink(false).show_rows(ui, LINE - ui.spacing().item_spacing.y, pairs.len(), |ui, rows| {
                for pair in &pairs[rows] {
                    ui.horizontal(|ui| {
                        let half = (ui.available_width() - 8.0) / 2.0;
                        for name in *pair {
                            if small_button(ui, name, half, true, if now == Some(*name) { PICKED } else { TEAL }) {
                                picked = Some((*name).to_owned());
                            }
                        }
                    });
                }
            });
            if let Some(name) = picked {
                self.run(json!({"do": "stance", "part": part, "name": name}), false);
            }
            return;
        }
        ui.horizontal(|ui| {
            let text = if self.search.is_empty() { "Type to search, like \"kick\" or \"dance\"".to_owned() } else { format!("Search: {}", self.search) };
            let width = ui.available_width() - 78.0;
            ui.allocate_ui(vec2(width, 28.0), |ui| ui.label(egui::RichText::new(text).size(14.0).color(if self.search.is_empty() { MUTED } else { TEXT })));
            if small_button(ui, "Clear", 70.0, !self.search.is_empty(), TEAL) {
                self.search.clear();
            }
        });
        let looked_for = self.search.trim().to_lowercase();
        let some: Vec<&crate::link::Animation> = match self.sort.and_then(|sort| all.groups.get(sort)) {
            _ if !looked_for.is_empty() => all.groups.iter().flat_map(|group| &group.1).filter(|one| looked_for.split(' ').all(|word| one.plain.contains(word))).collect(),
            Some((name, some)) => {
                if small_button(ui, &format!("Back to all groups    ({name})"), ui.available_width(), true, PICKED) {
                    self.sort = None;
                }
                some.iter().collect()
            }
            None => {
                ScrollArea::vertical().id_salt("sorts").auto_shrink(false).show(ui, |ui| {
                    for (index, (name, some)) in all.groups.iter().enumerate() {
                        if small_button(ui, &format!("{name}  ({})", some.len()), ui.available_width(), true, TEAL) {
                            self.sort = Some(index);
                        }
                    }
                });
                return;
            }
        };
        if some.is_empty() {
            ui.label("No animation is called that.");
        }
        let mut picked = None;
        ScrollArea::vertical().id_salt((self.sort, looked_for)).auto_shrink(false).show_rows(ui, LINE - ui.spacing().item_spacing.y, some.len(), |ui, rows| {
            for one in &some[rows] {
                if small_button(ui, &one.name, ui.available_width(), true, TEAL) {
                    picked = Some(one.place);
                }
            }
        });
        if let Some(place) = picked {
            self.run(json!({"do": "play", "place": place}), false);
        }
    }

    /// Everybody there is a model of. The hero stays who it is; it only looks like somebody else until the next login.
    fn play_as(&mut self, ui: &mut Ui, state: &Value) {
        let Some(cast) = self.link.shared.lock().ok().and_then(|shared| shared.cast.clone()) else {
            ui.label("Getting everybody together...");
            if self.wanted.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
                self.wanted = Some(Instant::now());
                self.link.send(json!({"do": "cast"}));
            }
            return;
        };
        if self.tab == SPAWN {
            self.brings_who(ui);
            if self.picks_suit {
                return self.suits(ui);
            }
        }
        let now = if self.tab == SPAWN { &Value::Null } else { &state["playing_as"] };
        if let (Some(model), Some(name)) = (now["model"].as_u64(), now["name"].as_str()) {
            let (look, looks, own) = (now["look"].as_u64().unwrap_or(0), now["looks"].as_u64().unwrap_or(1), now["own"].as_bool().unwrap_or(false));
            let truth = |name: &str| now[name].as_bool().unwrap_or(false);
            let (fits, styled, bare, plain) = (truth("fits"), truth("styled"), truth("bare"), truth("plain"));
            // Animals and machines have no use for a hero's moves, and some people have none of their own.
            let either = now["person"].as_bool().unwrap_or(false) && now["moves"].as_bool().unwrap_or(false);
            heading(ui, &if looks > 1 { format!("You're {name}, look {} of {looks}", look + 1) } else { format!("You're {name}") });
            ui.horizontal(|ui| {
                let third = (ui.available_width() - 32.0) / 5.0;
                if small_button(ui, "Be Myself Again", third, true, PICKED) {
                    self.run(json!({"do": "play-as"}), false);
                }
                if small_button(ui, "Next Look", third, looks > 1, TEAL) {
                    self.run(json!({"do": "play-as", "model": model, "look": look + 1, "own": own, "styled": styled, "plain": plain}), false);
                }
                if small_button(ui, if own { "Use My Moves" } else { "Use Their Moves" }, third, either, TEAL) {
                    self.run(json!({"do": "play-as", "model": model, "look": look, "own": !own, "styled": styled, "plain": plain}), false);
                }
                if small_button(ui, if styled { "Their Own Suit" } else { "Wear My Styles" }, third, fits, TEAL) {
                    self.run(json!({"do": "play-as", "model": model, "look": look, "own": own, "styled": !styled}), false);
                }
                if small_button(ui, if plain { "Their Own Suit" } else { PLAIN }, third, bare, TEAL) {
                    self.run(json!({"do": "play-as", "model": model, "look": look, "own": own, "plain": !plain}), false);
                }
            });
            ui.add_space(4.0);
        }
        // Who there is a body of without a suit: those alone, all in one list.
        let plain = if self.tab == SPAWN { self.is_plain() } else { self.bare };
        if self.tab != SPAWN {
            ui.horizontal(|ui| {
                let wide = (ui.available_width() - 8.0) / 2.0;
                if small_button(ui, "In Their Own Suits", wide, true, if plain { TEAL } else { PICKED }) {
                    self.bare = false;
                }
                let many = cast.iter().flat_map(|group| &group.1).filter(|one| one.bare).count();
                if small_button(ui, &format!("{PLAIN}, No Suit  ({many})"), wide, many > 0, if plain { PICKED } else { TEAL }) {
                    self.bare = true;
                }
            });
        }
        ui.horizontal(|ui| {
            let blink = self.start.elapsed().as_millis() / 500 % 2 == 0;
            let text = if self.search.is_empty() { "Type a name to search".to_owned() } else { format!("Search: {}{}", self.search, if blink { "|" } else { "" }) };
            let width = ui.available_width() - 188.0;
            ui.allocate_ui(vec2(width, 28.0), |ui| ui.label(egui::RichText::new(text).size(14.0).color(if self.search.is_empty() { MUTED } else { TEXT })));
            if small_button(ui, "Clear", 70.0, !self.search.is_empty(), TEAL) {
                self.search.clear();
            }
            if small_button(ui, "Surprise Me", 104.0, true, PICKED) {
                self.surprise(&cast);
            }
        });
        ui.add_space(2.0);
        let looked_for = self.search.trim().to_lowercase();
        if !looked_for.is_empty() || plain {
            let found: Vec<(&str, &Somebody)> = cast.iter().flat_map(|group| group.1.iter().filter(|one| (one.bare || !plain) && looked_for.split(' ').all(|word| one.plain.contains(word))).map(|one| (group.0.as_str(), one))).collect();
            if found.is_empty() {
                ui.label("Nobody by that name. Lots of characters only have a number, so try a group.");
            }
            return self.people(ui, &found, true);
        }
        match self.group.and_then(|group| cast.get(group)) {
            Some(Group(name, people)) => {
                if small_button(ui, &format!("Back to all groups    ({name})"), ui.available_width(), true, PICKED) {
                    self.group = None;
                }
                ui.add_space(2.0);
                let people: Vec<(&str, &Somebody)> = people.iter().map(|one| (name.as_str(), one)).collect();
                self.people(ui, &people, false);
            }
            None => {
                ScrollArea::vertical().id_salt("groups").auto_shrink(false).show(ui, |ui| {
                    for (index, Group(name, people)) in cast.iter().enumerate() {
                        if small_button(ui, &format!("{name}  ({})", people.len()), ui.available_width(), true, TEAL) {
                            self.group = Some(index);
                        }
                    }
                });
            }
        }
    }

    /// What the hero's clothes are made of: a click puts a material on, and everybody sees it at once.
    fn materials(&mut self, ui: &mut Ui, state: &Value) {
        let all = self.link.shared.lock().ok().and_then(|shared| shared.materials.clone());
        let Some(all) = all else {
            ui.label("Getting the materials together...");
            if self.wanted_materials.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
                self.wanted_materials = Some(Instant::now());
                self.link.send(json!({"do": "materials"}));
            }
            return;
        };
        let parts: Vec<(&str, Option<&str>)> = state["made_of"].as_array().into_iter().flatten().filter_map(|one| Some((one[0].as_str()?, one[1].as_str()))).collect();
        let Some(&(part, now)) = parts.get(self.dresses).or(parts.first()) else {
            ui.label("Your hero isn't in the world yet.");
            return;
        };
        heading(ui, &format!("{part}: {}", now.unwrap_or("no material")));
        for (row, some) in parts.chunks(5).enumerate() {
            ui.horizontal(|ui| {
                let wide = (ui.available_width() - 8.0 * 4.0) / 5.0;
                for (n, (name, wears)) in some.iter().enumerate() {
                    let at = row * 5 + n;
                    // Those that are made of something have a star, so that one finds them again.
                    let label = if wears.is_some() { format!("{name} *") } else { (*name).to_owned() };
                    if small_button(ui, &label, wide, true, if at == self.dresses { PICKED } else { TEAL }) {
                        self.dresses = at;
                    }
                }
            });
        }
        ui.add_space(4.0);
        let looks = self.search.to_lowercase();
        if !looks.is_empty() {
            self.letter = None;
        }
        let mut letters: Vec<char> = all.iter().filter_map(|one| one.2.chars().next()).collect();
        letters.sort_unstable();
        letters.dedup();
        for some in letters.chunks(letters.len().div_ceil(2).max(1)) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let wide = (ui.available_width() - 4.0 * (some.len() - 1) as f32) / some.len() as f32;
                for letter in some {
                    let on = self.letter == Some(*letter);
                    if small_button(ui, &letter.to_uppercase().to_string(), wide, true, if on { PICKED } else { TEAL }) {
                        self.letter = (!on).then_some(*letter);
                        self.search.clear();
                    }
                }
            });
        }
        let letter = self.letter;
        let some: Vec<&(u64, String, String)> = all.iter().filter(|one| one.2.contains(&looks) && letter.is_none_or(|letter| one.2.starts_with(letter))).collect();
        ui.label(egui::RichText::new(if some.len() == all.len() { format!("{} materials. Pick a letter, or type a name like gold.", all.len()) } else if looks.is_empty() { format!("{} of {}", some.len(), all.len()) } else { format!("\"{}\": {} of {}", self.search, some.len(), all.len()) }).size(12.5).color(MUTED));
        let mut picked = None;
        if small_button(ui, "None: as it was made", ui.available_width(), now.is_some() || part == "Everything", DANGER) {
            picked = Some(None);
        }
        ScrollArea::vertical().id_salt(("materials", self.search.clone(), self.letter)).auto_shrink(false).show_rows(ui, LINE - ui.spacing().item_spacing.y, some.len().div_ceil(2), |ui, rows| {
            for row in rows {
                ui.horizontal(|ui| {
                    let half = (ui.available_width() - 8.0) / 2.0;
                    for (number, name, _) in some.iter().skip(row * 2).take(2) {
                        if small_button(ui, name, half, true, if now == Some(name.as_str()) { PICKED } else { TEAL }) {
                            picked = Some(Some(*number));
                        }
                    }
                });
            }
        });
        if let Some(number) = picked {
            let mut command = json!({"do": "material", "part": part});
            if let Some(number) = number {
                command["number"] = json!(number);
            }
            self.run(command, false);
        }
    }

    /// The player's own characters.
    fn custom(&mut self, ui: &mut Ui, state: &Value) {
        let now = &state["playing_as"];
        let (carrier, name) = (now["carrier"].as_str().unwrap_or(""), now["name"].as_str());
        heading(ui, &name.map_or("Custom characters".to_owned(), |name| format!("You're {name}")));
        if name.is_some() && small_button(ui, "Be Myself Again", ui.available_width(), true, PICKED) {
            self.run(json!({"do": "play-as"}), false);
        }
        ui.add_space(4.0);
        let all = crate::custom::all();
        if all.is_empty() {
            ui.label("None yet. A character is made from a GLB model with bones.");
        }
        let mut picked = None;
        ScrollArea::vertical().id_salt("custom").auto_shrink(false).max_height((ui.available_height() - 60.0).max(80.0)).show(ui, |ui| {
            for one in &all {
                if small_button(ui, &one.name, ui.available_width(), true, if one.carrier == carrier { PICKED } else { TEAL }) {
                    picked = Some(one.clone());
                }
            }
        });
        ui.label(egui::RichText::new("Your hero keeps its name, powers and moves, and stays this character the next time too. Everybody from DCUO is on the tab Play As.").size(12.5).color(MUTED));
        if let Some(one) = picked {
            self.run(json!({"do": "play-as", "carrier": one.carrier, "called": one.name}), false);
        }
    }

    /// The lines of some characters, of which only the ones in sight are drawn.
    fn people(&mut self, ui: &mut Ui, people: &[(&str, &Somebody)], groups: bool) {
        let salt = (self.group, self.search.clone());
        let mut picked = None;
        ScrollArea::vertical().id_salt(salt).auto_shrink(false).show_rows(ui, LINE - ui.spacing().item_spacing.y, people.len(), |ui, rows| {
            for (group, one) in &people[rows] {
                let mut label = one.name.clone();
                if groups {
                    label = format!("{label}  -  {group}");
                }
                if one.looks > 1 {
                    label = format!("{label}  ({} looks)", one.looks);
                }
                if small_button(ui, &label, ui.available_width(), true, if one.person { TEAL } else { DANGER }) {
                    picked = Some(one.model);
                }
            }
        });
        if let Some(model) = picked {
            self.picks(model);
        }
    }

    fn picks(&mut self, model: u64) {
        if self.tab != SPAWN {
            return self.run(json!({"do": "play-as", "model": model, "plain": self.bare}), false);
        }
        let (sort, count, strength) = self.brings;
        let styles = self.suit.as_ref().map_or(&[][..], |suit| &suit.1);
        self.run(json!({"do": "spawn", "model": model, "sort": (["enemy", "friend", "dummy"][sort]), "count": count, "strength": strength, "styles": styles, "mine": self.mine, "plain": self.is_plain()}), false);
    }

    /// Whoever is brought comes without any suit.
    fn is_plain(&self) -> bool {
        self.suit.as_ref().is_some_and(|suit| suit.0 == PLAIN)
    }

    /// Which suit whoever is brought wears: a click picks it, for everybody who comes from then on.
    fn suits(&mut self, ui: &mut Ui) {
        let (closet, look) = self.link.shared.lock().map(|shared| (shared.closet.clone(), shared.look.clone())).unwrap_or_default();
        let Some(closet) = closet else {
            ui.label("Getting the suits together...");
            if self.wanted_closet.is_none_or(|asked| asked.elapsed() > Duration::from_secs(4)) {
                self.wanted_closet = Some(Instant::now());
                self.link.send(json!({"do": "wardrobe"}));
            }
            return;
        };
        ui.label(egui::RichText::new(if self.search.is_empty() { "Type a name to search, such as batman. Heroes and villains take their own suit off for it.".to_owned() } else { format!("Search: {}", self.search) }).size(14.0).color(MUTED));
        let words = self.search.trim().to_lowercase();
        let (found, mut picked) = (closet.suits_like(&words), None);
        ui.horizontal(|ui| {
            let wide = (ui.available_width() - 16.0) / 3.0;
            if small_button(ui, "Their Own Suit", wide, true, if self.suit.is_none() { PICKED } else { TEAL }) {
                picked = Some(None);
            }
            if small_button(ui, &format!("{PLAIN}, No Suit"), wide, true, if self.is_plain() { PICKED } else { TEAL }) {
                picked = Some(Some((PLAIN.to_owned(), Vec::new())));
            }
            let worn = look.as_ref().map(|look| look.worn()).unwrap_or_default();
            if small_button(ui, "What I Wear Now", wide, !worn.is_empty(), TEAL) {
                picked = Some(Some(("What I Wear".to_owned(), worn)));
            }
        });
        ScrollArea::vertical().id_salt(("suits", &words)).auto_shrink(false).show_rows(ui, LINE - ui.spacing().item_spacing.y, found.len(), |ui, rows| {
            for (at, name) in &found[rows] {
                let on = self.suit.as_ref().is_some_and(|suit| suit.0 == **name);
                if small_button(ui, name, ui.available_width(), true, if on { PICKED } else { TEAL }) {
                    picked = Some(closet.suit(*at));
                }
            }
        });
        if let Some(suit) = picked {
            (self.suit, self.picks_suit) = (suit, false);
            self.search.clear();
        }
    }

    /// The top of the page for bringing somebody: as what, how many, how strong, and what those do who are here.
    fn brings_who(&mut self, ui: &mut Ui) {
        heading(ui, "Bring anybody into the world");
        ui.horizontal(|ui| {
            let wide = (ui.available_width() - 48.0) / 7.0;
            for (n, name) in ["Enemy", "Ally", "Dummy"].iter().enumerate() {
                if small_button(ui, name, wide, true, if self.brings.0 == n { PICKED } else { TEAL }) {
                    self.brings.0 = n;
                }
            }
            for (many, name) in [(1, "1"), (5, "5"), (10, "10"), (30, "30")] {
                if small_button(ui, name, wide, true, if self.brings.1 == many { PICKED } else { TEAL }) {
                    self.brings.1 = many;
                }
            }
        });
        ui.horizontal(|ui| {
            let wide = (ui.available_width() - 24.0) / 4.0;
            for (strength, name) in [(1, "Normal"), (3, "Strong"), (8, "Very Strong"), (25, "Boss Tough")] {
                if small_button(ui, name, wide, true, if self.brings.2 == strength { PICKED } else { TEAL }) {
                    self.brings.2 = strength;
                }
            }
        });
        ui.horizontal(|ui| {
            let wide = (ui.available_width() - 48.0) / 7.0;
            for (name, command, ink) in [
                ("Defend", json!({"do": "defend", "on": !self.defends}), if self.defends { PICKED } else { TEAL }),
                ("All Follow", json!({"do": "spawn-edit", "follow": true}), TEAL), ("All Stay", json!({"do": "spawn-edit", "follow": false}), TEAL),
                ("Own Movement", json!({"do": "spawn-edit", "moves": true}), TEAL), ("On Foot", json!({"do": "spawn-edit", "moves": false}), TEAL),
                ("Send Away", json!({"do": "spawn-clear"}), DANGER),
            ] {
                if small_button(ui, name, wide, true, ink) {
                    self.defends ^= name == "Defend";
                    self.run(command, false);
                }
            }
            if small_button(ui, "Edit Scene", wide, true, PICKED) {
                crate::scene::begins(None);
                toggle();
            }
        });
        ui.horizontal(|ui| {
            let wide = (ui.available_width() - 16.0) / 4.0;
            let label = format!("Style: {}", self.suit.as_ref().map_or("Their Own Suit", |suit| suit.0.as_str()));
            if small_button(ui, &label, 2.0 * wide, true, if self.picks_suit || self.suit.is_some() { PICKED } else { TEAL }) {
                self.picks_suit = !self.picks_suit;
                self.search.clear();
            }
            if small_button(ui, if self.mine { "In My Colors" } else { "In Their Colors" }, wide, self.suit.is_some() && !self.is_plain(), TEAL) {
                self.mine = !self.mine;
            }
            if small_button(ui, "Dress Everybody Here", wide, true, TEAL) {
                let styles = self.suit.as_ref().map_or(&[][..], |suit| &suit.1);
                let command = json!({"do": "spawn-edit", "styles": styles, "mine": self.mine, "plain": self.is_plain()});
                self.run(command, false);
            }
        });
        ui.add_space(4.0);
    }

    /// Props, houses and cars.
    fn builds(&mut self, ui: &mut Ui) {
        use crate::scene::KINDS;
        let mut groups: Vec<&str> = KINDS.iter().map(|one| one.0).filter(|group| !group.is_empty()).collect();
        groups.dedup();
        let closes = toggle;
        ui.horizontal(|ui| {
            let wide = (ui.available_width() - 16.0) / 3.0;
            if small_button(ui, "Edit What Is There", wide, true, PICKED) {
                crate::scene::begins(None);
                closes();
            }
            if small_button(ui, "Stop Editing", wide, crate::scene::edits(), TEAL) {
                crate::scene::ends();
            }
            if small_button(ui, "Remove All of Mine Here", wide, true, DANGER) {
                self.run(json!({"do": "scene-clear"}), false);
            }
        });
        ui.horizontal(|ui| {
            let wide = (ui.available_width() - 8.0 * (groups.len() - 1) as f32) / groups.len() as f32;
            for (n, name) in groups.iter().enumerate() {
                if small_button(ui, name, wide, true, if self.props.0 == n { PICKED } else { TEAL }) {
                    self.props.0 = n;
                }
            }
        });
        ui.add_space(4.0);
        ScrollArea::vertical().id_salt(("props", self.props.0)).auto_shrink(false).show(ui, |ui| {
            let some: Vec<_> = KINDS.iter().filter(|one| one.0 == groups[self.props.0]).collect();
            for row in some.chunks(3) {
                ui.horizontal(|ui| {
                    let wide = (ui.available_width() - 16.0) / 3.0;
                    for one in row {
                        if small_button(ui, one.2, wide, true, TEAL) {
                            if one.0 == "Vehicles" {
                                crate::scene::brings(one.1, self.props.1);
                            } else {
                                crate::scene::begins(Some((one.1, self.props.1)));
                            }
                            closes();
                        }
                    }
                });
            }
            ui.label("Pick one, then place it in the world. Everybody sees it, and it stays until the server stops. To drive a vehicle, place it, stop editing, and get in.");
        });
    }

    fn surprise(&mut self, cast: &Arc<Vec<Group>>) {
        let people: Vec<&Somebody> = cast.iter().flat_map(|group| &group.1).filter(|one| one.person).collect();
        if !people.is_empty() {
            let at = self.start.elapsed().as_micros() as usize % people.len();
            self.picks(people[at].model);
        }
    }

    fn mission(&mut self, ui: &mut Ui, state: &Value) {
        let (Some(step), steps) = (state["step"].as_i64(), state["steps"].as_i64().unwrap_or(0)) else {
            ui.label("Nothing here has steps yet. Brainiac's ship and Gorilla Grodd's Lab do.");
            return;
        };
        heading(ui, state["map_title"].as_str().unwrap_or("Mission"));
        ui.label(format!("You're on step {} of {steps}. Enemies from earlier steps are gone when you jump ahead.", step + 1));
        ui.add_space(4.0);
        if small_button(ui, "Start Over", ui.available_width(), true, PICKED) {
            self.run(json!({"do": "scene", "step": 0}), true);
        }
        ui.horizontal(|ui| {
            let half = (ui.available_width() - 8.0) / 2.0;
            if small_button(ui, "Back One Step", half, step > 0, TEAL) {
                self.run(json!({"do": "scene", "step": step - 1}), true);
            }
            if small_button(ui, "Skip This Step", half, step + 1 < steps, TEAL) {
                self.run(json!({"do": "scene", "step": step + 1}), true);
            }
        });
        ui.add_space(8.0);
        heading(ui, "Jump to a step");
        ui.horizontal_wrapped(|ui| {
            for i in 0..steps {
                if small_button(ui, &format!("{}", i + 1), 44.0, true, if i == step { PICKED } else { TEAL }) {
                    self.run(json!({"do": "scene", "step": i}), true);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: egui::Vec2 = vec2(1920.0, 1080.0);

    fn at(picture: u64) -> Duration {
        Duration::from_millis(16 * picture)
    }

    #[test]
    fn the_arrow_stops_when_the_mouse_does() {
        let (mut arrow, mut system, mut late) = (Arrow::default(), (900, 500), (0, 0));
        for picture in 0..400 {
            // Quick strokes with short and long rests between them. The game hears of each a picture later.
            let moves = if picture % 40 < 7 || picture % 90 > 82 { (31, -12) } else { (0, 0) };
            let sign = if picture / 40 % 2 == 0 { 1 } else { -1 };
            let moves = (moves.0 * sign, moves.1 * sign);
            system = (system.0 + moves.0, system.1 + moves.1);
            let place = arrow.step(system, late, at(picture), SCREEN);
            assert_eq!(place, pos2(system.0 as f32, system.1 as f32), "picture {picture}");
            late = moves;
        }
    }

    #[test]
    fn a_pointer_the_game_holds_still_goes_by_the_movement() {
        let mut arrow = Arrow::default();
        arrow.step((960, 540), (0, 0), at(0), SCREEN);
        let place = (30..40).map(|picture| arrow.step((960, 540), (10, 5), at(picture), SCREEN)).last().unwrap();
        assert_eq!(place, pos2(1060.0, 590.0));
        // It stays on the screen, and comes back from the edge at once.
        for picture in 40..400 {
            arrow.step((960, 540), (50, 0), at(picture), SCREEN);
        }
        assert_eq!(arrow.step((960, 540), (-20, 0), at(400), SCREEN).x, 1900.0);
    }
}
